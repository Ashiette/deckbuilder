//! Deck links read from the real sites. They need the network, so they only run when asked:
//!     cargo test --test links_live -- --ignored

use deckbuilder_lib::links::{parse_archidekt, parse_edhrec_average, parse_moxfield};

async fn get(url: &str) -> String {
    reqwest::Client::builder().user_agent("Khonsu tests").build().unwrap().get(url).send().await.unwrap().error_for_status().unwrap().text().await.unwrap()
}

#[tokio::test]
#[ignore]
async fn archidekt_and_edhrec() {
    let d = parse_archidekt(&get("https://archidekt.com/api/decks/1/").await).unwrap();
    assert_eq!(d.name, "Fun With Fungus");
    assert!(d.text.contains("Commander\n1 Thelon of Havenwood"), "{}", d.text);

    let d = parse_edhrec_average(&get("https://json.edhrec.com/pages/average-decks/atraxa-praetors-voice.json").await).unwrap();
    assert!(d.text.contains("Commander\n1 Atraxa, Praetors' Voice\n"), "{}", d.text);
    assert!((95..=101).contains(&d.cards), "about 100 cards: {}", d.cards);

    // One of Moxfield's most viewed public decks.
    let d = parse_moxfield(&get("https://api2.moxfield.com/v3/decks/all/j-0aJlxuOUm9FnKRvJcfZw").await).unwrap();
    assert!(d.text.contains("Commander\n1 Winota, Joiner of Forces ("), "{}", d.text);
    assert_eq!(d.cards, 100);
}
