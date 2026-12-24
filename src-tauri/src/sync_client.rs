//! Talking to the sync server (the owner's own: `server/` on Linux or `server-php/` on a web host).
//!
//! One sync: send this device's unsent changes, apply what the server kept instead when another
//! device's change won, then receive the other devices' changes. Scryfall data a received record
//! needs is fetched first, since card data does not travel through the server.

use crate::i18n::{tr};
use crate::db;
use crate::error::{Error, Result};
use crate::scryfall::Identifier;
use crate::sync_db::{self, ApplyReport};
use crate::AppState;
use deckbuilder_sync::{Change, Outcome, PullResponse, PushRequest, PushResponse, Status, PROTOCOL};
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// Only one sync at a time (start-up and coming back to the foreground can overlap).
static SYNCING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// Records sent per request.
const CHUNK: usize = 1000;

#[derive(Debug, Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum FirstSync {
    /// Drop this device's boxes and decks and take the server's.
    Replace,
    /// Keep both: boxes and decks with the same name are merged, everything else is added.
    Merge,
}

#[derive(Debug, Serialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum SyncOutcome {
    /// First sync, and both this device and the server hold data: the person chooses.
    NeedsChoice { server_records: usize },
    Done { sent: usize, received: usize, conflicts: usize, skipped: Vec<String> },
    /// Another sync is running.
    Busy,
}

struct Client {
    http: reqwest::Client,
    url: String,
    token: String,
}

impl Client {
    fn new(conn: &rusqlite::Connection) -> Result<(Self, sync_db::SyncState)> {
        let st = sync_db::state(conn)?;
        let (Some(url), Some(token)) = (st.url.clone(), st.token.clone().filter(|t| !t.is_empty())) else {
            return Err(Error::Other(tr("enter the server address and token in Sync settings first", "saisir d'abord l'adresse du serveur et le jeton dans Paramètres › Synchro").into()));
        };
        let http = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(60))
            .build()?;
        Ok((Self { http, url, token }, st))
    }

    async fn send<T: for<'de> Deserialize<'de>>(&self, req: reqwest::RequestBuilder) -> Result<T> {
        // The token also goes in its own header: some web hosts drop "Authorization" before PHP sees it.
        let resp = req.bearer_auth(&self.token).header("X-Khonsu-Token", &self.token).send().await.map_err(|e| {
            if e.is_connect() || e.is_timeout() {
                Error::Other(format!("{} {} {}", tr("cannot reach the server at", "impossible de joindre le serveur"), self.url, tr("(is the server on, and this device on its network?)", "(le serveur est-il allumé, et cet appareil sur son réseau ?)")))
            } else {
                Error::Http(e)
            }
        })?;
        let status = resp.status();
        if status == reqwest::StatusCode::UNAUTHORIZED {
            return Err(Error::Other(tr("the server refused the token: check it in Sync settings", "le serveur a refusé le jeton : le vérifier dans Paramètres › Synchro").into()));
        }
        if !status.is_success() {
            let text = resp.text().await.unwrap_or_default();
            return Err(Error::Other(format!("{} {status}: {text}", tr("the server answered", "réponse du serveur :"))));
        }
        Ok(resp.json().await?)
    }

    async fn status(&self) -> Result<Status> {
        let s: Status = self.send(self.http.get(format!("{}/status", self.url))).await?;
        if s.protocol != PROTOCOL {
            return Err(Error::Other(format!(
                "the server speaks sync version {}, this app {PROTOCOL}: update both",
                s.protocol
            )));
        }
        Ok(s)
    }

    async fn push(&self, req: &PushRequest) -> Result<PushResponse> {
        self.send(self.http.post(format!("{}/push", self.url)).json(req)).await
    }

    async fn pull(&self, since: u64, device: &str) -> Result<PullResponse> {
        self.send(self.http.get(format!("{}/pull", self.url)).query(&[("since", since.to_string()), ("device", device.to_string())]))
            .await
    }
}

fn lock(state: &AppState) -> Result<std::sync::MutexGuard<'_, rusqlite::Connection>> {
    state.db.lock().map_err(|_| Error::Other("database lock poisoned".into()))
}

/// Downloads the printings and cards that records need and this device lacks.
pub async fn fetch_missing(state: &AppState, changes: &[Change]) -> Result<Vec<String>> {
    let (printings, cards) = sync_db::missing_scryfall(&*lock(state)?, changes)?;
    if printings.is_empty() && cards.is_empty() {
        return Ok(Vec::new());
    }
    let ids: Vec<Identifier> = printings
        .iter()
        .map(|id| Identifier::Id { id: id.clone() })
        .chain(cards.iter().map(|o| Identifier::Oracle { oracle_id: o.clone() }))
        .collect();
    let lookup = state.scryfall.collection(&ids).await?;
    let found: Vec<String> = lookup.cards.iter().map(|(c, _)| c.id.clone()).collect();
    db::store_cards(&mut *lock(state)?, &lookup.cards)?;
    Ok(found)
}

