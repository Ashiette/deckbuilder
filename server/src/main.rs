//! Khonsu sync server (`deckbuilder-server`), for any Linux machine: a Raspberry Pi at home, a
//! small rented server... `server-php/` is the same server for ordinary web hosts.
//!
//! Keeps the latest state of every synced record (boxes, decks, copies, deck slots, sorted-out
//! shared cards) and hands each device the changes the others made. The rules (who wins a
//! conflict, what a device gets back) live in `deckbuilder-sync`, shared with the app.
//!
//! Settings, from the environment (the systemd unit reads them from /etc/deckbuilder-sync.env):
//! - DECKBUILDER_LISTEN  address to listen on: 127.0.0.1:8787 behind a reverse proxy that adds
//!   HTTPS, or a private address (VPN, home network) such as 10.8.0.1:8787
//! - DECKBUILDER_TOKEN   the shared secret the app sends (at least 16 characters)
//! - DECKBUILDER_DATA    folder for the data, default /var/lib/deckbuilder-sync
//! - DECKBUILDER_BACKUP_DAYS  nightly copies kept, default 14
//!
//! Data: `records.jsonl`, one JSON line per record. Each push is appended and flushed to disk
//! before the server answers; the file is rewritten without old versions at start and nightly.
//! Backups: `backups/records-YYYY-MM-DD.jsonl`, one a day.

use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use deckbuilder_sync::{Outcome, PROTOCOL, PullResponse, PushRequest, PushResponse, Status, Store};
use serde::Deserialize;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::sync::Mutex;

struct Server {
    store: Mutex<Store>,
    token: String,
    data: PathBuf,
    backup_days: usize,
}

type Shared = Arc<Server>;

fn records_path(data: &Path) -> PathBuf {
    data.join("records.jsonl")
}

fn env(name: &str) -> Option<String> {
    std::env::var(name).ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}

fn fail(msg: impl std::fmt::Display) -> ! {
    eprintln!("deckbuilder-server: {msg}");
    std::process::exit(1);
}

#[tokio::main]
async fn main() {
    if std::env::args().any(|a| a == "--version" || a == "-V") {
        println!("deckbuilder-server {} (Khonsu sync version {PROTOCOL})", env!("CARGO_PKG_VERSION"));
        return;
    }
    let listen = env("DECKBUILDER_LISTEN").unwrap_or_else(|| fail("set DECKBUILDER_LISTEN (e.g. 127.0.0.1:8787)"));
    let token = env("DECKBUILDER_TOKEN").unwrap_or_else(|| fail("set DECKBUILDER_TOKEN"));
    if token.len() < 16 {
        fail("DECKBUILDER_TOKEN must be at least 16 characters");
    }
    let data = PathBuf::from(env("DECKBUILDER_DATA").unwrap_or_else(|| "/var/lib/deckbuilder-sync".into()));
    let backup_days = env("DECKBUILDER_BACKUP_DAYS").and_then(|d| d.parse().ok()).unwrap_or(14);

    fs::create_dir_all(data.join("backups")).unwrap_or_else(|e| fail(format!("cannot create {}: {e}", data.display())));
    let store = match fs::read_to_string(records_path(&data)) {
        Ok(text) => Store::from_lines(&text).unwrap_or_else(|e| fail(format!("records.jsonl is damaged ({e}); restore a backup"))),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Store::new(),
        Err(e) => fail(format!("cannot read records.jsonl: {e}")),
    };
    rewrite(&data, &store).unwrap_or_else(|e| fail(format!("cannot write records.jsonl: {e}")));
    println!("deckbuilder-server: {} records, change {}, listening on {listen}", store.len(), store.seq());

    let server = Arc::new(Server { store: Mutex::new(store), token, data, backup_days });
    tokio::spawn(nightly(server.clone()));

    let listener = tokio::net::TcpListener::bind(&listen)
        .await
        .unwrap_or_else(|e| fail(format!("cannot listen on {listen}: {e} (does this machine have that address yet?)")));
    axum::serve(listener, router(server))
        .with_graceful_shutdown(async {
            let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).expect("signal handler");
            tokio::select! {
                _ = term.recv() => {}
                _ = tokio::signal::ctrl_c() => {}
            }
        })
        .await
        .unwrap_or_else(|e| fail(e));
}

fn router(server: Shared) -> Router {
    Router::new()
        .route("/status", get(status))
        .route("/push", post(push))
        .route("/pull", get(pull))
        // A first sync sends the whole collection at once.
        .layer(DefaultBodyLimit::max(64 * 1024 * 1024))
        .with_state(server)
}

