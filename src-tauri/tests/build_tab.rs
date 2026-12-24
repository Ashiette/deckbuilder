//! Build tab: commanders owned, cards owned in a colour identity, a deck created as a plan.
//! Offline (the basic land is already known, so nothing is fetched).

use deckbuilder_lib::import::CsvRow;
use deckbuilder_lib::{advice, db, decks, images::ImageCache, library, scryfall::Scryfall, AppState};
use rusqlite::params;
use std::sync::Mutex;

fn card(conn: &rusqlite::Connection, oracle: &str, name: &str, type_line: &str, ci: &str) {
    conn.execute(
        "INSERT INTO card (oracle_id, name, layout, cmc, type_line, colors, color_identity, produced_mana,
            keywords, game_changer, faces, tokens, updated_at, commander_legality)
         VALUES (?1, ?2, 'normal', 2, ?3, ?4, ?4, '', '[]', 0, '[]', '[]', 0, 'legal')",
        params![oracle, name, type_line, ci],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO printing (scryfall_id, oracle_id, set_code, set_name, collector_number, rarity, lang, raw, updated_at)
         VALUES (?1, ?2, 's', 'S', '1', 'rare', 'en', '{}', 0)",
        params![format!("p-{oracle}"), oracle],
    )
    .unwrap();
}

fn row(id: &str) -> CsvRow {
    CsvRow {
        line: 0,
        name: String::new(),
        scryfall_id: id.into(),
        qty: 1,
        finish: "normal".into(),
        condition: None,
        lang: None,
        is_proxy: false,
        purchase_price: None,
        added_at: None,
    }
}

#[tokio::test]
async fn new_deck_from_an_owned_commander() {
    let state = AppState {
        db: Mutex::new(db::open_in_memory().unwrap()),
        scryfall: Scryfall::new().unwrap(),
        images: ImageCache::new(std::env::temp_dir().join("deckbuilder-test-images")), scan: deckbuilder_lib::scan::Scan::new(std::env::temp_dir().join("deckbuilder-test-cards.scan")),
    };
    {
        let mut conn = state.db.lock().unwrap();
        card(&conn, "rata", "Ratadrabik of Urborg", "Legendary Creature — Zombie Wizard", "WB");
        card(&conn, "pact", "Grave Pact", "Enchantment", "B");
        card(&conn, "bolt", "Lightning Bolt", "Instant", "R");
        card(&conn, "ring", "Sol Ring", "Artifact", "");
        card(&conn, "swamp", "Swamp", "Basic Land — Swamp", "B");
        library::replace_box(&mut conn, "Box", &[row("p-rata"), row("p-pact"), row("p-bolt"), row("p-ring")]).unwrap();
    }
    let cands = advice::commander_candidates(&state.db.lock().unwrap()).unwrap();
    assert_eq!(cands.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["Ratadrabik of Urborg"], "list not downloaded: legendary creatures");

    let owned = advice::owned_in_identity(&state.db.lock().unwrap(), "WB").unwrap();
    let names: Vec<&str> = owned.iter().map(|s| s.name.as_str()).collect();
    // By type section (creatures, artifacts, enchantments), then by name.
    assert_eq!(names, ["Ratadrabik of Urborg", "Sol Ring", "Grave Pact"], "Lightning Bolt is red");

    let deck = advice::create_deck(&state, "Zombies", &["rata".into()], &["pact".into(), "ring".into()], &[("Swamp".into(), 30)])
        .await
        .unwrap();
    let v = decks::deck_view(&state.db.lock().unwrap(), deck).unwrap();
    assert_eq!(v.commanders[0].name, "Ratadrabik of Urborg");
    assert_eq!(v.slots.iter().map(|s| s.qty).sum::<i64>(), 33);
    assert!(v.slots.iter().filter(|s| s.name != "Swamp").all(|s| s.status == decks::Status::InBox), "a plan: the cards stay in the box");
    assert!(advice::create_deck(&state, "Zombies", &["rata".into()], &[], &[]).await.is_err(), "name taken");
}

#[tokio::test]
async fn new_deck_from_a_commander_not_owned() {
    let state = AppState {
        db: Mutex::new(db::open_in_memory().unwrap()),
        scryfall: Scryfall::new().unwrap(),
        images: ImageCache::new(std::env::temp_dir().join("deckbuilder-test-images")), scan: deckbuilder_lib::scan::Scan::new(std::env::temp_dir().join("deckbuilder-test-cards.scan")),
    };
    {
        let conn = state.db.lock().unwrap();
        // Stored as online_commander stores it: the card is known, no copy owned.
        card(&conn, "teysa", "Teysa Karlov", "Legendary Creature — Human Advisor", "WB");
        card(&conn, "swamp", "Swamp", "Basic Land — Swamp", "B");
    }
    assert!(advice::commander_candidates(&state.db.lock().unwrap()).unwrap().is_empty(), "not owned: not in Mine");
    let c = advice::commander_candidate(&state.db.lock().unwrap(), "teysa").unwrap().expect("known card");
    assert_eq!((c.name.as_str(), c.scryfall_id.as_str(), c.in_boxes), ("Teysa Karlov", "p-teysa", 0));
    assert!(advice::commander_candidate(&state.db.lock().unwrap(), "nobody").unwrap().is_none());

    let deck = advice::create_deck(&state, "Teysa", &["teysa".into()], &[], &[("Swamp".into(), 10)]).await.unwrap();
    let v = decks::deck_view(&state.db.lock().unwrap(), deck).unwrap();
    assert_eq!(v.commanders[0].name, "Teysa Karlov");
}
