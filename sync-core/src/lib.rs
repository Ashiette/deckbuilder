//! Khonsu sync: what travels between a device and the sync server, and the rules the server
//! applies. Shared by the app (`src-tauri`) and the server (`server/`), so both sides always
//! agree. `server-php/index.php` follows the same rules: change one, change the other. No network and no files here: just data and decisions, easy to test.
//!
//! The model:
//! - Every synced record (a box or deck, a copy, a deck slot, a sorted-out shared card) has a
//!   permanent ID (`uid`) that is the same on every device.
//! - A device sends the latest state of each record it changed (`Change`), stamped with the time
//!   and the device. A deleted record is sent with no data (a "tombstone").
//! - The server keeps the latest state of every record and numbers each accepted change (`seq`).
//!   A device asks for everything numbered after the last number it saw.
//! - A change made after receiving the current version of a record simply replaces it. When two
//!   devices changed the same record without seeing each other's change, the later one wins and
//!   the app lists the conflict.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Changes when the wire format changes in a way older apps or servers cannot read.
pub const PROTOCOL: u32 = 1;

/// Tables that sync, in the order records must be applied (a copy needs its box first).
/// (profile before game: a game names its opponents' profiles.)
/// `price_history`: the wishlist's daily prices; its uid is "oracle_id|pinned printing|day".
pub const TABLES: [&str; 9] =
    ["location", "deck_slot", "copy", "reconciled", "proxy_entry", "wish_entry", "profile", "game", "price_history"];

/// The latest state of one record, as one device saw it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Change {
    pub table: String,
    pub uid: String,
    /// The record's fields; `None` when it was deleted.
    pub data: Option<serde_json::Value>,
    /// When the change was made, in milliseconds since 1970 (the device's clock).
    pub at: i64,
    /// ID of the device that made it.
    pub device: String,
}