/// The token check, taking the same time whatever the guess (so it cannot be found bit by bit).
/// The app sends it twice: "Authorization: Bearer …" and "X-Khonsu-Token" (for PHP hosts).
fn authorised(server: &Server, headers: &HeaderMap) -> Result<(), Response> {
    let given = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .or_else(|| headers.get("x-khonsu-token").and_then(|v| v.to_str().ok()))
        .unwrap_or("");
    let (a, b) = (given.as_bytes(), server.token.as_bytes());
    let same = a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0;
    if same { Ok(()) } else { Err((StatusCode::UNAUTHORIZED, "wrong or missing token").into_response()) }
}

async fn status(State(server): State<Shared>, headers: HeaderMap) -> Result<Json<Status>, Response> {
    authorised(&server, &headers)?;
    Ok(Json(server.store.lock().await.status()))
}

async fn push(State(server): State<Shared>, headers: HeaderMap, Json(req): Json<PushRequest>) -> Result<Json<PushResponse>, Response> {
    authorised(&server, &headers)?;
    if req.protocol != PROTOCOL {
        let msg = format!("the app speaks sync version {}, the server {PROTOCOL}: update both", req.protocol);
        return Err((StatusCode::CONFLICT, msg).into_response());
    }
    let mut store = server.store.lock().await;
    let resp = store.push(&req);
    // Write what was stored before answering, so an accepted change is never lost.
    let mut lines = String::new();
    if let Some(l) = store.name_line(&req.device) {
        lines.push_str(&l);
        lines.push('\n');
    }
    for r in resp.results.iter().filter(|r| !matches!(r.outcome, Outcome::Rejected { .. })) {
        if let Some(l) = store.line_of(&r.table, &r.uid) {
            lines.push_str(&l);
            lines.push('\n');
        }
    }
    append(&server.data, &lines).map_err(|e| {
        eprintln!("deckbuilder-server: cannot write records.jsonl: {e}");
        (StatusCode::INTERNAL_SERVER_ERROR, format!("the server could not save: {e}")).into_response()
    })?;
    let conflicts = resp.results.iter().filter(|r| !matches!(r.outcome, Outcome::Accepted)).count();
    println!("push from {}: {} changes, {conflicts} conflicts, now at {}", req.device_name, req.changes.len(), resp.seq);
    Ok(Json(resp))
}

#[derive(Deserialize)]
struct PullQuery {
    since: u64,
    device: String,
}

async fn pull(State(server): State<Shared>, headers: HeaderMap, Query(q): Query<PullQuery>) -> Result<Json<PullResponse>, Response> {
    authorised(&server, &headers)?;
    Ok(Json(server.store.lock().await.pull(q.since, &q.device)))
}

fn append(data: &Path, lines: &str) -> std::io::Result<()> {
    let mut f = OpenOptions::new().create(true).append(true).open(records_path(data))?;
    f.write_all(lines.as_bytes())?;
    f.sync_all()
}

/// Writes the whole store to a new file, then swaps it in (never a half-written file).
fn write_whole(path: &Path, store: &Store) -> std::io::Result<()> {
    let tmp = path.with_extension("tmp");
    let mut f = File::create(&tmp)?;
    f.write_all(store.to_lines().as_bytes())?;
    f.sync_all()?;
    fs::rename(&tmp, path)
}

fn rewrite(data: &Path, store: &Store) -> std::io::Result<()> {
    write_whole(&records_path(data), store)
}

/// "2026-12-10" for a time in seconds since 1970 (UTC), without a date library.
fn date(secs: u64) -> String {
    let z = (secs / 86_400) as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

/// Once an hour: if today has no backup yet, write one, tidy records.jsonl, drop old backups.
async fn nightly(server: Shared) {
    let mut tick = tokio::time::interval(Duration::from_secs(3600));
    loop {
        tick.tick().await;
        let today = date(SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0));
        let dir = server.data.join("backups");
        let file = dir.join(format!("records-{today}.jsonl"));
        if file.exists() {
            continue;
        }
        let store = server.store.lock().await;
        let result = write_whole(&file, &store).and_then(|_| rewrite(&server.data, &store));
        drop(store);
        match result {
            Ok(()) => println!("backup written: {}", file.display()),
            Err(e) => eprintln!("deckbuilder-server: backup failed: {e}"),
        }
        let mut old: Vec<PathBuf> = fs::read_dir(&dir)
            .map(|it| it.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.extension().is_some_and(|x| x == "jsonl")).collect())
            .unwrap_or_default();
        old.sort();
        let excess = old.len().saturating_sub(server.backup_days.max(1));
        for p in &old[..excess] {
            let _ = fs::remove_file(p);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates() {
        assert_eq!(date(0), "1970-01-01");
        assert_eq!(date(951_782_400), "2000-02-29");
        assert_eq!(date(1_796_860_800), "2026-12-10");
    }
}
