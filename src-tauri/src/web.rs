//! EDHREC and Commander Spellbook: read-only requests, answers kept in `web_cache`.
//!
//! EDHREC: the unofficial JSON behind its pages (json.edhrec.com), one request per commander,
//! kept 7 days. Commander Spellbook: its public "find my combos" API, one request per deck
//! list, kept 1 day. Neither needs an account.

use crate::i18n::{tr};
use crate::db::now;
use crate::error::{Error, Result};
use crate::AppState;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

const DAY: i64 = 86_400;

fn lock(state: &AppState) -> Result<std::sync::MutexGuard<'_, Connection>> {
    state.db.lock().map_err(|_| Error::Other("database lock poisoned".into()))
}

pub fn cached(conn: &Connection, key: &str, max_age: i64) -> Result<Option<String>> {
    Ok(conn
        .query_row("SELECT body, fetched_at FROM web_cache WHERE key = ?1", [key], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
        })
        .optional()?
        .filter(|(_, at)| now() - at <= max_age)
        .map(|(b, _)| b))
}

pub fn keep(conn: &Connection, key: &str, body: &str) -> Result<()> {
    conn.execute(
        "INSERT INTO web_cache (key, fetched_at, body) VALUES (?1, ?2, ?3)
         ON CONFLICT(key) DO UPDATE SET fetched_at = excluded.fetched_at, body = excluded.body",
        params![key, now(), body],
    )?;
    Ok(())
}

// ---------- EDHREC ----------

