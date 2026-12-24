//! EDHREC suggestions and Commander Spellbook combos against the real services.
//! Network needed: `cargo test -- --ignored`.

use deckbuilder_lib::import::{Board, DeckLine};
use deckbuilder_lib::scryfall::Identifier;
use deckbuilder_lib::{advice, db, images::ImageCache, library, scryfall::Scryfall, stats, AppState};
use std::sync::Mutex;

#[tokio::test]
#[ignore = "network"]
async fn suggestions_and_combos() {
    let state = AppState {
        db: Mutex::new(db::open_in_memory().unwrap()),
        scryfall: Scryfall::new().unwrap(),
        images: ImageCache::new(std::env::temp_dir().join("deckbuilder-test-images")), scan: deckbuilder_lib::scan::Scan::new(std::env::temp_dir().join("deckbuilder-test-cards.scan")),
    };
    let names = ["Ratadrabik of Urborg", "Gravecrawler", "Phyrexian Altar", "Sol Ring", "Grave Pact"];
    let ids: Vec<Identifier> = names.iter().map(|n| Identifier::Name { name: n.to_string() }).collect();
    let lookup = state.scryfall.collection(&ids).await.unwrap();
    db::store_cards(&mut state.db.lock().unwrap(), &lookup.cards).unwrap();
    let lines: Vec<(DeckLine, String)> = lookup
        .cards
        .iter()
        .enumerate()
        .map(|(i, (c, _))| {
            let board = if i == 0 { Board::Commander } else { Board::Main };
            (DeckLine { line: i + 1, qty: 1, name: c.name.clone(), set: None, collector_number: None, finish: "normal".into(), board }, c.id.clone())
        })
        .collect();
    let deck = library::replace_deck(&mut state.db.lock().unwrap(), "Rata", &lines).unwrap();

    let s = advice::suggestions(&state, &["Ratadrabik of Urborg".into()], Some(deck), &Default::default()).await.unwrap();
    assert!(s.num_decks > 100, "{}", s.num_decks);
    assert!(s.cards.len() > 150, "{}", s.cards.len());
    let known = s.cards.iter().filter(|c| c.oracle_id.is_some()).count();
    assert!(known * 100 / s.cards.len() > 95, "only {known} of {} matched", s.cards.len());
    let in_deck: Vec<&str> = s.cards.iter().filter(|c| c.in_deck).map(|c| c.name.as_str()).collect();
    eprintln!("{} suggestions, in the deck: {in_deck:?}", s.cards.len());
    assert!(s.cards.iter().any(|c| c.in_deck && c.owned == 1), "a card of the deck is marked");

    let c = advice::deck_combos(&state, deck).await.unwrap();
    eprintln!("included: {:?}", c.included.iter().map(|c| c.cards.join(" + ")).collect::<Vec<_>>());
    eprintln!("almost: {} (first: {:?})", c.almost.len(), c.almost.first().map(|c| &c.cards));
    assert!(c.included.iter().any(|c| c.cards.len() == 2 && c.cards.contains(&"Gravecrawler".to_string())));
    let b = stats::deck_stats(&state.db.lock().unwrap(), deck, 0.0).unwrap().bracket;
    assert!(b.combos_known && !b.two_card_combos.is_empty() && b.minimum >= 3, "{:?}", b.reasons);
}
