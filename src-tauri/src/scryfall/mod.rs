//! Scryfall API client: card lookups in batches, with Scryfall's rate limits built in.
//! <https://scryfall.com/docs/api>

pub mod model;

use crate::error::{Error, Result};
use model::ScryCard;
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};
use tokio::sync::Mutex;

const API: &str = "https://api.scryfall.com";
const USER_AGENT: &str = concat!("Khonsu/", env!("CARGO_PKG_VERSION"), " (github.com/Ashiette/deckbuilder)");

/// Scryfall asks for 50–100 ms between calls in general...
const MIN_GAP: Duration = Duration::from_millis(100);
/// ...and allows /cards/collection at most twice per second.
const COLLECTION_GAP: Duration = Duration::from_millis(500);
/// /cards/collection takes at most 75 identifiers per call.
pub const BATCH: usize = 75;

/// How a card is asked for.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(untagged)]
pub enum Identifier {
    Id { id: String },
    Name { name: String },
    SetNumber { set: String, collector_number: String },
    /// Any printing of the card (used when a synced deck lists a card this device has never seen).
    Oracle { oracle_id: String },
}

#[derive(Deserialize)]
struct CollectionResponse {
    data: Vec<ScryCard>,
    #[serde(default)]
    not_found: Vec<serde_json::Value>,
}

/// What one lookup returned: the cards (with their raw JSON) and what Scryfall did not find.
pub struct Lookup {
    pub cards: Vec<(ScryCard, serde_json::Value)>,
    pub not_found: Vec<serde_json::Value>,
}

/// A card that can be in a deck (not a token, emblem or art card).
pub fn is_game_card(card: &ScryCard) -> bool {
    !matches!(card.layout.as_str(), "token" | "double_faced_token" | "emblem" | "art_series")
}

pub struct Scryfall {
    http: reqwest::Client,
    last_call: Mutex<Option<Instant>>,
}

impl Scryfall {
    pub fn new() -> Result<Self> {
        let http = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .timeout(Duration::from_secs(30))
            .build()?;
        Ok(Scryfall { http, last_call: Mutex::new(None) })
    }

    /// The HTTP client, shared with the image cache (images are not rate-limited).
    pub fn http(&self) -> &reqwest::Client {
        &self.http
    }

    /// Waits until at least `gap` has passed since the previous API call.
    async fn throttle(&self, gap: Duration) {
        let mut last = self.last_call.lock().await;
        if let Some(t) = *last {
            let since = t.elapsed();
            if since < gap {
                tokio::time::sleep(gap - since).await;
            }
        }
        *last = Some(Instant::now());
    }

    /// Looks cards up, 75 at a time. Cards Scryfall cannot match are listed in `not_found`.
    pub async fn collection(&self, ids: &[Identifier]) -> Result<Lookup> {
        let mut out = Lookup { cards: Vec::new(), not_found: Vec::new() };
        for chunk in ids.chunks(BATCH) {
            let body = serde_json::json!({ "identifiers": chunk });
            let text = self.post_with_retry("/cards/collection", &body).await?;
            let raw: serde_json::Value = serde_json::from_str(&text)?;
            let parsed: CollectionResponse = serde_json::from_value(raw.clone())?;
            let raw_cards = raw["data"].as_array().cloned().unwrap_or_default();
            out.cards.extend(parsed.data.into_iter().zip(raw_cards));
            out.not_found.extend(parsed.not_found);
        }
        Ok(out)
    }

    /// Scryfall's rulings for a card (any of its printings), as Scryfall sends them.
    pub async fn rulings(&self, scryfall_id: &str) -> Result<String> {
        let url = format!("{API}/cards/{scryfall_id}/rulings");
        self.send_with_retry(|| self.http.get(&url)).await
    }

