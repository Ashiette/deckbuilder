//! Reading a deck from a link: Archidekt, Moxfield, or an EDHREC commander page (its average deck).
//! Each one becomes a decklist in MTG Arena format, so the rest of the import (matching, the
//! check, creating the deck) is the same as for a pasted list. The parsing is pure and tested;
//! only `read_link` uses the network. Sites that block apps (MTGGoldfish, TappedOut) are named in
//! the error, which tells to export the list as text instead.

use crate::error::{Error, Result};
use crate::i18n::tr;
use crate::AppState;
use serde::Serialize;
use serde_json::Value;

/// A deck read from a link.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct LinkedDeck {
    /// "Archidekt", "Moxfield", "EDHREC".
    pub source: String,
    pub name: String,
    /// The list in MTG Arena format (Commander / Deck / Maybeboard sections).
    pub text: String,
    /// Cards in the deck (commanders included), and in the maybeboard.
    pub cards: i64,
    pub maybe: i64,
}

/// Where a link points.
#[derive(Debug, Clone, PartialEq)]
pub enum Link {
    Archidekt(String),
    Moxfield(String),
    /// The part after /commanders/ or /average-decks/: "atraxa-praetors-voice/upgraded".
    Edhrec(String),
    /// A site known to block apps, by name.
    Blocked(&'static str),
}

/// What a pasted address is, if Khonsu knows it.
pub fn parse_link(url: &str) -> Option<Link> {
    let u = url.trim();
    let rest = u.strip_prefix("https://").or_else(|| u.strip_prefix("http://")).unwrap_or(u);
    let rest = rest.strip_prefix("www.").unwrap_or(rest);
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let path = path.split(['?', '#']).next().unwrap_or("");
    let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
    match host {
        "archidekt.com" => match parts.as_slice() {
            ["decks", id, ..] | ["api", "decks", id, ..] if id.chars().all(|c| c.is_ascii_digit()) => Some(Link::Archidekt(id.to_string())),
            _ => None,
        },
        "moxfield.com" => match parts.as_slice() {
            ["decks", id, ..] if id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') => Some(Link::Moxfield(id.to_string())),
            _ => None,
        },
        "edhrec.com" => match parts.as_slice() {
            ["commanders" | "average-decks", rest @ ..] if !rest.is_empty() => Some(Link::Edhrec(rest.join("/"))),
            _ => None,
        },
        "mtggoldfish.com" => Some(Link::Blocked("MTGGoldfish")),
        "tappedout.net" => Some(Link::Blocked("TappedOut")),
        "scryfall.com" => Some(Link::Blocked("Scryfall")),
        _ => None,
    }
}

/// One card for the text: board, quantity, name, set, number, finish.
struct Entry {
    board: Board,
    qty: i64,
    name: String,
    set: Option<String>,
    number: Option<String>,
    finish: &'static str,
}

#[derive(Clone, Copy, PartialEq)]
enum Board {
    Commander,
    Main,
    Maybe,
}

/// The list as MTG Arena text, commanders first.
fn to_text(name: &str, entries: &[Entry]) -> String {
    let mut out = format!("About\nName {name}\n");
    for (board, title) in [(Board::Commander, "Commander"), (Board::Main, "Deck"), (Board::Maybe, "Maybeboard")] {
        let lines: Vec<&Entry> = entries.iter().filter(|e| e.board == board).collect();
        if lines.is_empty() {
            continue;
        }
        out += &format!("\n{title}\n");
        for e in lines {
            out += &format!("{} {}", e.qty, e.name);
            if let (Some(s), Some(n)) = (&e.set, &e.number) {
                out += &format!(" ({}) {n}", s.to_uppercase());
            }
            match e.finish {
                "foil" => out += " *F*",
                "etched" => out += " *E*",
                _ => {}
            }
            out.push('\n');
        }
    }
    out
}

fn deck(source: &str, name: &str, entries: Vec<Entry>) -> Result<LinkedDeck> {
    if entries.is_empty() {
        return Err(Error::Other(tr("this deck has no cards", "ce deck n'a aucune carte").into()));
    }
    let count = |f: &dyn Fn(&Entry) -> bool| entries.iter().filter(|e| f(e)).map(|e| e.qty).sum();
    Ok(LinkedDeck {
        source: source.into(),
        name: name.trim().to_string(),
        text: to_text(name.trim(), &entries),
        cards: count(&|e| e.board != Board::Maybe),
        maybe: count(&|e| e.board == Board::Maybe),
    })
}

fn finish_of(s: &str) -> &'static str {
    match s.to_lowercase().as_str() {
        "foil" | "true" => "foil",
        "etched" => "etched",
        _ => "normal",
    }
}

