//! The app's sync code against the real server, over HTTP. Run by `scripts/test-sync.sh`,
//! which starts the server on this computer and passes its address and token.

use deckbuilder_lib::import::CsvRow;
use deckbuilder_lib::sync_client::{sync_now, FirstSync, SyncOutcome};
use deckbuilder_lib::{db, images, library, scryfall, sync_db, AppState};
use rusqlite::params;
use std::sync::Mutex;

fn device(name: &str) -> AppState {
    let conn = db::open_in_memory().unwrap();
    for (oracle, card, printing) in [("o-sol", "Sol Ring", "p-sol"), ("o-sheo", "Sheoldred", "p-sheo")] {
        conn.execute(
            "INSERT INTO card (oracle_id, name, layout, cmc, type_line, colors, color_identity, produced_mana,
                keywords, game_changer, faces, tokens, updated_at)
             VALUES (?1, ?2, 'normal', 1, 'Artifact', '', '', '', '[]', 0, '[]', '[]', 0)",
            params![oracle, card],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO printing (scryfall_id, oracle_id, set_code, set_name, collector_number, rarity, lang, raw, updated_at)
             VALUES (?1, ?2, 'S', 'S', '1', 'rare', 'en', '{}', 0)",
            params![printing, oracle],
        )
        .unwrap();
    }
    sync_db::start_tracking(&conn).unwrap();
    let url = std::env::var("DECKBUILDER_TEST_SERVER").expect("run through scripts/test-sync.sh");
    let token = std::env::var("DECKBUILDER_TEST_TOKEN").unwrap();
    sync_db::set_settings(&conn, &url, Some(&token), name).unwrap();
    let tmp = std::env::temp_dir().join(format!("deckbuilder-sync-test-{name}"));
    AppState { db: Mutex::new(conn), scryfall: scryfall::Scryfall::new().unwrap(), images: images::ImageCache::new(tmp), scan: deckbuilder_lib::scan::Scan::new(std::env::temp_dir().join("deckbuilder-test-cards.scan")) }
}

fn row(id: &str, qty: i64) -> CsvRow {
    CsvRow {
        line: 0,
        name: String::new(),
        scryfall_id: id.into(),
        qty,
        finish: "normal".into(),
        condition: None,
        lang: None,
        is_proxy: false,
        purchase_price: None,
        added_at: None,
    }
}

fn snapshot(s: &AppState) -> Vec<(String, String, Option<serde_json::Value>)> {
    let mut v: Vec<_> =
        sync_db::all_records(&s.db.lock().unwrap()).unwrap().into_iter().map(|c| (c.table, c.uid, c.data)).collect();
    v.sort_by(|a, b| (&a.0, &a.1).cmp(&(&b.0, &b.1)));
    v
}

#[tokio::test]
#[ignore = "needs a running server: scripts/test-sync.sh"]
async fn phone_then_pc() {
    let phone = device("Phone");
    let pc = device("PC");
    library::replace_box(&mut phone.db.lock().unwrap(), "Red", &[row("p-sol", 2), row("p-sheo", 1)]).unwrap();
    library::replace_box(&mut pc.db.lock().unwrap(), "Old PC box", &[row("p-sol", 1)]).unwrap();

    // The phone goes first, onto the empty server.
    match sync_now(&phone, None).await.unwrap().0 {
        SyncOutcome::Done { sent, conflicts, .. } => assert_eq!((sent, conflicts), (3, 0)),
        o => panic!("{o:?}"),
    }
    // The PC has data of its own: it is asked, then replaces it with the server's.
    assert!(matches!(sync_now(&pc, None).await.unwrap().0, SyncOutcome::NeedsChoice { server_records: 3 }));
    match sync_now(&pc, Some(FirstSync::Replace)).await.unwrap().0 {
        SyncOutcome::Done { sent, received, .. } => assert_eq!((sent, received), (0, 3)),
        o => panic!("{o:?}"),
    }
    assert_eq!(snapshot(&pc), snapshot(&phone));

    // A change on the PC reaches the phone.
    pc.db.lock().unwrap().execute("UPDATE copy SET qty = 4 WHERE scryfall_id = 'p-sol'", []).unwrap();
    sync_now(&pc, None).await.unwrap();
    match sync_now(&phone, None).await.unwrap().0 {
        SyncOutcome::Done { received, .. } => assert_eq!(received, 1),
        o => panic!("{o:?}"),
    }
    assert_eq!(snapshot(&pc), snapshot(&phone));

    // The server loses its data (here: another, empty server, put in place of the saved address
    // the way a restored server would look; a new address in Settings would be a first sync):
    // both devices send everything again, without false conflicts, and still agree.
    let empty = std::env::var("DECKBUILDER_TEST_SERVER2").unwrap();
    for (dev, name) in [(&phone, "Phone"), (&pc, "PC")] {
        dev.db.lock().unwrap().execute("UPDATE sync_state SET url = ?1", [&empty]).unwrap();
        match sync_now(dev, None).await.unwrap().0 {
            SyncOutcome::Done { sent, conflicts, .. } => assert_eq!((sent, conflicts), (3, 0), "{name}"),
            o => panic!("{o:?}"),
        }
    }
    sync_now(&phone, None).await.unwrap();
    assert_eq!(snapshot(&pc), snapshot(&phone));

    // A wrong token is refused with a clear message.
    sync_db::set_settings(&pc.db.lock().unwrap(), &std::env::var("DECKBUILDER_TEST_SERVER").unwrap(), Some("wrong-token-wrong-token"), "PC")
        .unwrap();
    let err = sync_now(&pc, None).await.unwrap_err().to_string();
    assert!(err.contains("refused the token"), "{err}");
}