    /// The first page of a Scryfall search (175 cards at most), one printing per card, most played on
    /// EDHREC first. A search that matches nothing gives no cards.
    pub async fn search(&self, query: &str) -> Result<Lookup> {
        let url = reqwest::Url::parse_with_params(
            &format!("{API}/cards/search"),
            &[("q", query), ("unique", "cards"), ("order", "edhrec")],
        )
        .map_err(|e| Error::Other(e.to_string()))?;
        let mut out = Lookup { cards: Vec::new(), not_found: Vec::new() };
        let text = match self.send_with_retry(|| self.http.get(url.clone())).await {
            Ok(t) => t,
            Err(Error::Scryfall { status: 404, .. }) => return Ok(out),
            Err(e) => return Err(e),
        };
        let raw: serde_json::Value = serde_json::from_str(&text)?;
        for card in raw["data"].as_array().cloned().unwrap_or_default() {
            // Cards that do not parse (art series, odd layouts) are skipped, not fatal.
            if let Ok(c) = serde_json::from_value::<ScryCard>(card.clone()) {
                out.cards.push((c, card));
            }
        }
        Ok(out)
    }

    /// Every card of a Scryfall search as Scryfall sends it (all pages), one printing per card.
    /// A search that matches nothing gives an empty list.
    pub async fn search_raw(&self, query: &str) -> Result<Vec<serde_json::Value>> {
        self.search_all(query, "cards").await
    }

    /// Every printing matching a Scryfall search (all pages).
    pub async fn search_printings(&self, query: &str) -> Result<Vec<serde_json::Value>> {
        self.search_all(query, "prints").await
    }

    async fn search_all(&self, query: &str, unique: &str) -> Result<Vec<serde_json::Value>> {
        let mut url = reqwest::Url::parse_with_params(&format!("{API}/cards/search"), &[("q", query), ("unique", unique)])
            .map_err(|e| Error::Other(e.to_string()))?;
        let mut out = Vec::new();
        loop {
            let text = match self.send_with_retry(|| self.http.get(url.clone())).await {
                Ok(t) => t,
                Err(Error::Scryfall { status: 404, .. }) => break,
                Err(e) => return Err(e),
            };
            let page: serde_json::Value = serde_json::from_str(&text)?;
            out.extend(page["data"].as_array().cloned().unwrap_or_default());
            match (page["has_more"].as_bool(), page["next_page"].as_str()) {
                (Some(true), Some(next)) => url = reqwest::Url::parse(next).map_err(|e| Error::Other(e.to_string()))?,
                _ => break,
            }
        }
        Ok(out)
    }

    /// Oracle IDs of every card matching a Scryfall search, e.g. `is:commander` (all pages).
    /// A search that matches nothing gives an empty list.
    pub async fn search_oracle_ids(&self, query: &str) -> Result<Vec<String>> {
        #[derive(Deserialize)]
        struct Face {
            oracle_id: Option<String>,
        }
        #[derive(Deserialize)]
        struct Hit {
            oracle_id: Option<String>,
            #[serde(default)]
            card_faces: Vec<Face>,
        }
        #[derive(Deserialize)]
        struct Page {
            data: Vec<Hit>,
            #[serde(default)]
            has_more: bool,
            next_page: Option<String>,
        }
        let mut url = reqwest::Url::parse_with_params(&format!("{API}/cards/search"), &[("q", query), ("unique", "cards")])
            .map_err(|e| Error::Other(e.to_string()))?;
        let mut out = Vec::new();
        loop {
            let text = match self.send_with_retry(|| self.http.get(url.clone())).await {
                Ok(t) => t,
                Err(Error::Scryfall { status: 404, .. }) => break, // no match
                Err(e) => return Err(e),
            };
            let page: Page = serde_json::from_str(&text)?;
            for hit in page.data {
                // Reversible cards keep their oracle ID on the faces.
                match hit.oracle_id {
                    Some(id) => out.push(id),
                    None => out.extend(hit.card_faces.into_iter().filter_map(|f| f.oracle_id)),
                }
            }
            match (page.has_more, page.next_page) {
                (true, Some(next)) => url = reqwest::Url::parse(&next).map_err(|e| Error::Other(e.to_string()))?,
                _ => break,
            }
        }
        out.sort();
        out.dedup();
        Ok(out)
    }