impl Change {
    /// Latest change wins; at the same millisecond, the device ID decides (any fixed rule works).
    fn beats(&self, other: &Change) -> bool {
        (self.at, &self.device) > (other.at, &other.device)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PushRequest {
    pub protocol: u32,
    pub device: String,
    /// A readable name for the device ("Pixel 9", "PC"), shown in conflict messages.
    pub device_name: String,
    /// The last `seq` this device pulled: changes numbered after it are ones it has not seen.
    pub last_pull: u64,
    pub changes: Vec<Change>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum Outcome {
    /// Stored; nothing else had changed the record unseen.
    Accepted,
    /// Stored, but it replaced a change from another device that this device had not received.
    Replaced { by_device: String, at: i64 },
    /// Not stored: another device changed the record later. `winner` is the record as kept,
    /// for the device to apply.
    Rejected { by_device: String, at: i64, winner: Change },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PushResult {
    pub table: String,
    pub uid: String,
    #[serde(flatten)]
    pub outcome: Outcome,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PushResponse {
    pub results: Vec<PushResult>,
    /// The server's latest `seq` after this push.
    pub seq: u64,
}

/// One record as the server keeps it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Stored {
    pub seq: u64,
    pub change: Change,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PullResponse {
    /// Records changed after `since`, oldest first, the asking device's own changes left out.
    pub records: Vec<Stored>,
    pub seq: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Status {
    pub protocol: u32,
    pub seq: u64,
    pub records: usize,
}

/// The server's records: the latest state of each, with the number of its last accepted change.
#[derive(Debug, Default)]
pub struct Store {
    records: HashMap<(String, String), Stored>,
    seq: u64,
    names: HashMap<String, String>,
}

impl Store {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn seq(&self) -> u64 {
        self.seq
    }

    pub fn len(&self) -> usize {
        self.records.len()
    }

    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    pub fn status(&self) -> Status {
        Status { protocol: PROTOCOL, seq: self.seq, records: self.records.len() }
    }

    fn name_of(&self, device: &str) -> String {
        self.names.get(device).cloned().unwrap_or_else(|| "another device".into())
    }

    /// Records a device's changes. Returns, for each, what happened to it.
    pub fn push(&mut self, req: &PushRequest) -> PushResponse {
        self.names.insert(req.device.clone(), req.device_name.clone());
        let mut results = Vec::new();
        for ch in &req.changes {
            let key = (ch.table.clone(), ch.uid.clone());
            let outcome = match self.records.get(&key) {
                // The device had received the current version (or made it): a plain update,
                // whatever the clocks say.
                Some(cur) if cur.seq <= req.last_pull || cur.change.device == req.device => Outcome::Accepted,
                // Both changed it without seeing the other's change: the later one wins.
                Some(cur) if cur.change.beats(ch) => Outcome::Rejected {
                    by_device: self.name_of(&cur.change.device),
                    at: cur.change.at,
                    winner: cur.change.clone(),
                },
                Some(cur) => Outcome::Replaced { by_device: self.name_of(&cur.change.device), at: cur.change.at },
                None => Outcome::Accepted,
            };
            if !matches!(outcome, Outcome::Rejected { .. }) {
                self.seq += 1;
                self.records.insert(key, Stored { seq: self.seq, change: ch.clone() });
            }
            results.push(PushResult { table: ch.table.clone(), uid: ch.uid.clone(), outcome });
        }
        PushResponse { results, seq: self.seq }
    }

    /// Records changed after `since` by other devices, oldest first.
    pub fn pull(&self, since: u64, device: &str) -> PullResponse {
        let mut records: Vec<Stored> = self
            .records
            .values()
            .filter(|s| s.seq > since && s.change.device != device)
            .cloned()
            .collect();
        records.sort_by_key(|s| s.seq);
        PullResponse { records, seq: self.seq }
    }

    /// One JSON line per record plus one per device name: the server's file format.
    pub fn to_lines(&self) -> String {
        let mut recs: Vec<&Stored> = self.records.values().collect();
        recs.sort_by_key(|s| s.seq);
        let mut out = String::new();
        for (id, name) in &self.names {
            out.push_str(&serde_json::json!({ "device": id, "name": name }).to_string());
            out.push('\n');
        }
        for s in recs {
            out.push_str(&serde_json::to_string(s).expect("records serialise"));
            out.push('\n');
        }
        out
    }

    /// Reads the server's file back (records and device names, in any order).
    pub fn from_lines(text: &str) -> Result<Self, String> {
        let mut store = Store::new();
        for (i, line) in text.lines().enumerate().filter(|(_, l)| !l.trim().is_empty()) {
            let v: serde_json::Value = serde_json::from_str(line).map_err(|e| format!("line {}: {e}", i + 1))?;
            if let (Some(id), Some(name)) = (v.get("device").and_then(|x| x.as_str()), v.get("name").and_then(|x| x.as_str())) {
                store.names.insert(id.to_string(), name.to_string());
                continue;
            }
            let s: Stored = serde_json::from_value(v).map_err(|e| format!("line {}: {e}", i + 1))?;
            store.seq = store.seq.max(s.seq);
            store.records.insert((s.change.table.clone(), s.change.uid.clone()), s);
        }
        Ok(store)
    }

    /// Appends one accepted record to the file format (used between full rewrites).
    pub fn line_of(&self, table: &str, uid: &str) -> Option<String> {
        self.records
            .get(&(table.to_string(), uid.to_string()))
            .map(|s| serde_json::to_string(s).expect("records serialise"))
    }

    /// Device names as one line, to append after a push from a new device.
    pub fn name_line(&self, device: &str) -> Option<String> {
        self.names.get(device).map(|n| serde_json::json!({ "device": device, "name": n }).to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn ch(uid: &str, data: Option<serde_json::Value>, at: i64, device: &str) -> Change {
        Change { table: "copy".into(), uid: uid.into(), data, at, device: device.into() }
    }
    fn push(store: &mut Store, device: &str, last_pull: u64, changes: Vec<Change>) -> PushResponse {
        store.push(&PushRequest {
            protocol: PROTOCOL,
            device: device.into(),
            device_name: device.to_uppercase(),
            last_pull,
            changes,
        })
    }

    #[test]
    fn latest_change_wins_and_conflicts_are_reported() {
        let mut s = Store::new();
        // The phone sends a copy; the PC pulls it.
        let r = push(&mut s, "phone", 0, vec![ch("a", Some(json!({"qty": 1})), 100, "phone")]);
        assert_eq!(r.results[0].outcome, Outcome::Accepted);
        let pulled = s.pull(0, "pc");
        assert_eq!(pulled.records.len(), 1);
        assert!(s.pull(0, "phone").records.is_empty(), "a device does not get its own changes back");

        // The PC changes it after seeing it: a plain update, even with a clock running behind.
        let r = push(&mut s, "pc", pulled.seq, vec![ch("a", Some(json!({"qty": 2})), 50, "pc")]);
        assert_eq!(r.results[0].outcome, Outcome::Accepted);
        let r = push(&mut s, "pc", pulled.seq, vec![ch("a", Some(json!({"qty": 2})), 200, "pc")]);
        assert_eq!(r.results[0].outcome, Outcome::Accepted);

        // Offline, the phone changed it too, earlier than the PC: rejected, with the winner.
        let r = push(&mut s, "phone", 1, vec![ch("a", Some(json!({"qty": 5})), 150, "phone")]);
        match &r.results[0].outcome {
            Outcome::Rejected { by_device, winner, .. } => {
                assert_eq!(by_device, "PC");
                assert_eq!(winner.data, Some(json!({"qty": 2})));
            }
            o => panic!("expected rejected, got {o:?}"),
        }

        // Later than the PC's but without having seen it: stored, and reported as replacing it.
        let r = push(&mut s, "phone", 1, vec![ch("a", Some(json!({"qty": 7})), 300, "phone")]);
        assert_eq!(r.results[0].outcome, Outcome::Replaced { by_device: "PC".into(), at: 200 });

        // Deleting is a change like another.
        let seen = s.seq();
        let r = push(&mut s, "pc", seen, vec![ch("a", None, 400, "pc")]);
        assert_eq!(r.results[0].outcome, Outcome::Accepted);
        let p = s.pull(r.seq - 1, "phone");
        assert_eq!(p.records[0].change.data, None);
    }

    #[test]
    fn file_format_round_trip() {
        let mut s = Store::new();
        push(&mut s, "phone", 0, vec![ch("a", Some(json!({"qty": 1})), 1, "phone"), ch("b", None, 2, "phone")]);
        let back = Store::from_lines(&s.to_lines()).unwrap();
        assert_eq!((back.len(), back.seq()), (2, 2));
        assert_eq!(back.name_of("phone"), "PHONE");
        assert!(Store::from_lines("not json").is_err());
        // Appended lines (a later version of a record) win over earlier ones.
        let mut text = s.to_lines();
        push(&mut s, "pc", 2, vec![ch("a", Some(json!({"qty": 9})), 5, "pc")]);
        text.push_str(&s.line_of("copy", "a").unwrap());
        let back = Store::from_lines(&text).unwrap();
        assert_eq!(back.pull(0, "x").records.iter().find(|r| r.change.uid == "a").unwrap().change.data, Some(json!({"qty": 9})));
    }
}