/// Archidekt's deck JSON (`/api/decks/<id>/`). A card in a "premier" category is a commander;
/// a card whose categories are all left out of the deck (Maybeboard, Sideboard) is a maybe.
pub fn parse_archidekt(body: &str) -> Result<LinkedDeck> {
    let v: Value = serde_json::from_str(body).map_err(|e| Error::Other(format!("Archidekt: {e}")))?;
    let cats = v["categories"].as_array().cloned().unwrap_or_default();
    let cat = |name: &str, key: &str, default: bool| {
        cats.iter().find(|c| c["name"].as_str() == Some(name)).and_then(|c| c[key].as_bool()).unwrap_or(default)
    };
    let mut entries = Vec::new();
    for c in v["cards"].as_array().into_iter().flatten() {
        let names: Vec<&str> = c["categories"].as_array().into_iter().flatten().filter_map(|x| x.as_str()).collect();
        let board = if names.iter().any(|n| cat(n, "isPremier", false)) {
            Board::Commander
        } else if !names.is_empty() && names.iter().all(|n| !cat(n, "includedInDeck", !matches!(*n, "Maybeboard" | "Sideboard"))) {
            Board::Maybe
        } else {
            Board::Main
        };
        let card = &c["card"];
        let Some(name) = card["oracleCard"]["name"].as_str() else { continue };
        entries.push(Entry {
            board,
            qty: c["quantity"].as_i64().unwrap_or(1),
            name: name.to_string(),
            set: card["edition"]["editioncode"].as_str().map(String::from),
            number: card["collectorNumber"].as_str().map(String::from),
            finish: finish_of(c["modifier"].as_str().unwrap_or("")),
        });
    }
    deck("Archidekt", v["name"].as_str().unwrap_or("Archidekt deck"), entries)
}

/// Moxfield's deck JSON (`/v3/decks/all/<id>`): boards "commanders", "companions", "mainboard",
/// "sideboard", "maybeboard", each with cards keyed by an ID.
pub fn parse_moxfield(body: &str) -> Result<LinkedDeck> {
    let v: Value = serde_json::from_str(body).map_err(|e| Error::Other(format!("Moxfield: {e}")))?;
    let mut entries = Vec::new();
    for (key, board) in [("commanders", Board::Commander), ("companions", Board::Main), ("mainboard", Board::Main),
                         ("sideboard", Board::Maybe), ("maybeboard", Board::Maybe)] {
        let Some(cards) = v["boards"][key]["cards"].as_object() else { continue };
        for c in cards.values() {
            let card = &c["card"];
            let Some(name) = card["name"].as_str() else { continue };
            let finish = c["finish"].as_str().map(finish_of).unwrap_or(if c["isFoil"].as_bool() == Some(true) { "foil" } else { "normal" });
            entries.push(Entry {
                board,
                qty: c["quantity"].as_i64().unwrap_or(1),
                name: name.to_string(),
                set: card["set"].as_str().map(String::from),
                number: card["cn"].as_str().map(String::from),
                finish,
            });
        }
    }
    deck("Moxfield", v["name"].as_str().unwrap_or("Moxfield deck"), entries)
}

