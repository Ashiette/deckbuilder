//! Tests against the real Scryfall API, with cards from Warren's collection.
//! They need the network, so they only run when asked:
//!     cargo test -- --ignored
//! (The "Checks" GitHub workflow runs them.)

use deckbuilder_lib::db;
use deckbuilder_lib::scryfall::{Identifier, Scryfall};

fn id(s: &str) -> Identifier {
    Identifier::Id { id: s.into() }
}
fn name(s: &str) -> Identifier {
    Identifier::Name { name: s.into() }
}

#[tokio::test]
#[ignore]
async fn real_cards_parse_and_store() {
    let sf = Scryfall::new().unwrap();
    let asked = vec![
        id("1a9945ec-0996-434e-b177-97203eabaf24"), // Rekindling Phoenix (NCC), mythic
        id("a8b85386-462b-46f8-9412-fd47ed1dc1da"), // Voltaic Visionary // Volt-Charged Berserker, double-faced
        id("86f7e3b4-959c-4820-9a7b-e5d178d42931"), // Gilgamesh, Master-at-Arms (PFIN 139s), promo
        id("c2faf4cf-c4b6-4721-ac06-0e045dd9704a"), // Pigment Wrangler // Striking Palette
        name("Sheoldred, Whispering One"),
        name("Ratadrabik of Urborg"),
        name("Not A Real Card Name At All"),
    ];
    let lookup = sf.collection(&asked).await.unwrap();
    assert_eq!(lookup.cards.len(), 6, "six real cards");
    assert_eq!(lookup.not_found.len(), 1, "one made-up name");

    for (card, _) in &lookup.cards {
        let (c, p) = card.to_rows().unwrap_or_else(|| panic!("{} converts", card.name));
        assert!(!c.type_line.is_empty(), "{} has a type line", c.name);
        assert!(p.front.small.is_some(), "{} has a thumbnail", c.name);
    }

    let dfc = lookup
        .cards
        .iter()
        .find(|(c, _)| c.id == "a8b85386-462b-46f8-9412-fd47ed1dc1da")
        .unwrap();
    let (c, p) = dfc.0.to_rows().unwrap();
    assert_eq!(c.colors, "R");
    assert!(p.back.is_some(), "double-faced card has a back image");

    let rata = lookup.cards.iter().find(|(c, _)| c.name == "Ratadrabik of Urborg").unwrap();
    let (c, _) = rata.0.to_rows().unwrap();
    assert_eq!(c.color_identity, "WB");
    // Shown in the test log: what Scryfall lists as Ratadrabik's tokens (useful for the token maker).
    println!("Ratadrabik tokens: {:?}", c.tokens);

    let mut conn = db::open_in_memory().unwrap();
    assert_eq!(db::store_cards(&mut conn, &lookup.cards).unwrap(), 6);

    // A thumbnail downloads from Scryfall's image servers.
    let url = db::image_url(&conn, "1a9945ec-0996-434e-b177-97203eabaf24", db::ImageSize::Small, false)
        .unwrap()
        .unwrap();
    let bytes = sf.http().get(url).send().await.unwrap().bytes().await.unwrap();
    assert!(bytes.len() > 5_000 && bytes[0] == 0xFF && bytes[1] == 0xD8, "a JPEG image");
}

/// The three card lists the rule checks and bracket estimate download (tags.rs).
#[tokio::test]
#[ignore]
async fn card_lists_download() {
    let sf = Scryfall::new().unwrap();
    let rata = sf.collection(&[name("Ratadrabik of Urborg")]).await.unwrap().cards[0].0.oracle_id.clone().unwrap();
    let sol = sf.collection(&[name("Sol Ring")]).await.unwrap().cards[0].0.oracle_id.clone().unwrap();
    let geddon = sf.collection(&[name("Armageddon")]).await.unwrap().cards[0].0.oracle_id.clone().unwrap();

    let commanders = sf.search_oracle_ids("is:commander").await.unwrap();
    assert!(commanders.len() > 3000, "several pages followed: {}", commanders.len());
    assert!(commanders.contains(&rata));
    assert!(!commanders.contains(&sol));

    let mld = sf.search_oracle_ids("otag:mass-land-denial").await.unwrap();
    assert!(mld.contains(&geddon));
    assert!(sf.search_oracle_ids("otag:extra-turn").await.unwrap().len() > 30);
    assert!(sf.search_oracle_ids("otag:no-such-tag-at-all").await.unwrap().is_empty());
}

#[tokio::test]
#[ignore = "live Scryfall"]
async fn commander_list_has_names_colours_and_art() {
    let sf = Scryfall::new().unwrap();
    // A small search with a reversible-style card and partners, rather than all 3000+.
    let list = sf.search_commanders("is:commander (\"Ratadrabik\" or \"Thrasios\" or \"Tymna\")").await.unwrap();
    let rata = list.iter().find(|c| c.name == "Ratadrabik of Urborg").expect("Ratadrabik");
    assert_eq!(rata.color_identity, "WB");
    assert!(rata.art_url.as_deref().is_some_and(|u| u.contains("art_crop")), "{:?}", rata.art_url);
    assert!(list.iter().any(|c| c.name.starts_with("Thrasios")));
    assert!(list.iter().any(|c| c.name.starts_with("Tymna")));
}

#[tokio::test]
#[ignore]
async fn misspelled_names_found() {
    let sf = Scryfall::new().unwrap();
    let found = sf.named_fuzzy("Sakura Tribe Elder").await.unwrap().unwrap();
    assert_eq!(found.0.name, "Sakura-Tribe Elder");
    let found = sf.named_fuzzy("atraxa praetors voice").await.unwrap().unwrap();
    assert_eq!(found.0.name, "Atraxa, Praetors' Voice");
    assert!(sf.named_fuzzy("qqzzxx not a card").await.unwrap().is_none());
}