async fn apply(state: &AppState, changes: &[Change]) -> Result<(ApplyReport, Vec<String>)> {
    let new_printings = fetch_missing(state, changes).await?;
    let report = sync_db::apply(&mut *lock(state)?, changes)?;
    Ok((report, new_printings))
}

/// Tests the address and token: the number of records the server holds.
pub async fn check(state: &AppState) -> Result<Status> {
    let (client, _) = Client::new(&*lock(state)?)?;
    client.status().await
}

/// One full sync. Returns the printings received for the first time (their images can be fetched).
pub async fn sync_now(state: &AppState, first: Option<FirstSync>) -> Result<(SyncOutcome, Vec<String>)> {
    let Ok(_guard) = SYNCING.try_lock() else {
        return Ok((SyncOutcome::Busy, Vec::new()));
    };
    let (client, st) = Client::new(&*lock(state)?)?;
    let status = client.status().await?;
    let mut new_printings = Vec::new();
    let mut skipped = Vec::new();
    let mut received = 0;
    let mut last_pull = st.last_pull;

    let first_time = st.last_sync_at.is_none();
    // The server knows fewer changes than this device already received: it lost its data or was
    // restored from an older backup. Send everything again (after receiving what it has).
    let server_behind = !first_time && st.last_pull > status.seq;
    if server_behind {
        sync_db::log_everything(&*lock(state)?)?;
    }
    let choice = if server_behind {
        Some(FirstSync::Merge)
    } else if first_time && status.records > 0 && sync_db::has_local_data(&*lock(state)?)? {
        if first.is_none() {
            return Ok((SyncOutcome::NeedsChoice { server_records: status.records }, Vec::new()));
        }
        first
    } else {
        None
    };
    if let Some(choice) = choice {
        match choice {
            FirstSync::Replace => sync_db::wipe_for_first_pull(&mut *lock(state)?)?,
            FirstSync::Merge => {
                // Receive first, so that boxes and decks with the same name take the server's
                // IDs before this device's records are sent.
                let pulled = client.pull(0, &st.device).await?;
                last_pull = pulled.seq;
                let recs: Vec<Change> = pulled.records.into_iter().map(|s| s.change).collect();
                let (report, p) = apply(state, &recs).await?;
                received += report.applied;
                skipped.extend(report.skipped);
                new_printings.extend(p);
            }
        }
    }

    // Send.
    let (changes, upto) = sync_db::pending(&*lock(state)?)?;
    let sent = changes.len();
    let mut conflicts = 0;
    for chunk in changes.chunks(CHUNK) {
        let resp = client
            .push(&PushRequest {
                protocol: PROTOCOL,
                device: st.device.clone(),
                device_name: st.device_name.clone(),
                last_pull,
                changes: chunk.to_vec(),
            })
            .await?;
        let mut winners = Vec::new();
        for (r, mine) in resp.results.iter().zip(chunk) {
            match &r.outcome {
                Outcome::Accepted => {}
                Outcome::Replaced { by_device, .. } => {
                    let what = sync_db::describe(&*lock(state)?, mine);
                    sync_db::add_conflict(
                        &*lock(state)?,
                        &format!("{what}: changed here and on {by_device}. This device's later change was kept."),
                    )?;
                    conflicts += 1;
                }
                Outcome::Rejected { by_device, winner, .. } => {
                    winners.push((by_device.clone(), winner.clone()));
                }
            }
        }
        if !winners.is_empty() {
            let list: Vec<Change> = winners.iter().map(|(_, w)| w.clone()).collect();
            let (report, p) = apply(state, &list).await?;
            skipped.extend(report.skipped);
            new_printings.extend(p);
            for (by, w) in &winners {
                let what = sync_db::describe(&*lock(state)?, w);
                sync_db::add_conflict(&*lock(state)?, &format!("{what}: changed here and on {by}. {by}'s later change was kept."))?;
                conflicts += 1;
            }
        }
    }
    sync_db::mark_pushed(&*lock(state)?, upto)?;

    // Receive.
    let pulled = client.pull(last_pull, &st.device).await?;
    let seq = pulled.seq;
    let recs: Vec<Change> = pulled.records.into_iter().map(|s| s.change).collect();
    let (report, p) = apply(state, &recs).await?;
    received += report.applied;
    skipped.extend(report.skipped);
    new_printings.extend(p);
    sync_db::set_last_pull(&*lock(state)?, seq)?;

    Ok((SyncOutcome::Done { sent, received, conflicts, skipped }, new_printings))
}