/// EDHREC's average deck JSON: `deck.commander` (names) and `deck.cards`, or its "deck" text lines
/// ("1 Sol Ring"); the commanders are taken out of the main list.
pub fn parse_edhrec_average(body: &str) -> Result<LinkedDeck> {
    let v: Value = serde_json::from_str(body).map_err(|e| Error::Other(format!("EDHREC: {e}")))?;
    let commanders: Vec<String> = v["deck"]["commander"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect();
    let mut entries: Vec<Entry> = commanders
        .iter()
        .map(|n| Entry { board: Board::Commander, qty: 1, name: n.clone(), set: None, number: None, finish: "normal" })
        .collect();
    for (name, qty) in crate::web::parse_average(body)? {
        entries.push(Entry { board: Board::Main, qty, name, set: None, number: None, finish: "normal" });
    }
    let title = if commanders.is_empty() { "EDHREC average deck".to_string() } else { format!("{} (EDHREC)", commanders.join(" + ")) };
    deck("EDHREC", &title, entries)
}

/// Reads the deck a link points to.
pub async fn read_link(state: &AppState, url: &str) -> Result<LinkedDeck> {
    let link = parse_link(url).ok_or_else(|| {
        Error::Other(tr(
            "Khonsu reads links from Archidekt, Moxfield and EDHREC. For another site, export the list as text and paste it.",
            "Khonsu lit les liens Archidekt, Moxfield et EDHREC. Pour un autre site, exporter la liste en texte et la coller.",
        ).into())
    })?;
    let http = state.scryfall.http();
    let get = |api: String| async move {
        let resp = http.get(&api).header("Accept", "application/json").send().await?;
        Ok::<_, Error>((resp.status(), resp.text().await?))
    };
    let refused = |site: &str| {
        Error::Other(format!(
            "{site} {}",
            tr(
                "did not let Khonsu read this deck (private, or the site refuses apps). Export it as text on the site, then paste it.",
                "n'a pas laissé Khonsu lire ce deck (privé, ou le site refuse les applications). L'exporter en texte sur le site, puis le coller.",
            )
        ))
    };
    match link {
        Link::Blocked(site) => Err(refused(site)),
        Link::Archidekt(id) => match get(format!("https://archidekt.com/api/decks/{id}/")).await? {
            (s, body) if s.is_success() => parse_archidekt(&body),
            _ => Err(refused("Archidekt")),
        },
        Link::Moxfield(id) => match get(format!("https://api2.moxfield.com/v3/decks/all/{id}")).await? {
            (s, body) if s.is_success() => parse_moxfield(&body),
            _ => Err(refused("Moxfield")),
        },
        Link::Edhrec(path) => match get(format!("https://json.edhrec.com/pages/average-decks/{path}.json")).await? {
            (s, body) if s.is_success() => parse_edhrec_average(&body),
            _ => Err(Error::Other(tr("EDHREC has no average deck at this address", "EDHREC n'a pas de deck moyen à cette adresse").into())),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_recognised() {
        assert_eq!(parse_link("https://archidekt.com/decks/8812345/atraxa_superfriends"), Some(Link::Archidekt("8812345".into())));
        assert_eq!(parse_link("archidekt.com/decks/12?foo=1"), Some(Link::Archidekt("12".into())));
        assert_eq!(parse_link("https://www.moxfield.com/decks/Y2FbzXlq-s0mv_aJzg"), Some(Link::Moxfield("Y2FbzXlq-s0mv_aJzg".into())));
        assert_eq!(parse_link("https://edhrec.com/commanders/atraxa-praetors-voice/upgraded"), Some(Link::Edhrec("atraxa-praetors-voice/upgraded".into())));
        assert_eq!(parse_link("https://edhrec.com/average-decks/atraxa-praetors-voice"), Some(Link::Edhrec("atraxa-praetors-voice".into())));
        assert_eq!(parse_link("https://www.mtggoldfish.com/deck/123"), Some(Link::Blocked("MTGGoldfish")));
        assert_eq!(parse_link("https://example.com/decks/1"), None);
        assert_eq!(parse_link("1 Sol Ring"), None);
    }

    #[test]
    fn archidekt_deck() {
        let body = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/archidekt-deck-1.json")).unwrap();
        let d = parse_archidekt(&body).unwrap();
        assert_eq!((d.source.as_str(), d.name.as_str(), d.cards, d.maybe), ("Archidekt", "Fun With Fungus", 17, 0));
        assert!(d.text.starts_with("About\nName Fun With Fungus\n\nCommander\n1 Thelon of Havenwood (TSP) 227\n\nDeck\n"), "{}", d.text);
        assert!(d.text.contains("1 Mana Crypt (MPS) 16 *F*\n"), "foil kept: {}", d.text);
        // The text reads back as the same deck.
        let back = crate::import::parse_deck(&d.text);
        assert!(back.errors.is_empty());
        assert_eq!(back.name.as_deref(), Some("Fun With Fungus"));
        assert_eq!(back.lines.iter().filter(|l| l.board == crate::import::Board::Commander).count(), 1);

        // A maybeboard category (left out of the deck) and a card without categories.
        let body = r#"{"name":"T","categories":[{"name":"Commander","isPremier":true,"includedInDeck":true},{"name":"Maybeboard","isPremier":false,"includedInDeck":false}],
          "cards":[{"quantity":1,"categories":["Maybeboard"],"modifier":"Normal","card":{"collectorNumber":"65","edition":{"editioncode":"xln"},"oracleCard":{"name":"Opt"}}},
                   {"quantity":2,"categories":null,"modifier":"Etched","card":{"collectorNumber":"1","edition":{"editioncode":"cmm"},"oracleCard":{"name":"Sol Ring"}}}]}"#;
        let d = parse_archidekt(body).unwrap();
        assert_eq!((d.cards, d.maybe), (2, 1));
        assert!(d.text.contains("Deck\n2 Sol Ring (CMM) 1 *E*\n\nMaybeboard\n1 Opt (XLN) 65\n"), "{}", d.text);
    }

    #[test]
    fn moxfield_deck() {
        let body = r#"{"name":"Mox","boards":{
          "commanders":{"count":1,"cards":{"a":{"quantity":1,"finish":"nonFoil","card":{"name":"Atraxa, Praetors' Voice","set":"2x2","cn":"190"}}}},
          "mainboard":{"count":2,"cards":{"b":{"quantity":1,"finish":"foil","card":{"name":"Sol Ring","set":"cmm","cn":"400"}},"c":{"quantity":1,"card":{"name":"Island"}}}},
          "maybeboard":{"count":1,"cards":{"d":{"quantity":1,"card":{"name":"Opt","set":"xln","cn":"65"}}}}}}"#;
        let d = parse_moxfield(body).unwrap();
        assert_eq!((d.name.as_str(), d.cards, d.maybe), ("Mox", 3, 1));
        assert!(d.text.contains("Commander\n1 Atraxa, Praetors' Voice (2X2) 190\n"), "{}", d.text);
        assert!(d.text.contains("1 Sol Ring (CMM) 400 *F*\n") && d.text.contains("1 Island\n"), "{}", d.text);
    }

    #[test]
    fn edhrec_average() {
        let body = r#"{"deck":{"commander":["Atraxa, Praetors' Voice"],"cards":{"a":[["Sol Ring",1],["Atraxa, Praetors' Voice",1],["Forest",8]]}}}"#;
        let d = parse_edhrec_average(body).unwrap();
        assert_eq!((d.name.as_str(), d.cards), ("Atraxa, Praetors' Voice (EDHREC)", 10));
        assert!(d.text.contains("Commander\n1 Atraxa, Praetors' Voice\n\nDeck\n") && d.text.contains("8 Forest\n"), "{}", d.text);
    }
}