    /// Every card a Scryfall search matches (all pages), with what the offline commander list
    /// keeps: name, colour identity and the art of Scryfall's default printing.
    pub async fn search_commanders(&self, query: &str) -> Result<Vec<crate::games::CommanderOption>> {
        #[derive(Deserialize)]
        struct Art {
            art_crop: Option<String>,
        }
        #[derive(Deserialize)]
        struct Face {
            oracle_id: Option<String>,
            image_uris: Option<Art>,
        }
        #[derive(Deserialize)]
        struct Hit {
            id: String,
            oracle_id: Option<String>,
            name: String,
            #[serde(default)]
            color_identity: Vec<String>,
            image_uris: Option<Art>,
            #[serde(default)]
            card_faces: Vec<Face>,
        }
        #[derive(Deserialize)]
        struct Page {
            data: Vec<Hit>,
            #[serde(default)]
            has_more: bool,
            next_page: Option<String>,
        }
        let mut url = reqwest::Url::parse_with_params(&format!("{API}/cards/search"), &[("q", query), ("unique", "cards")])
            .map_err(|e| Error::Other(e.to_string()))?;
        let mut out: Vec<crate::games::CommanderOption> = Vec::new();
        loop {
            let text = match self.send_with_retry(|| self.http.get(url.clone())).await {
                Ok(t) => t,
                Err(Error::Scryfall { status: 404, .. }) => break,
                Err(e) => return Err(e),
            };
            let page: Page = serde_json::from_str(&text)?;
            for hit in page.data {
                // Reversible cards keep their oracle id and images on the faces.
                let face = hit.card_faces.first();
                let Some(oracle_id) = hit.oracle_id.or_else(|| face.and_then(|f| f.oracle_id.clone())) else { continue };
                let art_url = hit
                    .image_uris
                    .and_then(|a| a.art_crop)
                    .or_else(|| face.and_then(|f| f.image_uris.as_ref()).and_then(|a| a.art_crop.clone()));
                out.push(crate::games::CommanderOption {
                    oracle_id,
                    name: hit.name,
                    color_identity: model::ordered_colors(&hit.color_identity),
                    scryfall_id: hit.id,
                    art_url,
                });
            }
            match (page.has_more, page.next_page) {
                (true, Some(next)) => url = reqwest::Url::parse(&next).map_err(|e| Error::Other(e.to_string()))?,
                _ => break,
            }
        }
        out.sort_by(|a, b| a.oracle_id.cmp(&b.oracle_id));
        out.dedup_by(|a, b| a.oracle_id == b.oracle_id);
        Ok(out)
    }

    /// Every paper printing of one card (English and the like: Scryfall's default languages),
    /// newest first, all pages.
    pub async fn prints_of(&self, oracle_id: &str) -> Result<Vec<(ScryCard, serde_json::Value)>> {
        let q = format!("oracleid:{oracle_id} game:paper");
        let mut url = reqwest::Url::parse_with_params(
            &format!("{API}/cards/search"),
            &[("q", q.as_str()), ("unique", "prints"), ("order", "released")],
        )
        .map_err(|e| Error::Other(e.to_string()))?;
        let mut out = Vec::new();
        loop {
            let text = match self.send_with_retry(|| self.http.get(url.clone())).await {
                Ok(t) => t,
                Err(Error::Scryfall { status: 404, .. }) => break,
                Err(e) => return Err(e),
            };
            let page: serde_json::Value = serde_json::from_str(&text)?;
            for raw in page["data"].as_array().cloned().unwrap_or_default() {
                let card: ScryCard = serde_json::from_value(raw.clone())?;
                out.push((card, raw));
            }
            match (page["has_more"].as_bool(), page["next_page"].as_str()) {
                (Some(true), Some(next)) => url = reqwest::Url::parse(next).map_err(|e| Error::Other(e.to_string()))?,
                _ => break,
            }
        }
        Ok(out)
    }

