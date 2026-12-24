//! An opponent's commander that isn't in the database, opened from the game table: fetched from Scryfall.
//! Network needed: `cargo test --test commander_live -- --ignored`.

use deckbuilder_lib::{collection, db, images::ImageCache, scryfall::Scryfall, AppState};
use std::sync::Mutex;

#[tokio::test]
#[ignore = "network"]
async fn an_unknown_commander_is_fetched() {
    let new_state = || AppState {
        db: Mutex::new(db::open_in_memory().unwrap()),
        scryfall: Scryfall::new().unwrap(),
        images: ImageCache::new(std::env::temp_dir().join("deckbuilder-test-images")), scan: deckbuilder_lib::scan::Scan::new(std::env::temp_dir().join("deckbuilder-test-cards.scan")),
    };
    // As the offline list knows them: the same query as the weekly refresh, for one commander.
    let state = new_state();
    let c = state.scryfall.search_commanders("is:commander !\"Atraxa, Praetors' Voice\"").await.unwrap().remove(0);

    // By its printing; without one; with an id Scryfall doesn't know.
    for printing in [Some(c.scryfall_id.as_str()), None, Some("00000000-0000-4000-8000-000000000000")] {
        let state = new_state();
        assert!(collection::card_detail(&state.db.lock().unwrap(), &c.oracle_id).is_err(), "not stored yet");
        collection::ensure_card(&state, &c.oracle_id, printing).await.unwrap();
        let d = collection::card_detail(&state.db.lock().unwrap(), &c.oracle_id).unwrap();
        assert_eq!(d.name, "Atraxa, Praetors' Voice");
        assert!(d.oracle_text.unwrap().contains("proliferate"));
        assert!(d.copies.is_empty() && !d.prices.is_empty(), "nothing owned, a printing to show");
    }
}
