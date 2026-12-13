//! Card image cache.
//!
//! Images are saved once in `<app data>/images/<size>/<scryfall id>[_back].<ext>` and kept:
//! the picture of a given printing never changes. The interface shows them through the
//! `img` URL scheme (see `handle_request`), which downloads an image the first time it is asked for.
//! Images come from Scryfall's file servers, which have no rate limit; a few downloads run at once.

use crate::db::{self, ImageSize};
use crate::error::{Error, Result};
use crate::AppState;
use futures::stream::{self, StreamExt};
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::Semaphore;

/// Downloads running at the same time.
const PARALLEL: usize = 6;

pub struct ImageCache {
    root: PathBuf,
    slots: Arc<Semaphore>,
}

impl ImageCache {
    pub fn new(root: PathBuf) -> Self {
        ImageCache { root, slots: Arc::new(Semaphore::new(PARALLEL)) }
    }

    fn path(&self, id: &str, size: ImageSize, back: bool) -> PathBuf {
        let file = format!("{id}{}.{}", if back { "_back" } else { "" }, size.extension());
        self.root.join(size.name()).join(file)
    }

    /// The picture of a copy token drawn by the interface (see `proxies`): `<kind>-<id>.png`.
    pub fn token_path(&self, kind: &str, id: &str) -> PathBuf {
        self.root.join("tokens").join(format!("{kind}-{id}.png"))
    }

    /// Deletes the downloaded pictures (Settings › Data): they come back from Scryfall when shown.
    /// Copy tokens drawn by the app are kept (they can't be downloaded again).
    pub fn clear(&self) -> u64 {
        let mut n = 0;
        if let Ok(dirs) = std::fs::read_dir(&self.root) {
            for dir in dirs.flatten() {
                if dir.file_name() == "tokens" {
                    continue;
                }
                for f in std::fs::read_dir(dir.path()).into_iter().flatten().flatten() {
                    if std::fs::remove_file(f.path()).is_ok() {
                        n += 1;
                    }
                }
            }
        }
        n
    }

    /// Size on disk and number of files.
    pub fn usage(&self) -> (u64, u64) {
        let (mut bytes, mut files) = (0, 0);
        if let Ok(dirs) = std::fs::read_dir(&self.root) {
            for dir in dirs.flatten() {
                for f in std::fs::read_dir(dir.path()).into_iter().flatten().flatten() {
                    if let Ok(m) = f.metadata() {
                        bytes += m.len();
                        files += 1;
                    }
                }
            }
        }
        (bytes, files)
    }
}

/// Returns the image's bytes, downloading and saving it first if it is not cached yet.
pub async fn get(state: &AppState, id: &str, size: ImageSize, back: bool) -> Result<Vec<u8>> {
    let path = state.images.path(id, size, back);
    if let Ok(bytes) = tokio_read(&path).await {
        return Ok(bytes);
    }
    let url = {
        let conn = state.db.lock().map_err(|_| Error::Other("database lock poisoned".into()))?;
        db::image_url(&conn, id, size, back)?
    }
    .ok_or_else(|| Error::Other(format!("no {} image known for {id}", size.name())))?;

    let _slot = state.images.slots.acquire().await.map_err(|e| Error::Other(e.to_string()))?;
    // Another request may have saved it while this one waited for a slot.
    if let Ok(bytes) = tokio_read(&path).await {
        return Ok(bytes);
    }
    let resp = state.scryfall.http().get(&url).send().await?.error_for_status()?;
    let bytes = resp.bytes().await?.to_vec();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    // Write to a temporary name first, so a cut download never leaves a broken image behind.
    let tmp = path.with_extension("part");
    std::fs::write(&tmp, &bytes)?;
    std::fs::rename(&tmp, &path)?;
    Ok(bytes)
}

async fn tokio_read(path: &PathBuf) -> std::io::Result<Vec<u8>> {
    let p = path.clone();
    tauri::async_runtime::spawn_blocking(move || std::fs::read(p))
        .await
        .unwrap_or_else(|e| Err(std::io::Error::other(e.to_string())))
}

/// Downloads the given images in advance (e.g. every thumbnail after an import).
/// Returns how many could not be fetched.
pub async fn prefetch(state: &AppState, ids: Vec<String>, size: ImageSize) -> usize {
    stream::iter(ids)
        .map(|id| async move { get(state, &id, size, false).await.is_err() })
        .buffer_unordered(PARALLEL)
        .filter(|failed| futures::future::ready(*failed))
        .count()
        .await
}

/// Parses an image URL path such as `/small/<id>` or `/normal/<id>/back`.
/// The interface builds it with `convertFileSrc`, which percent-encodes the slashes.
pub fn parse_path(raw_path: &str) -> Option<(String, ImageSize, bool)> {
    let path = percent_decode(raw_path);
    let mut parts = path.trim_matches('/').split('/');
    let size = ImageSize::parse(parts.next()?)?;
    let id = parts.next()?.to_string();
    let back = matches!(parts.next(), Some("back"));
    let valid = id.len() == 36 && id.chars().all(|c| c.is_ascii_hexdigit() || c == '-');
    valid.then_some((id, size, back))
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(b) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(b);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Answers a request made to the `img` URL scheme.
pub async fn handle_request(state: &AppState, path: &str) -> tauri::http::Response<Vec<u8>> {
    use tauri::http::Response;
    let Some((id, size, back)) = parse_path(path) else {
        return Response::builder().status(400).body(b"bad image path".to_vec()).unwrap();
    };
    match get(state, &id, size, back).await {
        Ok(bytes) => Response::builder()
            .status(200)
            .header("Content-Type", if size == ImageSize::Png { "image/png" } else { "image/jpeg" })
            .header("Access-Control-Allow-Origin", "*")
            .body(bytes)
            .unwrap(),
        Err(e) => Response::builder().status(404).body(e.to_string().into_bytes()).unwrap(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn image_paths() {
        let id = "1a9945ec-0996-434e-b177-97203eabaf24";
        assert_eq!(parse_path(&format!("/small%2F{id}")), Some((id.into(), ImageSize::Small, false)));
        assert_eq!(parse_path(&format!("/normal/{id}/back")), Some((id.into(), ImageSize::Normal, true)));
        assert_eq!(parse_path("/huge/abc"), None);
        assert_eq!(parse_path("/small/../../etc/passwd"), None);
    }
}
