//! Imports Warren's real files against the real Scryfall API.
//! Network needed: run with `cargo test -- --ignored` (the "Checks" workflow does).

use deckbuilder_lib::resolve::{resolve, Want};
use deckbuilder_lib::{db, images::ImageCache, import, library, scryfall::Scryfall, AppState};
use std::sync::Mutex;

fn state() -> AppState {
    AppState {
        db: Mutex::new(db::open_in_memory().unwrap()),
        scryfall: Scryfall::new().unwrap(),
        images: ImageCache::new(std::env::temp_dir().join("deckbuilder-test-images")), scan: deckbuilder_lib::scan::Scan::new(std::env::temp_dir().join("deckbuilder-test-cards.scan")),
    }
}

fn deck_wants(text: &str) -> (Vec<import::DeckLine>, Vec<Want>) {
    let d = import::parse_deck(text);
    let wants = d
        .lines
        .iter()
        .map(|l| match (&l.set, &l.collector_number) {
            (Some(s), Some(n)) => Want::SetNumber { set: s.clone(), number: n.clone(), name: l.name.clone() },
            _ => Want::Name(l.name.clone()),
        })
        .collect();
    (d.lines, wants)
}

#[tokio::test]
#[ignore]
async fn warren_files_resolve_completely() {
    let st = state();

    // Binder CSV: every Scryfall ID is known.
    let csv = import::parse_csv(include_str!("fixtures/warren/Red.csv")).unwrap();
    let wants: Vec<Want> = csv.rows.iter().map(|r| Want::Id(r.scryfall_id.clone())).collect();
    let found = resolve(&st, &wants).await.unwrap();
    let missing: Vec<_> = csv.rows.iter().zip(&found).filter(|(_, f)| f.is_none()).map(|(r, _)| &r.name).collect();
    assert!(missing.is_empty(), "CSV rows not found: {missing:?}");
    {
        let mut conn = st.db.lock().unwrap();
        let (_, skipped) = library::replace_box(&mut conn, "Red", &csv.rows).unwrap();
        assert_eq!(skipped, 0);
    }

    // The same binder as a TXT with set codes: same printings.
    let (lines, wants) = deck_wants(include_str!("fixtures/warren/Red.txt"));
    let found = resolve(&st, &wants).await.unwrap();
    let missing: Vec<_> = lines.iter().zip(&found).filter(|(_, f)| f.is_none()).map(|(l, _)| &l.name).collect();
    assert!(missing.is_empty(), "TXT lines not found: {missing:?}");
    for (row, id) in csv.rows.iter().zip(&found) {
        assert_eq!(id.as_deref(), Some(row.scryfall_id.as_str()), "{} matched the same printing", row.name);
    }

    // Ratadrabik decklist, names only.
    let (lines, wants) = deck_wants(include_str!("fixtures/warren/Ratadrabik.txt"));
    let found = resolve(&st, &wants).await.unwrap();
    let missing: Vec<_> = lines.iter().zip(&found).filter(|(_, f)| f.is_none()).map(|(l, _)| &l.name).collect();
    assert!(missing.is_empty(), "deck lines not found: {missing:?}");
    let matched: Vec<_> = lines.into_iter().zip(found.into_iter().map(Option::unwrap)).collect();
    let mut conn = st.db.lock().unwrap();
    library::replace_deck(&mut conn, "Ratadrabik", &matched).unwrap();
    let locs = library::list_locations(&conn).unwrap();
    let deck = locs.iter().find(|l| l.kind == "deck").unwrap();
    assert_eq!(deck.cards, 100);
    assert_eq!(deck.commanders, vec!["Ratadrabik of Urborg".to_string()]);
    println!("{locs:#?}");
}
