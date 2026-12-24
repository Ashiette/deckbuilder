//! The card scanner (the work is done in `scan-core`): loading it, keeping its card list up to date.
//! The list of every printing comes with the app; new sets are learnt from Scryfall on this device and
//! kept in `<app data>/cards.scan`. No picture leaves the device: recognising needs no network.

use crate::AppState;
use crate::error::{Error, Result};
use base64::Engine;
use futures::stream::{self, StreamExt};
use khonsu_scan::{Effort, Scanner};
use khonsu_scan::look::fingerprint;
use khonsu_scan::image::{Rgb, whole};
use khonsu_scan::index::{Builder, Index};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

pub use khonsu_scan::Found;

/// Every paper printing when the app was built (scripts/build-scan-index.sh).
static CARDS: &[u8] = include_bytes!("../../scan-core/data/cards.scan");
/// PaddleOCR's English text model (Apache 2.0).
static READER: &[u8] = include_bytes!("../../scan-core/data/reader.onnx");
/// New cards' pictures downloaded at the same time.
const PARALLEL: usize = 6;

pub struct Scan {
    /// The card list with the new sets, when some were learnt.
    newer: PathBuf,
    scanner: Mutex<Option<Arc<Scanner>>>,
}

#[derive(Serialize)]
pub struct Ready {
    /// Day the card list is from (2026-12-24) and its printings.
    date: String,
    printings: usize,
}

fn other(e: impl ToString) -> Error {
    Error::Other(e.to_string())
}

impl Scan {
    pub fn new(newer: PathBuf) -> Scan {
        Scan { newer, scanner: Mutex::new(None) }
    }

    /// The learnt list if it is newer than the app's (an app update can bring a better one).
    fn index(newer: &PathBuf) -> Result<Index> {
        let own = Index::read(CARDS).map_err(other)?;
        match std::fs::read(newer).ok().and_then(|b| Index::read(&b).ok()) {
            Some(i) if i.date > own.date => Ok(i),
            _ => Ok(own),
        }
    }

    async fn scanner(&self) -> Result<Arc<Scanner>> {
        if let Some(s) = self.scanner.lock().map_err(other)?.clone() {
            return Ok(s);
        }
        let newer = self.newer.clone();
        let made = tauri::async_runtime::spawn_blocking(move || Scanner::new(Self::index(&newer)?, READER).map_err(other)).await.map_err(other)??;
        // Two calls at once: the first one's is kept.
        Ok(self.scanner.lock().map_err(other)?.get_or_insert_with(|| Arc::new(made)).clone())
    }

    pub async fn ready(&self) -> Result<Ready> {
        let s = self.scanner().await?;
        Ok(Ready { date: s.index.date.clone(), printings: s.index.sides.len() })
    }

    /// `deep`, `glance` and `known`: see `khonsu_scan::Effort`. Without a guide, a photo taken before.
    pub async fn recognise(&self, jpeg: String, guide: Option<[f32; 4]>, deep: bool, glance: bool, known: Option<String>) -> Result<Option<Found>> {
        let s = self.scanner().await?;
        tauri::async_runtime::spawn_blocking(move || {
            let jpeg = base64::engine::general_purpose::STANDARD.decode(jpeg).map_err(other)?;
            match guide {
                Some(g) => s.recognise_frame(&jpeg, g, Effort { deep, glance, known: known.as_deref() }),
                None => s.recognise_photo(&jpeg),
            }
            .map_err(other)
        })
        .await
        .map_err(other)?
    }

    pub fn close(&self) {
        if let Ok(mut s) = self.scanner.lock() {
            *s = None;
        }
    }
}

/// Adds the printings released since a month before the list was made (Scryfall's pictures of a set can
/// come after its cards). The new list replaces the old one only when every step worked.
pub async fn update(state: &AppState) -> Result<usize> {
    let newer = state.scan.newer.clone();
    let index = tauri::async_runtime::spawn_blocking(move || Scan::index(&newer)).await.map_err(other)??;
    let (since, today): (String, String) = {
        let conn = state.db.lock().map_err(other)?;
        conn.query_row("SELECT date(?1, '-30 day'), date('now')", [&index.date], |r| Ok((r.get(0)?, r.get(1)?)))?
    };
    let cards = state.scryfall.search_printings(&format!("game:paper date>={since} date<={today}")).await?;
    let mut builder = Builder::new(index);
    let new: Vec<_> = cards.iter().flat_map(|c| builder.sides(c)).collect();
    let http = state.scryfall.http();
    let done: Vec<_> = stream::iter(new)
        .map(|(mut side, url)| async move {
            let bytes = http.get(&url).send().await?.error_for_status()?.bytes().await?;
            let made = tauri::async_runtime::spawn_blocking(move || {
                let img = Rgb::from_jpeg(&bytes).ok()?;
                side.print = fingerprint(&img, &whole(img.w, img.h)).bits;
                Some(side)
            });
            Ok::<_, Error>(made.await.map_err(other)?)
        })
        .buffer_unordered(PARALLEL)
        .collect()
        .await;
    let mut added = 0;
    for side in done {
        if let Some(s) = side? {
            builder.push(s);
            added += 1;
        }
    }
    let file = state.scan.newer.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let part = file.with_extension("part");
        std::fs::write(&part, builder.finish(today).write())?;
        std::fs::rename(&part, &file)
    })
    .await
    .map_err(other)??;
    state.scan.close();
    Ok(added)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The files built into the app can be read, and the scanner starts.
    #[test]
    fn the_scanner_starts() {
        let s = Scanner::new(Index::read(CARDS).unwrap(), READER).unwrap();
        assert!(s.index.sides.len() > 20_000);
        assert!(s.index.set_by_code("LEA").is_some());
    }
}
