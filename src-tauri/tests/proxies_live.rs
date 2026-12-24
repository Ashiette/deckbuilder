//! The proxy sheet end to end against the real Scryfall: a card (in French), a double-faced
//! card, a token and a Zombie copy. Network needed: `cargo test -- --ignored`.

use deckbuilder_lib::scryfall::Identifier;
use deckbuilder_lib::{db, images::ImageCache, proxies, scryfall::Scryfall, AppState};
use std::sync::Mutex;

#[tokio::test]
#[ignore = "network"]
async fn sheet_from_real_cards() {
    let state = AppState {
        db: Mutex::new(db::open_in_memory().unwrap()),
        scryfall: Scryfall::new().unwrap(),
        images: ImageCache::new(std::env::temp_dir().join("deckbuilder-test-images")), scan: deckbuilder_lib::scan::Scan::new(std::env::temp_dir().join("deckbuilder-test-cards.scan")),
    };
    let names = ["Sol Ring", "Delver of Secrets", "Gisa, the Hellraiser"];
    let ids: Vec<Identifier> = names.iter().map(|n| Identifier::Name { name: n.to_string() }).collect();
    let lookup = state.scryfall.collection(&ids).await.unwrap();
    let printing: Vec<String> = lookup.cards.iter().map(|(c, _)| c.id.clone()).collect();
    let token = lookup.cards[2].0.all_parts.as_ref().unwrap().iter().find(|p| p.component == "token").unwrap().id.clone();
    db::store_cards(&mut state.db.lock().unwrap(), &lookup.cards).unwrap();
    proxies::ensure_printing(&state, &token).await.unwrap();
    {
        let conn = state.db.lock().unwrap();
        proxies::add(&conn, "card", &printing[0], 2, None, "fr").unwrap();
        proxies::add(&conn, "card", &printing[1], 1, None, "en").unwrap();
        proxies::add(&conn, "token", &token, 1, None, "en").unwrap();
        proxies::add(&conn, "zombie_copy", &printing[2], 1, None, "en").unwrap();
    }
    let (bytes, sheet) = proxies::sheet(&state).await.unwrap();
    // 2 Sol Ring + 2 faces of Delver + 1 token + 1 copy.
    assert_eq!((sheet.cards, sheet.pages), (6, 1));
    assert!(bytes.len() > 100_000, "{} bytes", bytes.len());
    if let Ok(out) = std::env::var("PROXY_PDF_OUT") {
        std::fs::write(out, &bytes).unwrap();
    }
}