/// EDHREC's address for a card: "Ratadrabik of Urborg" → "ratadrabik-of-urborg".
/// Two commanders (partners, background) → both, in alphabetical order, joined by "-".
pub fn edhrec_slug(names: &[String]) -> String {
    let one = |n: &str| {
        let front = n.split(" // ").next().unwrap_or(n);
        // Lower case first (all of Unicode), so capitals with accents (Éomer) fold too.
        let folded: String = front
            .chars()
            .flat_map(char::to_lowercase)
            .flat_map(|c| -> Vec<char> {
                match c {
                    'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' => vec!['a'],
                    'é' | 'è' | 'ê' | 'ë' => vec!['e'],
                    'í' | 'ì' | 'î' | 'ï' => vec!['i'],
                    'ó' | 'ò' | 'ô' | 'ö' | 'õ' | 'ø' => vec!['o'],
                    'ú' | 'ù' | 'û' | 'ü' => vec!['u'],
                    'ñ' => vec!['n'],
                    'ç' => vec!['c'],
                    'æ' => vec!['a', 'e'],
                    c => vec![c],
                }
            })
            .filter(|c| *c != '\'' && *c != ',' && *c != '.')
            .collect();
        folded
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|w| !w.is_empty())
            .collect::<Vec<_>>()
            .join("-")
    };
    let mut slugs: Vec<String> = names.iter().map(|n| one(n)).collect();
    slugs.sort();
    slugs.join("-")
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EdhrecCard {
    pub name: String,
    /// Scryfall ID of a printing (EDHREC's own).
    pub id: Option<String>,
    /// Decks with this commander that run the card, and decks that could (colour identity).
    pub num_decks: i64,
    pub potential_decks: i64,
    /// How much more this commander's decks run it than other decks of its colours (−1 to 1).
    pub synergy: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EdhrecSection {
    pub header: String,
    pub cards: Vec<EdhrecCard>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EdhrecPage {
    pub slug: String,
    /// Decks EDHREC knows with this commander (and the theme, bracket and budget chosen).
    pub num_decks: i64,
    pub sections: Vec<EdhrecSection>,
    pub url: String,
    /// The commander's themes with their deck counts, most played first.
    pub themes: Vec<Theme>,
    /// Decks per bracket ("1"…"5") and per budget ("budget", "expensive"), for the choices shown.
    pub brackets: std::collections::BTreeMap<String, i64>,
    pub budgets: std::collections::BTreeMap<String, i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Theme {
    pub slug: String,
    pub name: String,
    pub count: i64,
}

/// Which of a commander's EDHREC pages: a theme (its slug), a bracket (1–5) and a budget
/// ("budget" or "expensive"); all optional and combinable.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct EdhrecFilter {
    #[serde(default)]
    pub theme: Option<String>,
    #[serde(default)]
    pub bracket: Option<u8>,
    #[serde(default)]
    pub budget: Option<String>,
}

const BRACKETS: [&str; 5] = ["exhibition", "core", "upgraded", "optimized", "cedh"];

impl EdhrecFilter {
    /// The part of the address after the commander: "/upgraded/aristocrats/budget".
    pub fn path(&self) -> String {
        let mut p = String::new();
        if let Some(b) = self.bracket.filter(|b| (1..=5).contains(b)) {
            p += "/";
            p += BRACKETS[b as usize - 1];
        }
        if let Some(t) = self.theme.as_deref().filter(|t| !t.is_empty() && t.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')) {
            p += "/";
            p += t;
        }
        if let Some(b) = self.budget.as_deref().filter(|b| *b == "budget" || *b == "expensive") {
            p += "/";
            p += b;
        }
        p
    }
}

#[derive(Deserialize)]
struct RawPage {
    container: RawContainer,
    #[serde(default)]
    tag_counts: Vec<RawTag>,
    #[serde(default)]
    bracket_counts: std::collections::BTreeMap<String, i64>,
    #[serde(default)]
    budget_counts: std::collections::BTreeMap<String, i64>,
}
#[derive(Deserialize)]
struct RawTag {
    #[serde(default)]
    count: i64,
    slug: String,
    value: String,
}
#[derive(Deserialize)]
struct RawContainer {
    json_dict: RawDict,
}
#[derive(Deserialize)]
struct RawDict {
    #[serde(default)]
    cardlists: Vec<RawList>,
    card: Option<RawCommander>,
}
#[derive(Deserialize)]
struct RawCommander {
    #[serde(default)]
    num_decks: i64,
}
#[derive(Deserialize)]
struct RawList {
    #[serde(default)]
    header: String,
    #[serde(default)]
    cardviews: Vec<RawCard>,
}
#[derive(Deserialize)]
struct RawCard {
    name: String,
    id: Option<String>,
    #[serde(default)]
    num_decks: i64,
    #[serde(default)]
    potential_decks: i64,
    #[serde(default)]
    synergy: f64,
}

pub fn parse_edhrec(slug: &str, body: &str) -> Result<EdhrecPage> {
    let raw: RawPage = serde_json::from_str(body).map_err(|e| Error::Other(format!("EDHREC page not understood: {e}")))?;
    let d = raw.container.json_dict;
    let mut themes: Vec<Theme> = raw.tag_counts.into_iter().map(|t| Theme { slug: t.slug, name: t.value, count: t.count }).collect();
    themes.sort_by(|a, b| b.count.cmp(&a.count));
    let mut budgets = raw.budget_counts;
    budgets.remove("middle");
    Ok(EdhrecPage {
        themes,
        brackets: raw.bracket_counts,
        budgets,
        slug: slug.to_string(),
        num_decks: d.card.map(|c| c.num_decks).unwrap_or(0),
        sections: d
            .cardlists
            .into_iter()
            .map(|l| EdhrecSection {
                header: l.header,
                cards: l
                    .cardviews
                    .into_iter()
                    .map(|c| EdhrecCard {
                        name: c.name,
                        id: c.id,
                        num_decks: c.num_decks,
                        potential_decks: c.potential_decks,
                        synergy: c.synergy,
                    })
                    .collect(),
            })
            .collect(),
        url: format!("https://edhrec.com/commanders/{slug}"),
    })
}

/// The EDHREC page of a commander (or pair), from the cache when less than 7 days old.
pub async fn edhrec_page(state: &AppState, commanders: &[String], filter: &EdhrecFilter) -> Result<EdhrecPage> {
    let slug = edhrec_slug(commanders);
    let path = filter.path();
    let key = format!("edhrec:{slug}{path}");
    if let Some(body) = cached(&*lock(state)?, &key, 7 * DAY)? {
        return parse_edhrec(&slug, &body);
    }
    let url = format!("https://json.edhrec.com/pages/commanders/{slug}{path}.json");
    let resp = state.scryfall.http().get(&url).send().await?;
    if resp.status() == reqwest::StatusCode::NOT_FOUND {
        return Err(Error::Other(format!("{} {}", tr("EDHREC has no page for", "EDHREC n'a pas de page pour"), commanders.join(" + "))));
    }
    let body = resp.error_for_status()?.text().await?;
    let page = parse_edhrec(&slug, &body)?;
    keep(&*lock(state)?, &key, &body)?;
    Ok(page)
}

/// EDHREC's average deck for a commander (or pair) and a theme / bracket / budget: card names and
/// how many of each (basic lands more than one), commanders left out. Cached 7 days.
pub async fn average_deck(state: &AppState, commanders: &[String], filter: &EdhrecFilter) -> Result<Vec<(String, i64)>> {
    let slug = edhrec_slug(commanders);
    let path = filter.path();
    let key = format!("edhrec-avg:{slug}{path}");
    let hit = cached(&*lock(state)?, &key, 7 * DAY)?;
    let body = match hit {
        Some(b) => b,
        None => {
            let url = format!("https://json.edhrec.com/pages/average-decks/{slug}{path}.json");
            let resp = state.scryfall.http().get(&url).send().await?;
            if resp.status() == reqwest::StatusCode::NOT_FOUND {
                return Err(Error::Other(tr("EDHREC has no average deck for these choices", "EDHREC n'a pas de deck moyen pour ces choix").into()));
            }
            let body = resp.error_for_status()?.text().await?;
            keep(&*lock(state)?, &key, &body)?;
            body
        }
    };
    parse_average(&body)
}

pub fn parse_average(body: &str) -> Result<Vec<(String, i64)>> {
    #[derive(Deserialize)]
    struct Avg {
        deck: AvgDeck,
    }
    #[derive(Deserialize)]
    struct AvgDeck {
        #[serde(default)]
        commander: Vec<String>,
        #[serde(default)]
        cards: std::collections::BTreeMap<String, Vec<(String, i64)>>,
    }
    let a: Avg = serde_json::from_str(body).map_err(|e| Error::Other(format!("EDHREC average deck not understood: {e}")))?;
    Ok(a.deck.cards.into_values().flatten().filter(|(n, _)| !a.deck.commander.contains(n)).collect())
}

// ---------- Commander Spellbook ----------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Combo {
    pub id: String,
    pub cards: Vec<String>,
    /// Cards of the combo the deck does not have (empty for a combo the deck holds).
    pub missing: Vec<String>,
    pub produces: Vec<String>,
    pub prerequisites: String,
    pub steps: String,
    pub popularity: i64,
    /// Commander Spellbook's bracket tag (E exhibition, C core, O oddball, P precon-ish, S spicy, R ruthless...).
    pub bracket_tag: Option<String>,
    pub url: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Combos {
    /// Combos the deck holds.
    pub included: Vec<Combo>,
    /// Combos one card away, within the deck's colours.
    pub almost: Vec<Combo>,
}

#[derive(Deserialize)]
struct CsbAnswer {
    results: CsbResults,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CsbResults {
    #[serde(default)]
    included: Vec<CsbCombo>,
    #[serde(default)]
    almost_included: Vec<CsbCombo>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CsbCombo {
    id: String,
    #[serde(default)]
    uses: Vec<CsbUse>,
    #[serde(default)]
    produces: Vec<CsbProduce>,
    #[serde(default)]
    easy_prerequisites: String,
    #[serde(default)]
    notable_prerequisites: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    popularity: Option<i64>,
    bracket_tag: Option<String>,
}
#[derive(Deserialize)]
struct CsbUse {
    card: CsbCard,
}
#[derive(Deserialize)]
struct CsbCard {
    name: String,
}
#[derive(Deserialize)]
struct CsbProduce {
    feature: CsbFeature,
}
#[derive(Deserialize)]
struct CsbFeature {
    name: String,
}

pub fn parse_combos(body: &str, deck: &[String]) -> Result<Combos> {
    let a: CsbAnswer =
        serde_json::from_str(body).map_err(|e| Error::Other(format!("Commander Spellbook answer not understood: {e}")))?;
    let has = |n: &str| deck.iter().any(|d| d == n || d.split(" // ").next() == Some(n));
    let conv = |c: CsbCombo| {
        let cards: Vec<String> = c.uses.into_iter().map(|u| u.card.name).collect();
        let prereq = [c.easy_prerequisites, c.notable_prerequisites]
            .into_iter()
            .filter(|s| !s.trim().is_empty())
            .collect::<Vec<_>>()
            .join("\n");
        Combo {
            url: format!("https://commanderspellbook.com/combo/{}/", c.id),
            id: c.id,
            missing: cards.iter().filter(|n| !has(n)).cloned().collect(),
            cards,
            produces: c.produces.into_iter().map(|p| p.feature.name).collect(),
            prerequisites: prereq,
            steps: c.description,
            popularity: c.popularity.unwrap_or(0),
            bracket_tag: c.bracket_tag,
        }
    };
    let mut almost: Vec<Combo> = a.results.almost_included.into_iter().map(conv).filter(|c| c.missing.len() == 1).collect();
    almost.sort_by_key(|c| std::cmp::Reverse(c.popularity));
    Ok(Combos { included: a.results.included.into_iter().map(conv).collect(), almost })
}

/// A short fingerprint of a deck list, to know whether a cached answer still matches.
pub fn fingerprint(commanders: &[String], main: &[String]) -> String {
    use std::hash::{Hash, Hasher};
    let mut c = commanders.to_vec();
    c.sort();
    let mut m = main.to_vec();
    m.sort();
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (c, m).hash(&mut h);
    format!("{:016x}", h.finish())
}

pub fn combos_key(deck: i64) -> String {
    format!("spellbook:deck:{deck}")
}

/// The deck's combos from the cache, if they were found for this exact list.
pub fn cached_combos(conn: &Connection, deck: i64, print: &str, max_age: i64) -> Result<Option<Combos>> {
    let Some(body) = cached(conn, &combos_key(deck), max_age)? else { return Ok(None) };
    #[derive(Deserialize)]
    struct Stored {
        fingerprint: String,
        combos: Combos,
    }
    Ok(serde_json::from_str::<Stored>(&body).ok().filter(|s| s.fingerprint == print).map(|s| s.combos))
}

pub async fn find_combos(state: &AppState, deck: i64, commanders: &[String], main: &[String]) -> Result<Combos> {
    let print = fingerprint(commanders, main);
    if let Some(c) = cached_combos(&*lock(state)?, deck, &print, DAY)? {
        return Ok(c);
    }
    let body = serde_json::json!({
        "commanders": commanders.iter().map(|n| serde_json::json!({ "card": n })).collect::<Vec<_>>(),
        "main": main.iter().map(|n| serde_json::json!({ "card": n })).collect::<Vec<_>>(),
    });
    let text = state
        .scryfall
        .http()
        .post("https://backend.commanderspellbook.com/find-my-combos")
        .json(&body)
        .send()
        .await?
        .error_for_status()?
        .text()
        .await?;
    let all: Vec<String> = commanders.iter().chain(main).cloned().collect();
    let combos = parse_combos(&text, &all)?;
    keep(
        &*lock(state)?,
        &combos_key(deck),
        &serde_json::json!({ "fingerprint": print, "combos": combos }).to_string(),
    )?;
    Ok(combos)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugs() {
        assert_eq!(edhrec_slug(&["Ratadrabik of Urborg".into()]), "ratadrabik-of-urborg");
        assert_eq!(edhrec_slug(&["Atraxa, Praetors' Voice".into()]), "atraxa-praetors-voice");
        assert_eq!(edhrec_slug(&["Tymna the Weaver".into(), "Kraum, Ludevic's Opus".into()]), "kraum-ludevics-opus-tymna-the-weaver");
        assert_eq!(edhrec_slug(&["Séance Board".into()]), "seance-board");
        assert_eq!(edhrec_slug(&["Éomer of the Riddermark".into()]), "eomer-of-the-riddermark");
        assert_eq!(edhrec_slug(&["Æther Vial".into()]), "aether-vial");
        assert_eq!(edhrec_slug(&["Lim-Dûl the Necromancer".into()]), "lim-dul-the-necromancer");
        assert_eq!(edhrec_slug(&["Esika, God of the Tree // The Prismatic Bridge".into()]), "esika-god-of-the-tree");
    }

    #[test]
    fn edhrec_choices_and_average_deck() {
        let f = |theme: Option<&str>, bracket, budget: Option<&str>| EdhrecFilter { theme: theme.map(Into::into), bracket, budget: budget.map(Into::into) }.path();
        assert_eq!(f(None, None, None), "");
        assert_eq!(f(Some("aristocrats"), Some(3), Some("budget")), "/upgraded/aristocrats/budget");
        assert_eq!(f(None, Some(5), Some("expensive")), "/cedh/expensive");
        // Nothing odd reaches the address.
        assert_eq!(f(Some("../x"), Some(9), Some("cheap")), "");
        let page = r#"{"tag_counts":[{"count":5,"slug":"tokens","value":"Tokens"},{"count":9,"slug":"aristocrats","value":"Aristocrats"}],
            "bracket_counts":{"3":7},"budget_counts":{"budget":2,"middle":40,"expensive":3},
            "container":{"json_dict":{"card":{"num_decks":12},"cardlists":[]}}}"#;
        let p = parse_edhrec("teysa-karlov", page).unwrap();
        assert_eq!(p.themes[0].name, "Aristocrats");
        assert_eq!(p.brackets["3"], 7);
        assert_eq!(p.budgets.keys().collect::<Vec<_>>(), ["budget", "expensive"]);
        let avg = r#"{"deck":{"commander":["Teysa Karlov"],"cards":{"Land":[["Plains",8],["Command Tower",1]],"Creature":[["Teysa Karlov",1],["Liesa, Shroud of Dusk",1]]}}}"#;
        let mut a = parse_average(avg).unwrap();
        a.sort();
        assert_eq!(a, vec![("Command Tower".to_string(), 1), ("Liesa, Shroud of Dusk".to_string(), 1), ("Plains".to_string(), 8)]);
    }

    #[test]
    fn edhrec_and_spellbook_answers() {
        let page = r#"{"container":{"json_dict":{"card":{"num_decks":1234},"cardlists":[{"header":"Top Cards","cardviews":[
            {"name":"Sol Ring","id":"abc","num_decks":1200,"potential_decks":1234,"synergy":0.01}]}]}}}"#;
        let p = parse_edhrec("x", page).unwrap();
        assert_eq!((p.num_decks, p.sections[0].cards[0].name.as_str()), (1234, "Sol Ring"));

        let csb = r#"{"results":{"included":[{"id":"1-2","uses":[{"card":{"name":"Gravecrawler"}},{"card":{"name":"Phyrexian Altar"}}],
            "produces":[{"feature":{"name":"Infinite death triggers"}}],"description":"Repeat.","popularity":5,"bracketTag":"E"}],
            "almostIncluded":[{"id":"3-4","uses":[{"card":{"name":"Heliod, Sun-Crowned"}},{"card":{"name":"Walking Ballista"}}],"popularity":9},
                              {"id":"5-6-7","uses":[{"card":{"name":"A"}},{"card":{"name":"B"}},{"card":{"name":"Walking Ballista"}}],"popularity":99}]}}"#;
        let deck: Vec<String> = ["Gravecrawler", "Phyrexian Altar", "Walking Ballista"].map(String::from).to_vec();
        let c = parse_combos(csb, &deck).unwrap();
        assert_eq!(c.included.len(), 1);
        assert!(c.included[0].missing.is_empty());
        assert_eq!(c.almost.len(), 1, "two cards missing is not 'one card away'");
        assert_eq!(c.almost[0].missing, ["Heliod, Sun-Crowned"]);
    }
}

// ---------- Rulings (Scryfall) ----------

#[derive(Debug, Clone, Serialize, serde::Deserialize)]
pub struct Ruling {
    pub source: String,
    pub published_at: String,
    pub comment: String,
}

/// A card's rulings, newest last; kept 30 days.
pub async fn rulings(state: &AppState, oracle_id: &str) -> Result<Vec<Ruling>> {
    #[derive(serde::Deserialize)]
    struct Page {
        data: Vec<Ruling>,
    }
    let key = format!("rulings:{oracle_id}");
    let (body, id) = {
        let conn = lock(state)?;
        let id: Option<String> = conn
            .query_row("SELECT scryfall_id FROM printing WHERE oracle_id = ?1 LIMIT 1", [oracle_id], |r| r.get(0))
            .optional()?;
        (cached(&conn, &key, 30 * 86_400)?, id)
    };
    let body = match body {
        Some(b) => b,
        None => {
            let id = id.ok_or_else(|| Error::Other(tr("no printing of this card is known", "aucune impression connue de cette carte").into()))?;
            let b = state.scryfall.rulings(&id).await?;
            keep(&*lock(state)?, &key, &b)?;
            b
        }
    };
    Ok(serde_json::from_str::<Page>(&body)?.data)
}