    /// The card whose name is closest to `name` (`/cards/named?fuzzy=`: typos, missing words, any
    /// case). None when Scryfall finds nothing, or several cards could be meant.
    pub async fn named_fuzzy(&self, name: &str) -> Result<Option<(ScryCard, serde_json::Value)>> {
        let url = format!("{API}/cards/named");
        match self.send_with_retry(|| self.http.get(&url).query(&[("fuzzy", name)])).await {
            Ok(text) => {
                let raw: serde_json::Value = serde_json::from_str(&text)?;
                let card: ScryCard = serde_json::from_value(raw.clone())?;
                Ok(Some((card, raw)))
            }
            Err(Error::Scryfall { status: 404, .. }) => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// The same printing in another language (`/cards/{set}/{number}/{lang}`); None when
    /// Scryfall has no such printing.
    pub async fn printing_in_lang(&self, set: &str, number: &str, lang: &str) -> Result<Option<(ScryCard, serde_json::Value)>> {
        let enc = |s: &str| s.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_string() } else { format!("%{:02X}", c as u32) }).collect::<String>();
        let url = format!("{API}/cards/{}/{}/{}", enc(&set.to_lowercase()), enc(number), enc(lang));
        match self.send_with_retry(|| self.http.get(&url)).await {
            Ok(text) => {
                let raw: serde_json::Value = serde_json::from_str(&text)?;
                let card: ScryCard = serde_json::from_value(raw.clone())?;
                Ok(Some((card, raw)))
            }
            Err(Error::Scryfall { status: 404, .. }) => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// POSTs to the API (see `send_with_retry`).
    async fn post_with_retry(&self, path: &str, body: &serde_json::Value) -> Result<String> {
        self.send_with_retry(|| self.http.post(format!("{API}{path}")).json(body)).await
    }

    /// Sends a request, 500 ms after the previous one, retrying (3 tries) when Scryfall answers
    /// 429 "too many requests". Other errors come back as `Error::Scryfall` with Scryfall's details.
    async fn send_with_retry(&self, build: impl Fn() -> reqwest::RequestBuilder) -> Result<String> {
        let mut attempt = 0;
        loop {
            self.throttle(COLLECTION_GAP.max(MIN_GAP)).await;
            let resp = build().header("Accept", "application/json").send().await?;
            let status = resp.status();
            if status.as_u16() == 429 && attempt < 2 {
                attempt += 1;
                let wait = resp
                    .headers()
                    .get("retry-after")
                    .and_then(|v| v.to_str().ok())
                    .and_then(|v| v.parse::<u64>().ok())
                    .unwrap_or(2);
                tokio::time::sleep(Duration::from_secs(wait)).await;
                continue;
            }
            let text = resp.text().await?;
            if !status.is_success() {
                let details = serde_json::from_str::<serde_json::Value>(&text)
                    .ok()
                    .and_then(|v| v["details"].as_str().map(String::from))
                    .unwrap_or(text);
                return Err(Error::Scryfall { status: status.as_u16(), details });
            }
            return Ok(text);
        }
    }
}

/// Turns a line typed by the user into an identifier: a Scryfall ID if it looks like one, else a card name.
pub fn identifier_from_line(line: &str) -> Option<Identifier> {
    let line = line.trim();
    if line.is_empty() {
        return None;
    }
    let is_uuid = line.len() == 36
        && line.chars().enumerate().all(|(i, c)| match i {
            8 | 13 | 18 | 23 => c == '-',
            _ => c.is_ascii_hexdigit(),
        });
    Some(if is_uuid {
        Identifier::Id { id: line.to_lowercase() }
    } else {
        Identifier::Name { name: line.to_string() }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_become_identifiers() {
        assert_eq!(
            identifier_from_line(" 1a9945ec-0996-434e-b177-97203eabaf24 "),
            Some(Identifier::Id { id: "1a9945ec-0996-434e-b177-97203eabaf24".into() })
        );
        assert_eq!(
            identifier_from_line("Sol Ring"),
            Some(Identifier::Name { name: "Sol Ring".into() })
        );
        assert_eq!(identifier_from_line("   "), None);
    }

    #[test]
    fn identifiers_serialise_as_scryfall_expects() {
        let v = serde_json::to_value(vec![
            Identifier::Id { id: "x".into() },
            Identifier::Name { name: "Sol Ring".into() },
            Identifier::SetNumber { set: "m20".into(), collector_number: "141".into() },
        ])
        .unwrap();
        assert_eq!(
            v,
            serde_json::json!([{"id":"x"},{"name":"Sol Ring"},{"set":"m20","collector_number":"141"}])
        );
    }
}
