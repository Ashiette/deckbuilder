//! A deck's Stats and Info: mana curve, pips against mana sources (with a basic-land split),
//! types, tokens, value, the Commander rule checks and the bracket estimate.
//!
//! The commander, maybeboard aside, counts everywhere ("the deck" = commander + main board).

use crate::i18n::{tr, trf};
use crate::error::{Error, Result};
use crate::scryfall::model::TokenRef;
use crate::tags::{self, Tags};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap};

const WUBRG: [char; 5] = ['W', 'U', 'B', 'R', 'G'];

/// One card of the deck with what the stats need.
#[derive(Debug, Clone)]
struct DeckCard {
    oracle_id: String,
    name: String,
    qty: i64,
    board: String,
    layout: String,
    mana_cost: Option<String>,
    cmc: f64,
    type_line: String,
    oracle_text: String,
    colors: String,
    color_identity: String,
    produced_mana: String,
    game_changer: bool,
    commander_legality: Option<String>,
    tokens: Vec<TokenRef>,
    price: Option<f64>,
    /// Real copies owned anywhere (boxes and every deck).
    owned: i64,
    /// The cheapest euro price among the known printings: what buying one would cost.
    cheapest: Option<f64>,
}

impl DeckCard {
    fn front_type(&self) -> &str {
        self.type_line.split(" // ").next().unwrap_or("")
    }
    fn is_land(&self) -> bool {
        self.front_type().contains("Land")
    }
    fn is_basic(&self) -> bool {
        self.front_type().starts_with("Basic ")
    }
    fn in_deck(&self) -> bool {
        self.board != "maybe"
    }
}

fn load_cards(conn: &Connection, deck: i64) -> Result<Vec<DeckCard>> {
    let mut st = conn.prepare(
        "SELECT c.oracle_id, c.name, s.qty, s.board, c.layout, c.mana_cost, c.cmc, c.type_line,
                COALESCE(c.oracle_text, ''), c.colors, c.color_identity, c.produced_mana, c.game_changer,
                c.commander_legality, c.tokens, c.faces,
                COALESCE(
                  (SELECT CASE WHEN cp.finish = 'normal' THEN p.price_eur ELSE COALESCE(p.price_eur_foil, p.price_eur) END
                   FROM copy cp JOIN printing p ON p.scryfall_id = cp.scryfall_id
                   WHERE cp.location_id = s.deck_id AND p.oracle_id = s.oracle_id AND NOT cp.is_proxy
                   ORDER BY cp.id LIMIT 1),
                  (SELECT price_eur FROM printing WHERE scryfall_id = s.preferred_printing),
                  (SELECT MIN(price_eur) FROM printing WHERE oracle_id = s.oracle_id)),
                (SELECT COALESCE(SUM(cp.qty), 0) FROM copy cp JOIN printing p ON p.scryfall_id = cp.scryfall_id
                 WHERE p.oracle_id = s.oracle_id AND NOT cp.is_proxy),
                (SELECT MIN(price_eur) FROM printing WHERE oracle_id = s.oracle_id)
         FROM deck_slot s JOIN card c ON c.oracle_id = s.oracle_id
         WHERE s.deck_id = ?1
         ORDER BY c.name",
    )?;
    let rows = st
        .query_map([deck], |r| {
            let tokens: String = r.get(14)?;
            let faces: String = r.get(15)?;
            let mut text: String = r.get(8)?;
            // Double-faced cards keep their rules text on the faces.
            if text.is_empty() {
                let f: Vec<crate::scryfall::model::Face> = serde_json::from_str(&faces).unwrap_or_default();
                text = f.iter().filter_map(|f| f.oracle_text.clone()).collect::<Vec<_>>().join("\n");
            }
            Ok(DeckCard {
                oracle_id: r.get(0)?,
                name: r.get(1)?,
                qty: r.get(2)?,
                board: r.get(3)?,
                layout: r.get(4)?,
                mana_cost: r.get(5)?,
                cmc: r.get(6)?,
                type_line: r.get(7)?,
                oracle_text: text,
                colors: r.get(9)?,
                color_identity: r.get(10)?,
                produced_mana: r.get(11)?,
                game_changer: r.get(12)?,
                commander_legality: r.get(13)?,
                tokens: serde_json::from_str(&tokens).unwrap_or_default(),
                price: r.get(16)?,
                owned: r.get(17)?,
                cheapest: r.get(18)?,
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(rows)
}

// ---------- Pips ----------

/// Coloured pips of a mana cost, per colour (W, U, B, R, G). Hybrid symbols count for each of their
/// colours, Phyrexian and {2/W} symbols for their colour. Only the front face counts, except for
/// split and adventure cards, whose halves are both cast from the hand.
pub fn pips(mana_cost: &str, layout: &str) -> [i64; 5] {
    let all_faces = matches!(layout, "split" | "adventure");
    let mut out = [0; 5];
    for (i, face) in mana_cost.split(" // ").enumerate() {
        if i > 0 && !all_faces {
            break;
        }
        for sym in face.split('{').filter_map(|s| s.strip_suffix('}')) {
            for part in sym.split('/') {
                if let Some(k) = WUBRG.iter().position(|c| part.len() == 1 && part.starts_with(*c)) {
                    out[k] += 1;
                }
            }
        }
    }
    out
}

/// How much a pip of a spell of this mana value weighs: cheap spells need their colours earlier.
/// `weight` 0 counts every pip the same; at 1, a one-drop's pip weighs about 2.7 times a six-drop's.
pub fn pip_weight(mv: f64, weight: f64) -> f64 {
    1.0 + weight.clamp(0.0, 1.0) * (6.0 - mv.clamp(0.0, 6.0)) / 3.0
}

/// Colours a land makes. Lands that fetch (no mana of their own) count for the basic land types
/// they can find, or for every colour of the deck when they find "a basic land".
fn land_colours(c: &DeckCard, identity: &str) -> String {
    if !c.produced_mana.is_empty() {
        return c.produced_mana.clone();
    }
    let text = &c.oracle_text;
    if !text.contains("Search your library for") {
        return String::new();
    }
    crate::mana::fetched(text, identity)
}

fn basic_colour(c: &DeckCard) -> Option<char> {
    if !c.is_basic() {
        return None;
    }
    let t = c.front_type();
    [("Plains", 'W'), ("Island", 'U'), ("Swamp", 'B'), ("Mountain", 'R'), ("Forest", 'G')]
        .iter()
        .find(|(n, _)| t.contains(n))
        .map(|(_, c)| *c)
}

#[derive(Debug, Clone, Serialize)]
pub struct ColourRow {
    /// "W", "U", "B", "R" or "G".
    pub colour: String,
    pub pips: i64,
    /// Share of pips once weighted by mana value, 0–1.
    pub pip_share: f64,
    /// Lands that make this colour (a dual land counts for both), and other cards that do.
    pub land_sources: i64,
    pub other_sources: i64,
    /// Share of the coloured land sources, 0–1.
    pub source_share: f64,
    pub basics: i64,
    /// Basic lands of this colour the advice would play, with the same number of basics in all.
    pub suggested_basics: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ManaBase {
    pub weight: f64,
    pub colours: Vec<ColourRow>,
    /// One sentence, or empty when there is nothing to suggest.
    pub advice: String,
}

fn mana_base(cards: &[DeckCard], identity: &str, weight: f64) -> ManaBase {
    let cols: Vec<char> = WUBRG.iter().copied().filter(|c| identity.contains(*c)).collect();
    let mut pips_n = [0i64; 5];
    let mut pips_w = [0f64; 5];
    let mut land_src = [0i64; 5];
    let mut other_src = [0i64; 5];
    let mut basics = [0i64; 5];
    for c in cards.iter().filter(|c| c.in_deck()) {
        if let Some(cost) = &c.mana_cost {
            let p = pips(cost, &c.layout);
            for k in 0..5 {
                pips_n[k] += p[k] * c.qty;
                pips_w[k] += p[k] as f64 * c.qty as f64 * pip_weight(c.cmc, weight);
            }
        }
        let makes = if c.is_land() { land_colours(c, identity) } else { c.produced_mana.clone() };
        for (k, col) in WUBRG.iter().enumerate() {
            if makes.contains(*col) {
                if c.is_land() {
                    land_src[k] += c.qty;
                } else {
                    other_src[k] += c.qty;
                }
            }
        }
        if let Some(b) = basic_colour(c) {
            basics[WUBRG.iter().position(|x| *x == b).unwrap()] += c.qty;
        }
    }
    let idx = |c: char| WUBRG.iter().position(|x| *x == c).unwrap();
    let total_w: f64 = cols.iter().map(|c| pips_w[idx(*c)]).sum();
    let total_src: i64 = cols.iter().map(|c| land_src[idx(*c)]).sum();
    let pip_share = |c: char| if total_w > 0.0 { pips_w[idx(c)] / total_w } else { 0.0 };

    // Basic-land split: hand out the deck's basics one by one to the colour furthest below its share.
    let n_basics: i64 = cols.iter().map(|c| basics[idx(*c)]).sum();
    let mut suggested = [0i64; 5];
    let non_basic_total = total_src - n_basics;
    for _ in 0..n_basics {
        let best = cols
            .iter()
            .copied()
            .max_by(|a, b| {
                let gap = |c: char| {
                    let k = idx(c);
                    pip_share(c) * (non_basic_total + n_basics) as f64 - (land_src[k] - basics[k] + suggested[k]) as f64
                };
                gap(*a).partial_cmp(&gap(*b)).unwrap_or(std::cmp::Ordering::Equal)
            });
        if let Some(c) = best {
            suggested[idx(c)] += 1;
        }
    }

    let colours: Vec<ColourRow> = cols
        .iter()
        .map(|c| {
            let k = idx(*c);
            ColourRow {
                colour: c.to_string(),
                pips: pips_n[k],
                pip_share: pip_share(*c),
                land_sources: land_src[k],
                other_sources: other_src[k],
                source_share: if total_src > 0 { land_src[k] as f64 / total_src as f64 } else { 0.0 },
                basics: basics[k],
                suggested_basics: suggested[k],
            }
        })
        .collect();

    let advice = if cols.len() < 2 || n_basics == 0 || total_w == 0.0 {
        String::new()
    } else {
        let name = |c: &str| match c {
            "W" => tr("Plains"),
            "U" => tr("Islands"),
            "B" => tr("Swamps"),
            "R" => tr("Mountains"),
            _ => tr("Forests"),
        };
        let fewer: Vec<String> = colours
            .iter()
            .filter(|r| r.suggested_basics < r.basics)
            .map(|r| format!("{} {}", r.basics - r.suggested_basics, name(&r.colour)))
            .collect();
        let more: Vec<String> = colours
            .iter()
            .filter(|r| r.suggested_basics > r.basics)
            .map(|r| format!("{} {}", r.suggested_basics - r.basics, name(&r.colour)))
            .collect();
        if fewer.is_empty() {
            tr("The basic lands already match the colours the spells need.").into()
        } else {
            let and = tr(" and ");
            trf("Swap {fewer} for {more}.", &[("fewer", &fewer.join(and)), ("more", &more.join(and))])
        }
    };
    ManaBase { weight, colours, advice }
}

// ---------- Curve, types, tokens, value ----------

#[derive(Debug, Clone, Serialize)]
pub struct CurveBar {
    /// Mana value; 7 means "7 or more".
    pub mv: i64,
    /// Cards by colour: "W", "U", "B", "R", "G", "M" (multicolour) or "C" (colourless).
    pub by_colour: BTreeMap<String, i64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Count {
    pub name: String,
    pub count: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct TokenMade {
    pub name: String,
    pub type_line: Option<String>,
    pub scryfall_id: String,
    /// Deck cards that make it.
    pub made_by: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PricedCard {
    pub name: String,
    pub qty: i64,
    pub price_eur: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Value {
    pub total_eur: f64,
    /// Most expensive cards first (10 at most).
    pub top: Vec<PricedCard>,
    /// Cards Scryfall gives no euro price for.
    pub unpriced: Vec<String>,
    /// To buy: the deck's cards not owned anywhere (or fewer copies than it asks for), basic lands
    /// left out, at the cheapest printing's price. Most expensive first, all of them.
    pub to_buy_eur: f64,
    pub to_buy: Vec<PricedCard>,
    /// Cards to buy that Scryfall gives no euro price for.
    pub to_buy_unpriced: Vec<String>,
}

fn curve(cards: &[DeckCard]) -> (Vec<CurveBar>, f64, f64) {
    let mut bars: Vec<CurveBar> = (0..=7).map(|mv| CurveBar { mv, by_colour: BTreeMap::new() }).collect();
    let (mut sum, mut n, mut sum_all, mut n_all) = (0.0, 0i64, 0.0, 0i64);
    for c in cards.iter().filter(|c| c.in_deck()) {
        sum_all += c.cmc * c.qty as f64;
        n_all += c.qty;
        if c.is_land() {
            continue;
        }
        sum += c.cmc * c.qty as f64;
        n += c.qty;
        let key = match c.colors.len() {
            0 => "C".to_string(),
            1 => c.colors.clone(),
            _ => "M".to_string(),
        };
        let mv = (c.cmc.floor() as i64).clamp(0, 7);
        *bars[mv as usize].by_colour.entry(key).or_insert(0) += c.qty;
    }
    let avg = |s: f64, n: i64| if n > 0 { (s / n as f64 * 100.0).round() / 100.0 } else { 0.0 };
    (bars, avg(sum, n), avg(sum_all, n_all))
}

const CARD_TYPES: [&str; 9] =
    ["Creature", "Planeswalker", "Instant", "Sorcery", "Artifact", "Enchantment", "Battle", "Land", "Kindred"];

fn types(cards: &[DeckCard]) -> (Vec<Count>, Vec<Count>) {
    let mut t: BTreeMap<&str, i64> = BTreeMap::new();
    let mut sub: HashMap<String, i64> = HashMap::new();
    for c in cards.iter().filter(|c| c.in_deck()) {
        let front = c.front_type();
        let (main, subs) = front.split_once(" — ").unwrap_or((front, ""));
        for ty in CARD_TYPES.iter().filter(|ty| main.split_whitespace().any(|w| w == **ty)) {
            *t.entry(ty).or_insert(0) += c.qty;
        }
        if !c.is_basic() {
            for s in subs.split_whitespace() {
                *sub.entry(s.to_string()).or_insert(0) += c.qty;
            }
        }
    }
    let mut types: Vec<Count> = CARD_TYPES
        .iter()
        .filter_map(|ty| t.get(ty).map(|n| Count { name: ty.to_string(), count: *n }))
        .collect();
    types.sort_by(|a, b| b.count.cmp(&a.count));
    let mut subtypes: Vec<Count> = sub.into_iter().map(|(name, count)| Count { name, count }).collect();
    subtypes.sort_by(|a, b| b.count.cmp(&a.count).then(a.name.cmp(&b.name)));
    subtypes.truncate(15);
    (types, subtypes)
}

fn tokens(cards: &[DeckCard]) -> Vec<TokenMade> {
    let mut map: BTreeMap<(String, Option<String>), TokenMade> = BTreeMap::new();
    for c in cards.iter().filter(|c| c.in_deck()) {
        for t in &c.tokens {
            let e = map.entry((t.name.clone(), t.type_line.clone())).or_insert_with(|| TokenMade {
                name: t.name.clone(),
                type_line: t.type_line.clone(),
                scryfall_id: t.scryfall_id.clone(),
                made_by: Vec::new(),
            });
            if !e.made_by.contains(&c.name) {
                e.made_by.push(c.name.clone());
            }
        }
    }
    map.into_values().collect()
}

fn value(cards: &[DeckCard]) -> Value {
    let mut priced: Vec<PricedCard> = Vec::new();
    let mut unpriced = Vec::new();
    for c in cards.iter().filter(|c| c.in_deck()) {
        match c.price {
            Some(p) => priced.push(PricedCard { name: c.name.clone(), qty: c.qty, price_eur: p }),
            None => unpriced.push(c.name.clone()),
        }
    }
    let total: f64 = priced.iter().map(|p| p.price_eur * p.qty as f64).sum();
    priced.sort_by(|a, b| b.price_eur.partial_cmp(&a.price_eur).unwrap_or(std::cmp::Ordering::Equal));
    priced.truncate(10);
    let (mut to_buy, mut to_buy_unpriced) = (Vec::new(), Vec::new());
    for c in cards.iter().filter(|c| c.in_deck() && !c.is_basic() && c.owned < c.qty) {
        let qty = c.qty - c.owned;
        match c.cheapest {
            Some(p) => to_buy.push(PricedCard { name: c.name.clone(), qty, price_eur: p }),
            None => to_buy_unpriced.push(c.name.clone()),
        }
    }
    // + 0.0: an empty float sum is -0.0.
    let buy_total: f64 = to_buy.iter().map(|p| p.price_eur * p.qty as f64).sum::<f64>() + 0.0;
    to_buy.sort_by(|a, b| (b.price_eur * b.qty as f64).partial_cmp(&(a.price_eur * a.qty as f64)).unwrap_or(std::cmp::Ordering::Equal));
    Value {
        total_eur: (total * 100.0).round() / 100.0,
        top: priced,
        unpriced,
        to_buy_eur: (buy_total * 100.0).round() / 100.0,
        to_buy,
        to_buy_unpriced,
    }
}

// ---------- Rule checks ----------

#[derive(Debug, Clone, Serialize)]
pub struct RuleCheck {
    pub key: &'static str,
    /// What the rule says.
    pub rule: &'static str,
    /// true = passes, false = fails, null = could not be checked yet.
    pub ok: Option<bool>,
    pub detail: String,
    /// The cards at fault.
    pub cards: Vec<String>,
}

/// How a commander may share the command zone.
#[derive(Debug, Clone, PartialEq)]
enum Pairing {
    Partner,
    PartnerWith(String),
    PartnerGroup(String),
    FriendsForever,
    ChooseBackground,
    DoctorsCompanion,
}

fn pairings(text: &str) -> Vec<Pairing> {
    let mut out = Vec::new();
    for line in text.lines() {
        // Keyword lines, without their reminder text.
        let l = line.split(" (").next().unwrap_or("").trim();
        let p = if l == "Partner" {
            Pairing::Partner
        } else if let Some(n) = l.strip_prefix("Partner with ") {
            Pairing::PartnerWith(n.trim().to_string())
        } else if let Some(g) = l.strip_prefix("Partner—").or_else(|| l.strip_prefix("Partner — ")) {
            Pairing::PartnerGroup(g.trim().to_string())
        } else if l == "Friends forever" {
            Pairing::FriendsForever
        } else if l == "Choose a Background" {
            Pairing::ChooseBackground
        } else if l == "Doctor's companion" {
            Pairing::DoctorsCompanion
        } else {
            continue;
        };
        out.push(p);
    }
    out
}

/// True when the two printings' cards can lead a deck together (Partner, Friends forever,
/// Choose a Background, Doctor's companion...).
pub fn can_pair(conn: &Connection, a: &str, b: &str) -> Result<bool> {
    let sql = "SELECT c.oracle_id, c.name, c.layout, c.type_line, COALESCE(c.oracle_text, ''), c.faces
             FROM printing p JOIN card c ON c.oracle_id = p.oracle_id WHERE p.scryfall_id = ?1";
    Ok(valid_pair(&pair_card(conn, sql, a)?, &pair_card(conn, sql, b)?))
}

/// The same, for two cards by oracle ID (both stored).
pub fn can_pair_cards(conn: &Connection, a: &str, b: &str) -> Result<bool> {
    let sql = "SELECT c.oracle_id, c.name, c.layout, c.type_line, COALESCE(c.oracle_text, ''), c.faces
             FROM card c WHERE c.oracle_id = ?1";
    Ok(valid_pair(&pair_card(conn, sql, a)?, &pair_card(conn, sql, b)?))
}

/// A Scryfall search for the cards that might lead a deck together with this one (by oracle ID):
/// each result still has to pass `can_pair_cards`. None when it pairs with nothing.
pub fn partner_search(conn: &Connection, oracle_id: &str) -> Result<Option<String>> {
    let sql = "SELECT c.oracle_id, c.name, c.layout, c.type_line, COALESCE(c.oracle_text, ''), c.faces
             FROM card c WHERE c.oracle_id = ?1";
    let me = pair_card(conn, sql, oracle_id)?;
    let quote = |t: &str| t.replace('"', "");
    let mut parts: Vec<String> = Vec::new();
    for p in pairings(&me.oracle_text) {
        parts.push(match p {
            Pairing::Partner => "keyword:partner".into(),
            Pairing::PartnerWith(n) => format!("!\"{}\"", quote(&n)),
            Pairing::PartnerGroup(g) => format!("o:\"{}\"", quote(&g)),
            Pairing::FriendsForever => "o:\"friends forever\"".into(),
            Pairing::ChooseBackground => "(t:background t:enchantment)".into(),
            Pairing::DoctorsCompanion => "(t:time t:lord t:doctor)".into(),
        });
    }
    let ty = me.front_type();
    if ty.contains("Background") {
        parts.push("o:\"choose a background\"".into());
    }
    if ty.contains("Time Lord Doctor") {
        parts.push("keyword:\"doctor's companion\"".into());
    }
    if parts.is_empty() {
        return Ok(None);
    }
    Ok(Some(format!("({}) legal:commander", parts.join(" or "))))
}

fn pair_card(conn: &Connection, sql: &str, id: &str) -> Result<DeckCard> {
    Ok(conn.query_row(
        sql,
        [id],
        |r| {
            let faces: String = r.get(5)?;
            let mut text: String = r.get(4)?;
            if text.is_empty() {
                let f: Vec<crate::scryfall::model::Face> = serde_json::from_str(&faces).unwrap_or_default();
                text = f.iter().filter_map(|f| f.oracle_text.clone()).collect::<Vec<_>>().join("\n");
            }
            Ok(DeckCard {
                oracle_id: r.get(0)?,
                name: r.get(1)?,
                qty: 1,
                board: "commander".into(),
                layout: r.get(2)?,
                mana_cost: None,
                cmc: 0.0,
                type_line: r.get(3)?,
                oracle_text: text,
                colors: String::new(),
                color_identity: String::new(),
                produced_mana: String::new(),
                game_changer: false,
                commander_legality: None,
                tokens: Vec::new(),
                price: None,
                owned: 0,
                cheapest: None,
            })
        },
    )?)
}

fn valid_pair(a: &DeckCard, b: &DeckCard) -> bool {
    let (pa, pb) = (pairings(&a.oracle_text), pairings(&b.oracle_text));
    let has = |p: &[Pairing], x: &Pairing| p.contains(x);
    let front_name = |c: &DeckCard| c.name.split(" // ").next().unwrap_or("").to_string();
    if has(&pa, &Pairing::Partner) && has(&pb, &Pairing::Partner) {
        return true;
    }
    if has(&pa, &Pairing::FriendsForever) && has(&pb, &Pairing::FriendsForever) {
        return true;
    }
    if has(&pa, &Pairing::PartnerWith(front_name(b))) && has(&pb, &Pairing::PartnerWith(front_name(a))) {
        return true;
    }
    if pa.iter().any(|p| matches!(p, Pairing::PartnerGroup(g) if has(&pb, &Pairing::PartnerGroup(g.clone())))) {
        return true;
    }
    let one_way = |px: &[Pairing], y: &DeckCard| {
        (has(px, &Pairing::ChooseBackground) && y.front_type().contains("Background"))
            || (has(px, &Pairing::DoctorsCompanion) && y.front_type().contains("Time Lord Doctor"))
    };
    one_way(&pa, b) || one_way(&pb, a)
}

/// "A deck can have any number of cards named …" = None; "up to seven cards named …" = Some(7).
fn copies_allowed(text: &str) -> Option<Option<i64>> {
    if text.contains("A deck can have any number of cards named") {
        return Some(None);
    }
    let rest = text.split("A deck can have up to ").nth(1)?;
    let word = rest.split_whitespace().next()?;
    let n = match word {
        "two" => 2,
        "three" => 3,
        "four" => 4,
        "five" => 5,
        "six" => 6,
        "seven" => 7,
        "eight" => 8,
        "nine" => 9,
        "ten" => 10,
        w => w.parse().ok()?,
    };
    Some(Some(n))
}

fn commander_identity(cards: &[DeckCard]) -> Option<String> {
    let cmds: Vec<&DeckCard> = cards.iter().filter(|c| c.board == "commander").collect();
    if cmds.is_empty() {
        return None;
    }
    let all: String = cmds.iter().map(|c| c.color_identity.as_str()).collect();
    Some(WUBRG.iter().filter(|c| all.contains(**c)).collect())
}

fn rule_checks(conn: &Connection, deck: i64, cards: &[DeckCard], tags: &Tags) -> Result<Vec<RuleCheck>> {
    let in_deck: Vec<&DeckCard> = cards.iter().filter(|c| c.in_deck()).collect();
    let mut out = Vec::new();

    // 1. 100 cards.
    let n: i64 = in_deck.iter().map(|c| c.qty).sum();
    out.push(RuleCheck {
        key: "size",
        rule: tr("100 cards, commander included"),
        ok: Some(n == 100),
        detail: trf("{n} cards", &[("n", &n)]),
        cards: vec![],
    });

    // 2. Singleton (per card, all boards but the maybeboard together).
    let mut per_card: BTreeMap<&str, (i64, &DeckCard)> = BTreeMap::new();
    for c in &in_deck {
        per_card.entry(&c.oracle_id).or_insert((0, c)).0 += c.qty;
    }
    let extra: Vec<String> = per_card
        .values()
        .filter(|(q, c)| {
            *q > 1
                && !c.is_basic()
                && match copies_allowed(&c.oracle_text) {
                    Some(None) => false,
                    Some(Some(max)) => *q > max,
                    None => true,
                }
        })
        .map(|(q, c)| format!("{} ×{q}", c.name))
        .collect();
    out.push(RuleCheck {
        key: "singleton",
        rule: tr("One copy of each card, except basic lands and cards that allow more"),
        ok: Some(extra.is_empty()),
        detail: if extra.is_empty() { String::new() } else { trf("{n} cards with too many copies", &[("n", &extra.len())]) },
        cards: extra,
    });

    // 3. Colour identity.
    let identity = commander_identity(cards);
    let outside: Vec<String> = match &identity {
        Some(id) => in_deck
            .iter()
            .filter(|c| c.color_identity.chars().any(|k| !id.contains(k)))
            .map(|c| c.name.clone())
            .collect(),
        None => vec![],
    };
    out.push(RuleCheck {
        key: "identity",
        rule: tr("Every card within the commander's colour identity"),
        ok: identity.as_ref().map(|_| outside.is_empty()),
        detail: if identity.is_none() { tr("No commander to compare with").into() } else { String::new() },
        cards: outside,
    });

    // 4. Commander(s).
    let cmds: Vec<&DeckCard> = in_deck.iter().copied().filter(|c| c.board == "commander").collect();
    let (ok, detail, bad) = if cmds.is_empty() {
        (Some(false), tr("No card is in the commander section").to_string(), vec![])
    } else if cmds.len() > 2 || cmds.iter().any(|c| c.qty > 1) {
        (Some(false), tr("More than two commanders").to_string(), cmds.iter().map(|c| c.name.clone()).collect())
    } else if !tags.known(tags::COMMANDER) {
        (None, tr("Not checked yet: the list of possible commanders has not been downloaded").to_string(), vec![])
    } else {
        let not_cmd: Vec<String> = cmds
            .iter()
            .filter(|c| !tags.can_lead(&c.oracle_id, &c.type_line, &c.oracle_text))
            .map(|c| c.name.clone())
            .collect();
        if !not_cmd.is_empty() {
            (Some(false), tr("Cannot be a commander").to_string(), not_cmd)
        } else if cmds.len() == 2 && !valid_pair(cmds[0], cmds[1]) {
            (
                Some(false),
                tr("These two cannot be commanders together (Partner, Background…)").to_string(),
                cmds.iter().map(|c| c.name.clone()).collect(),
            )
        } else {
            (Some(true), String::new(), vec![])
        }
    };
    out.push(RuleCheck { key: "commander", rule: tr("A valid commander, or a valid pair"), ok, detail, cards: bad });

    // 5. Banned cards.
    let banned: Vec<String> = in_deck
        .iter()
        .filter(|c| c.commander_legality.as_deref() == Some("banned"))
        .map(|c| c.name.clone())
        .collect();
    out.push(RuleCheck {
        key: "banned",
        rule: tr("No card banned in Commander"),
        ok: Some(banned.is_empty()),
        detail: String::new(),
        cards: banned,
    });

    // 6. Not more than the copies held: real copies anywhere, plus proxies in this deck.
    let mut held: HashMap<String, i64> = HashMap::new();
    let mut st = conn.prepare(
        "SELECT p.oracle_id, SUM(cp.qty) FROM copy cp JOIN printing p ON p.scryfall_id = cp.scryfall_id
         WHERE NOT cp.is_proxy OR cp.location_id = ?1 GROUP BY p.oracle_id",
    )?;
    for row in st.query_map([deck], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))? {
        let (o, q) = row?;
        held.insert(o, q);
    }
    let short: Vec<String> = per_card
        .iter()
        .filter(|(o, (q, c))| !c.is_basic() && *q > held.get(**o).copied().unwrap_or(0))
        .map(|(o, (q, c))| {
            let h = held.get(*o).copied().unwrap_or(0);
            trf("{name}: {listed} listed, {held} held", &[("name", &c.name), ("listed", &q), ("held", &h)])
        })
        .collect();
    out.push(RuleCheck {
        key: "held",
        rule: tr("No card listed more times than the real copies and proxies you have"),
        ok: Some(short.is_empty()),
        detail: String::new(),
        cards: short,
    });
    Ok(out)
}

// ---------- Bracket ----------
// Commander Brackets as updated on 14 December 2026: 1 Exhibition, 2 Battlecruiser, 3 Clash,
// 4 High-Power, 5 Unlimited (the old brackets 4 and 5 merged into 5).
//   1–2: no Game Changers, no two-card combos, no mass land denial, no more than one extra turn.
//   3:   up to three Game Changers, none of them fast mana; otherwise as 1–2.
//   4:   up to six Game Changers, up to three of them fast mana; combos and extra turns allowed;
//        still no mass land denial.
//   5:   no limits.
// Extra turns: "Do you intend to take more than one additional turn?" — one extra-turn card per
// deck is Wizards' guide, so a second one is what moves a deck to bracket 4.

/// The Game Changers that are permanent fast mana (Wizards' own category): none in bracket 3,
/// three at most in bracket 4.
const FAST_MANA: [&str; 12] = [
    "Ancient Tomb",
    "Chrome Mox",
    "Gaea's Cradle",
    "Gemstone Caverns",
    "Grim Monolith",
    "Lion's Eye Diamond",
    "Mana Vault",
    "Mishra's Workshop",
    "Mox Amber",
    "Mox Diamond",
    "Mox Opal",
    "Serra's Sanctum",
];

#[derive(Debug, Clone, Serialize)]
pub struct Bracket {
    /// Lowest bracket the deck fits (1–5); a minimum, not a rating.
    pub minimum: i64,
    /// Why it is not lower.
    pub reasons: Vec<String>,
    pub game_changers: Vec<String>,
    /// The Game Changers among them that are fast mana.
    pub fast_mana: Vec<String>,
    pub mass_land_denial: Vec<String>,
    pub extra_turns: Vec<String>,
    /// False until the mass-land-denial and extra-turn lists have been downloaded.
    pub lists_known: bool,
    /// Bracket Warren aims for, if set.
    pub target: Option<i64>,
    /// Two-card combos Commander Spellbook found ("A + B").
    pub two_card_combos: Vec<String>,
    /// False until the deck's combos have been looked up (Build sub-tab) for its current list.
    pub combos_known: bool,
}

/// Why a deck is at least in a bracket, in the language chosen.
mod why {
    use crate::i18n::trf;
    pub fn gc_low(n: usize) -> String {
        if n == 1 {
            trf("{n} Game Changer: none in brackets 1 and 2", &[("n", &n)])
        } else {
            trf("{n} Game Changers: none in brackets 1 and 2", &[("n", &n)])
        }
    }
    pub fn gc_mid(n: usize) -> String {
        trf("{n} Game Changers: bracket 3 allows three", &[("n", &n)])
    }
    pub fn gc_high(n: usize) -> String {
        trf("{n} Game Changers: bracket 4 allows six", &[("n", &n)])
    }
    pub fn fast_low(list: &str) -> String {
        trf("Fast mana ({list}): none in bracket 3", &[("list", &list)])
    }
    pub fn fast_high(n: usize) -> String {
        trf("{n} fast mana Game Changers: bracket 4 allows three", &[("n", &n)])
    }
    pub fn turns(n: usize) -> String {
        if n == 1 {
            trf("{n} extra-turn card: up to bracket 3, one extra turn per game at most", &[("n", &n)])
        } else {
            trf("{n} extra-turn cards: up to bracket 3, one extra turn per game at most", &[("n", &n)])
        }
    }
    pub fn combos(n: usize, list: &str) -> String {
        if n == 1 {
            trf("Two-card combo ({list}): none up to bracket 3", &[("list", &list)])
        } else {
            trf("Two-card combos ({list}): none up to bracket 3", &[("list", &list)])
        }
    }
    pub fn mld(list: &str) -> String {
        trf("Mass land denial ({list}): none up to bracket 4", &[("list", &list)])
    }
}

fn bracket(cards: &[DeckCard], tags: &Tags, target: Option<i64>, combos: Option<Vec<String>>) -> Bracket {
    let names = |f: &dyn Fn(&DeckCard) -> bool| -> Vec<String> {
        cards.iter().filter(|c| c.in_deck() && f(c)).map(|c| c.name.clone()).collect()
    };
    // The weekly list when downloaded (it follows changes of the official list), else the card's flag.
    let gc = names(&|c| tags.has(tags::GAME_CHANGER, &c.oracle_id).unwrap_or(c.game_changer));
    let fast: Vec<String> = gc.iter().filter(|n| FAST_MANA.contains(&n.as_str())).cloned().collect();
    let mld = names(&|c| tags.has(tags::MASS_LAND_DENIAL, &c.oracle_id) == Some(true));
    let turns = names(&|c| tags.has(tags::EXTRA_TURN, &c.oracle_id) == Some(true));
    let combos_known = combos.is_some();
    let two_card_combos = combos.unwrap_or_default();

    let mut minimum = 1;
    let mut reasons = Vec::new();
    let mut raise = |to: i64, why: String| {
        minimum = minimum.max(to);
        reasons.push(why);
    };
    match gc.len() {
        0 => {}
        1..=3 => raise(3, why::gc_low(gc.len())),
        4..=6 => raise(4, why::gc_mid(gc.len())),
        n => raise(5, why::gc_high(n)),
    }
    match fast.len() {
        0 => {}
        1..=3 => raise(4, why::fast_low(&fast.join(", "))),
        n => raise(5, why::fast_high(n)),
    }
    if turns.len() > 1 {
        raise(4, why::turns(turns.len()));
    }
    if !two_card_combos.is_empty() {
        raise(4, why::combos(two_card_combos.len(), &two_card_combos.join("; ")));
    }
    if !mld.is_empty() {
        raise(5, why::mld(&mld.join(", ")));
    }
    Bracket {
        minimum,
        reasons,
        game_changers: gc,
        fast_mana: fast,
        mass_land_denial: mld,
        extra_turns: turns,
        lists_known: tags.known(tags::MASS_LAND_DENIAL) && tags.known(tags::EXTRA_TURN),
        target,
        two_card_combos,
        combos_known,
    }
}

// ---------- Everything for one deck ----------

#[derive(Debug, Clone, Serialize)]
pub struct DeckStats {
    pub curve: Vec<CurveBar>,
    pub avg_mv: f64,
    pub avg_mv_with_lands: f64,
    pub mana: ManaBase,
    pub types: Vec<Count>,
    pub subtypes: Vec<Count>,
    pub tokens: Vec<TokenMade>,
    pub value: Value,
    pub rules: Vec<RuleCheck>,
    pub bracket: Bracket,
}

fn deck_identity(cards: &[DeckCard]) -> String {
    commander_identity(cards).unwrap_or_else(|| {
        let all: String = cards.iter().map(|c| c.color_identity.as_str()).collect();
        WUBRG.iter().filter(|c| all.contains(**c)).collect()
    })
}

pub fn deck_stats(conn: &Connection, deck: i64, weight: f64) -> Result<DeckStats> {
    let target: Option<i64> = conn
        .query_row("SELECT target_bracket FROM deck WHERE location_id = ?1", [deck], |r| r.get(0))
        .optional()?
        .ok_or_else(|| Error::Other(tr("this deck no longer exists").into()))?;
    let cards = load_cards(conn, deck)?;
    let tags = Tags::load(conn)?;
    let (curve, avg_mv, avg_mv_with_lands) = curve(&cards);
    let (types, subtypes) = types(&cards);
    Ok(DeckStats {
        curve,
        avg_mv,
        avg_mv_with_lands,
        mana: mana_base(&cards, &deck_identity(&cards), weight),
        types,
        subtypes,
        tokens: tokens(&cards),
        value: value(&cards),
        rules: rule_checks(conn, deck, &cards, &tags)?,
        bracket: bracket(&cards, &tags, target, crate::advice::two_card_combos(conn, deck)?),
    })
}

/// What Recon needs to know about a card, in the deck or not, to calculate with it.
#[derive(Debug, Clone, Serialize)]
pub struct CardFacts {
    pub oracle_id: String,
    /// Coloured symbols of its cost: W, U, B, R, G.
    pub pips: [i64; 5],
    /// Colours of the deck a land makes (or can fetch).
    pub land_mana: String,
    /// The mana it gives besides (rocks, creatures, land searches…), or a land worth more than one.
    pub gives: Option<crate::mana::Gives>,
    /// ramp, draw, removal, board-wipe (Scryfall's tags).
    pub roles: Vec<String>,
    pub game_changer: bool,
    /// Cheapest known printing, in euros.
    pub price_eur: Option<f64>,
}

/// The facts of these cards, as cards of this deck (its colours decide what a fetch land is worth).
pub fn card_facts(conn: &Connection, deck: i64, oracles: &[String]) -> Result<Vec<CardFacts>> {
    let identity = deck_identity(&load_cards(conn, deck)?);
    let tags = Tags::load(conn)?;
    let mut st = conn.prepare(
        "SELECT name, layout, mana_cost, type_line, COALESCE(oracle_text, ''), produced_mana, game_changer, faces,
                (SELECT MIN(price_eur) FROM printing WHERE oracle_id = ?1)
         FROM card WHERE oracle_id = ?1",
    )?;
    let mut out = Vec::with_capacity(oracles.len());
    for o in oracles {
        let found = st
            .query_row([o], |r| {
                let faces: String = r.get(7)?;
                let mut text: String = r.get(4)?;
                if text.is_empty() {
                    let f: Vec<crate::scryfall::model::Face> = serde_json::from_str(&faces).unwrap_or_default();
                    text = f.iter().filter_map(|f| f.oracle_text.clone()).collect::<Vec<_>>().join("\n");
                }
                Ok(DeckCard {
                    oracle_id: o.clone(),
                    name: r.get(0)?,
                    qty: 1,
                    board: "main".into(),
                    layout: r.get(1)?,
                    mana_cost: r.get(2)?,
                    cmc: 0.0,
                    type_line: r.get(3)?,
                    oracle_text: text,
                    colors: String::new(),
                    color_identity: String::new(),
                    produced_mana: r.get(5)?,
                    game_changer: r.get(6)?,
                    commander_legality: None,
                    tokens: vec![],
                    price: None,
                    owned: 0,
                    cheapest: r.get(8)?,
                })
            })
            .optional()?;
        let Some(c) = found else { continue };
        let land_mana = if c.is_land() { land_colours(&c, &identity).chars().filter(|x| identity.contains(*x)).collect() } else { String::new() };
        // Without a cost it cannot simply be cast (Sol Talisman).
        let castable = c.is_land() || c.mana_cost.as_deref().is_some_and(|m| !m.is_empty());
        let gives = if castable { crate::mana::gives(&c.name, &c.type_line, &c.oracle_text, &c.produced_mana, &identity) } else { None };
        out.push(CardFacts {
            gives,
            pips: pips(c.mana_cost.as_deref().unwrap_or(""), &c.layout),
            land_mana,
            roles: crate::advice::roles(&tags, o),
            game_changer: tags.has(tags::GAME_CHANGER, o).unwrap_or(c.game_changer),
            price_eur: c.cheapest,
            oracle_id: c.oracle_id,
        });
    }
    Ok(out)
}

/// The bracket shown on a deck's hexagon: the one set by hand, whatever its cards say (a bracket is there
/// to talk about a deck before a game), or the lowest its cards fit when none is set.
pub fn shown_bracket(conn: &Connection, deck: i64, tags: &Tags) -> Result<i64> {
    let target: Option<i64> =
        conn.query_row("SELECT target_bracket FROM deck WHERE location_id = ?1", [deck], |r| r.get(0)).optional()?.flatten();
    if let Some(set) = target {
        return Ok(set);
    }
    let cards = load_cards(conn, deck)?;
    Ok(bracket(&cards, tags, None, crate::advice::two_card_combos(conn, deck)?).minimum)
}

/// The rules a deck fails, for its tile (rules not checked yet are left out).
pub fn failed_rules(conn: &Connection, deck: i64, tags: &Tags) -> Result<Vec<String>> {
    let cards = load_cards(conn, deck)?;
    Ok(rule_checks(conn, deck, &cards, tags)?
        .into_iter()
        .filter(|r| r.ok == Some(false))
        .map(|r| r.rule.to_string())
        .collect())
}

pub fn set_target_bracket(conn: &Connection, deck: i64, bracket: Option<i64>) -> Result<()> {
    if bracket.is_some_and(|b| !(1..=5).contains(&b)) {
        return Err(Error::Other(tr("a bracket is between 1 and 5").into()));
    }
    conn.execute("UPDATE deck SET target_bracket = ?1 WHERE location_id = ?2", params![bracket, deck])?;
    Ok(())
}

/// The kind of deck aimed for: one of its commander's EDHREC themes (slug), or none.
pub fn set_deck_theme(conn: &Connection, deck: i64, theme: Option<&str>) -> Result<()> {
    let theme = theme.map(str::trim).filter(|t| !t.is_empty());
    if theme.is_some_and(|t| !t.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')) {
        return Err(Error::Other(tr("not an EDHREC theme").into()));
    }
    conn.execute("INSERT OR IGNORE INTO deck (location_id) VALUES (?1)", [deck])?;
    conn.execute("UPDATE deck SET theme = ?1 WHERE location_id = ?2", params![theme, deck])?;
    Ok(())
}

/// What the deck aims for: (bracket, theme), as EDHREC's page filter.
pub fn deck_aim(conn: &Connection, deck: i64) -> Result<crate::web::EdhrecFilter> {
    let (bracket, theme): (Option<i64>, Option<String>) = conn
        .query_row("SELECT target_bracket, theme FROM deck WHERE location_id = ?1", [deck], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?
        .unwrap_or((None, None));
    Ok(crate::web::EdhrecFilter { theme, bracket: bracket.map(|b| b as u8), budget: None })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use crate::import::{Board, DeckLine};
    use crate::library;

    #[test]
    fn pip_counting() {
        assert_eq!(pips("{2}{B}{B}", "normal"), [0, 0, 2, 0, 0]);
        assert_eq!(pips("{W/U}{B/P}{2/G}{X}{C}", "normal"), [1, 1, 1, 0, 1]);
        assert_eq!(pips("{1}{R} // {1}{U}", "split"), [0, 1, 0, 1, 0]);
        assert_eq!(pips("{1}{R} // {1}{U}", "modal_dfc"), [0, 0, 0, 1, 0]);
        assert!(pip_weight(1.0, 1.0) > 2.0 * pip_weight(6.0, 1.0));
        assert_eq!(pip_weight(1.0, 0.0), 1.0);
    }

    #[test]
    fn bracket_rules() {
        let card = |name: &str, gc: bool| DeckCard {
            oracle_id: name.into(),
            name: name.into(),
            qty: 1,
            board: "main".into(),
            layout: "normal".into(),
            mana_cost: None,
            cmc: 0.0,
            type_line: String::new(),
            oracle_text: String::new(),
            colors: String::new(),
            color_identity: String::new(),
            produced_mana: String::new(),
            game_changer: gc,
            commander_legality: None,
            tokens: vec![],
            price: None,
            owned: 0,
            cheapest: None,
        };
        let conn = crate::db::open_in_memory().unwrap();
        let tags = Tags::load(&conn).unwrap();
        let min = |cards: &[DeckCard], combos: Vec<&str>| {
            bracket(cards, &tags, None, Some(combos.into_iter().map(String::from).collect())).minimum
        };
        let sol = card("Sol Ring", false);
        assert_eq!(min(&[sol.clone()], vec![]), 1, "Sol Ring is not a Game Changer");
        let tutors: Vec<DeckCard> = ["Demonic Tutor", "Vampiric Tutor", "Rhystic Study"].iter().map(|n| card(n, true)).collect();
        assert_eq!(min(&tutors, vec![]), 3);
        let mut with_vault = tutors.clone();
        with_vault[2] = card("Mana Vault", true);
        let b = bracket(&with_vault, &tags, None, Some(vec![]));
        assert_eq!((b.minimum, b.fast_mana.clone()), (4, vec!["Mana Vault".to_string()]), "no fast mana in bracket 3");
        assert_eq!(min(&tutors, vec!["A + B"]), 4, "two-card combos start at bracket 4");
        let six: Vec<DeckCard> = (0..6).map(|i| card(&format!("GC{i}"), true)).collect();
        assert_eq!(min(&six, vec![]), 4);
        let seven: Vec<DeckCard> = (0..7).map(|i| card(&format!("GC{i}"), true)).collect();
        assert_eq!(min(&seven, vec![]), 5);
        let moxen: Vec<DeckCard> = ["Mox Opal", "Mox Amber", "Mox Diamond", "Chrome Mox"].iter().map(|n| card(n, true)).collect();
        assert_eq!(min(&moxen, vec![]), 5, "four fast mana Game Changers");
        assert_eq!(min(&moxen[..3], vec![]), 4);
    }

    #[test]
    fn pairing_rules() {
        let card = |name: &str, ty: &str, text: &str| DeckCard {
            oracle_id: name.into(),
            name: name.into(),
            qty: 1,
            board: "commander".into(),
            layout: "normal".into(),
            mana_cost: None,
            cmc: 0.0,
            type_line: ty.into(),
            oracle_text: text.into(),
            colors: String::new(),
            color_identity: String::new(),
            produced_mana: String::new(),
            game_changer: false,
            commander_legality: None,
            tokens: vec![],
            price: None,
            owned: 0,
            cheapest: None,
        };
        let a = card("Thrasios", "Legendary Creature", "Partner (You can have two commanders if both have partner.)\n{4}: ...");
        let b = card("Tymna", "Legendary Creature", "Lifelink\nPartner (You can have two commanders if both have partner.)");
        let c = card("Wilson", "Legendary Creature", "Choose a Background (You can have a Background as a second commander.)");
        let d = card("Raised by Giants", "Legendary Enchantment — Background", "Commander creatures you own...");
        let e = card("Pir, Imaginative Rascal", "Legendary Creature", "Partner with Toothy, Imaginary Friend (When this...)");
        let f = card("Toothy, Imaginary Friend", "Legendary Creature", "Partner with Pir, Imaginative Rascal (When...)");
        let g = card("Rick", "Legendary Creature", "Partner—Survivors (You can have two commanders if both have this ability.)");
        let h = card("Daryl", "Legendary Creature", "Partner—Survivors (You can have two commanders if both have this ability.)");
        assert!(valid_pair(&a, &b));
        assert!(valid_pair(&c, &d) && valid_pair(&d, &c));
        assert!(valid_pair(&e, &f));
        assert!(valid_pair(&g, &h));
        assert!(!valid_pair(&a, &c));
        assert!(!valid_pair(&a, &e), "Partner with names a specific card");
        assert!(!valid_pair(&a, &g));
        assert_eq!(copies_allowed("A deck can have up to seven cards named Seven Dwarves."), Some(Some(7)));
        assert_eq!(copies_allowed("A deck can have any number of cards named Relentless Rats."), Some(None));
        assert_eq!(copies_allowed("Flying"), None);
    }

    /// Ratadrabik (WB commander) with Swamps, Plains, a WB spell, a B spell, a red card (outside the
    /// identity), two Sol Rings (singleton), Armageddon (mass land denial), Demonic Tutor (Game Changer).
    fn sample() -> (Connection, i64) {
        let mut conn = db::open_in_memory().unwrap();
        let add = |oracle: &str, name: &str, cost: &str, cmc: f64, ty: &str, text: &str, ident: &str, produced: &str, gc: bool, price: f64| {
            conn.execute(
                "INSERT INTO card (oracle_id, name, layout, mana_cost, cmc, type_line, oracle_text, colors,
                    color_identity, produced_mana, keywords, game_changer, commander_legality, faces, tokens, updated_at)
                 VALUES (?1, ?2, 'normal', ?3, ?4, ?5, ?6, ?7, ?7, ?8, '[]', ?9, 'legal', '[]', ?10, 0)",
                params![
                    oracle, name, cost, cmc, ty, text, ident, produced, gc,
                    if name == "Ratadrabik of Urborg" { r#"[{"scryfall_id":"t-zombie","name":"Zombie","type_line":"Token Creature — Zombie"}]"# } else { "[]" }
                ],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO printing (scryfall_id, oracle_id, set_code, set_name, collector_number, rarity, lang,
                    price_eur, raw, updated_at) VALUES (?1, ?2, 'SET', 'Set', '1', 'rare', 'en', ?3, '{}', 0)",
                params![format!("p-{oracle}"), oracle, price],
            )
            .unwrap();
        };
        add("rata", "Ratadrabik of Urborg", "{2}{W}{B}", 4.0, "Legendary Creature — Zombie Wizard", "Vigilance, ward {2}", "WB", "", false, 2.0);
        add("swamp", "Swamp", "", 0.0, "Basic Land — Swamp", "", "B", "B", false, 0.1);
        add("plains", "Plains", "", 0.0, "Basic Land — Plains", "", "W", "W", false, 0.1);
        add("orzhov", "Orzhov Basilica", "", 0.0, "Land", "", "WB", "WB", false, 0.3);
        add("tutor", "Demonic Tutor", "{1}{B}", 2.0, "Sorcery", "Search your library for a card...", "B", "", true, 30.0);
        add("bolt", "Lightning Bolt", "{R}", 1.0, "Instant", "", "R", "", false, 1.0);
        add("sol", "Sol Ring", "{1}", 1.0, "Artifact", "", "", "C", false, 1.5);
        add("geddon", "Armageddon", "{3}{W}", 4.0, "Sorcery", "Destroy all lands.", "W", "", false, 10.0);
        add("zombify", "Zombify", "{3}{B}", 4.0, "Sorcery", "", "B", "", false, 0.5);
        let line = |name: &str, qty: i64, board: Board| DeckLine {
            line: 1, qty, name: name.into(), set: None, collector_number: None, finish: "normal".into(), board,
        };
        let deck = library::replace_deck(
            &mut conn,
            "Rata",
            &[
                (line("Ratadrabik of Urborg", 1, Board::Commander), "p-rata".into()),
                (line("Swamp", 3, Board::Main), "p-swamp".into()),
                (line("Plains", 3, Board::Main), "p-plains".into()),
                (line("Orzhov Basilica", 1, Board::Main), "p-orzhov".into()),
                (line("Demonic Tutor", 1, Board::Main), "p-tutor".into()),
                (line("Lightning Bolt", 1, Board::Main), "p-bolt".into()),
                (line("Sol Ring", 2, Board::Main), "p-sol".into()),
                (line("Armageddon", 1, Board::Main), "p-geddon".into()),
                (line("Zombify", 3, Board::Main), "p-zombify".into()),
            ],
        )
        .unwrap();
        tags::store(&mut conn, tags::COMMANDER, &["rata".into()]).unwrap();
        tags::store(&mut conn, tags::MASS_LAND_DENIAL, &["geddon".into()]).unwrap();
        tags::store(&mut conn, tags::EXTRA_TURN, &[]).unwrap();
        (conn, deck)
    }

    #[test]
    fn undo_brings_a_deleted_deck_back() {
        // Deleting a deck takes its slots and copies with it (cascade); Undo puts all of it back.
        let (mut conn, deck) = sample();
        let rows = |c: &Connection| -> (i64, i64, i64) {
            c.query_row(
                "SELECT (SELECT COUNT(*) FROM location), (SELECT COUNT(*) FROM deck_slot), (SELECT COUNT(*) FROM copy)",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap()
        };
        let before = rows(&conn);
        crate::undo::step(&mut conn, "Deck deleted", |c| crate::library::delete_location(c, deck)).unwrap();
        assert_eq!(rows(&conn), (before.0 - 1, 0, 0));
        let id = crate::undo::offer(&conn).unwrap().unwrap().id;
        crate::undo::undo(&mut conn, id).unwrap();
        assert_eq!(rows(&conn), before);
        assert_eq!(deck_stats(&conn, deck, 0.0).unwrap().value.top[0].name, "Demonic Tutor");
    }

    #[test]
    fn whole_deck() {
        let (conn, deck) = sample();
        let s = deck_stats(&conn, deck, 0.0).unwrap();

        // Curve: lands left out; Ratadrabik is multicolour at 4.
        assert_eq!(s.curve[4].by_colour.get("M"), Some(&1));
        assert_eq!(s.curve[1].by_colour.get("C"), Some(&2));
        assert_eq!(s.curve[0].by_colour.len(), 0);
        // 9 spells: 4 + 2 + 1 + 1 + 1 + 4 + 4*3 = 25 → 2.78; with 7 lands over 16 cards: 1.56.
        assert_eq!((s.avg_mv, s.avg_mv_with_lands), (2.78, 1.56));

        // Pips: W 1 (Rata) + 1 (Geddon) = 2, B 1 + 1 + 3 = 5 (Bolt's red is outside the identity).
        let w = s.mana.colours.iter().find(|c| c.colour == "W").unwrap();
        let b = s.mana.colours.iter().find(|c| c.colour == "B").unwrap();
        assert_eq!((w.pips, b.pips), (2, 5));
        assert_eq!((w.land_sources, b.land_sources), (4, 4), "basics + the dual land");
        // 6 basics, pips 2:5 → 8 coloured land sources should be about 2.3 W and 5.7 B.
        // With the dual land making one of each: 1 Plains + 5 Swamps (W 2, B 6) is the closest.
        assert_eq!((w.suggested_basics, b.suggested_basics), (1, 5));
        assert_eq!(s.mana.advice, "Swap 2 Plains for 2 Swamps.");

        assert_eq!((s.types[0].name.as_str(), s.types[0].count), ("Land", 7));
        assert_eq!(s.tokens[0].made_by, vec!["Ratadrabik of Urborg".to_string()]);
        assert_eq!(s.value.top[0].name, "Demonic Tutor");
        // An imported deck owns its cards: nothing to buy.
        assert_eq!((s.value.to_buy_eur, s.value.to_buy.len()), (0.0, 0));

        let tutor: String = conn.query_row("SELECT oracle_id FROM card WHERE name = 'Demonic Tutor'", [], |r| r.get(0)).unwrap();
        let facts = card_facts(&conn, deck, &[tutor.clone(), "unknown".into()]).unwrap();
        assert_eq!((facts.len(), facts[0].oracle_id.as_str(), facts[0].game_changer), (1, tutor.as_str(), true));
        assert_eq!((facts[0].pips, facts[0].land_mana.as_str()), ([0, 0, 1, 0, 0], ""));

        let rule = |k: &str| s.rules.iter().find(|r| r.key == k).unwrap();
        assert_eq!(rule("size").ok, Some(false));
        assert_eq!(rule("singleton").cards, vec!["Sol Ring ×2".to_string(), "Zombify ×3".to_string()]);
        assert_eq!(rule("identity").cards, vec!["Lightning Bolt".to_string()]);
        assert_eq!(rule("commander").ok, Some(true));
        assert_eq!(rule("banned").ok, Some(true));
        assert_eq!(rule("held").ok, Some(true), "the import put every listed copy in the deck");

        assert_eq!(s.bracket.minimum, 5, "mass land denial");
        assert_eq!(s.bracket.game_changers, vec!["Demonic Tutor".to_string()]);
        assert!(s.bracket.lists_known);

        let failed = failed_rules(&conn, deck, &Tags::load(&conn).unwrap()).unwrap();
        assert_eq!(failed.len(), 3);
        set_target_bracket(&conn, deck, Some(3)).unwrap();
        assert!(set_target_bracket(&conn, deck, Some(9)).is_err());
        let tags = Tags::load(&conn).unwrap();
        assert_eq!(shown_bracket(&conn, deck, &tags).unwrap(), 3, "set by hand: shown, even when its cards need more");
        set_target_bracket(&conn, deck, None).unwrap();
        assert_eq!(shown_bracket(&conn, deck, &tags).unwrap(), 5, "none set: what its cards need");
        set_target_bracket(&conn, deck, Some(3)).unwrap();
        conn.execute("UPDATE deck_slot SET board = 'maybe' WHERE deck_id = ?1 AND board = 'main'", [deck]).unwrap();
        conn.execute("UPDATE deck_slot SET board = 'main' WHERE deck_id = ?1 AND board = 'maybe'", [deck]).unwrap();
        assert!(set_deck_theme(&conn, deck, Some("../x")).is_err());
        set_deck_theme(&conn, deck, Some("reanimator")).unwrap();
        let aim = deck_aim(&conn, deck).unwrap();
        assert_eq!((aim.bracket, aim.theme.as_deref()), (Some(3), Some("reanimator")));
        set_deck_theme(&conn, deck, Some(" ")).unwrap();
        assert_eq!(deck_aim(&conn, deck).unwrap().theme, None);
        assert_eq!(deck_stats(&conn, deck, 0.0).unwrap().bracket.target, Some(3));

        // Without the Tutor and with one Zombify of three: 30 + 2 × 0.5.
        conn.execute("DELETE FROM copy WHERE scryfall_id = 'p-tutor'", []).unwrap();
        conn.execute("UPDATE copy SET qty = 1 WHERE scryfall_id = 'p-zombify'", []).unwrap();
        let v = deck_stats(&conn, deck, 0.0).unwrap().value;
        assert_eq!(v.to_buy_eur, 31.0);
        assert_eq!((v.to_buy[0].name.as_str(), v.to_buy[1].qty), ("Demonic Tutor", 2));
    }

    #[test]
    fn partner_searches() {
        let conn = db::open_in_memory().unwrap();
        let card = |o: &str, name: &str, ty: &str, text: &str| {
            conn.execute(
                "INSERT INTO card (oracle_id, name, layout, cmc, type_line, oracle_text, colors, color_identity, produced_mana,
                    keywords, game_changer, faces, tokens, updated_at)
                 VALUES (?1, ?2, 'normal', 3, ?3, ?4, '', '', '', '[]', 0, '[]', '[]', 0)",
                rusqlite::params![o, name, ty, text],
            )
            .unwrap();
        };
        card("tymna", "Tymna the Weaver", "Legendary Creature — Human Cleric", "Lifelink\nPartner (You can have two commanders if both have partner.)");
        card("pir", "Pir, Imaginative Rascal", "Legendary Creature — Human", "Partner with Toothy, Imaginary Friend (When this creature enters…)");
        card("wilson", "Wilson, Refined Grizzly", "Legendary Creature — Bear Warrior", "Choose a Background (You can have a Background as a second commander.)");
        card("bg", "Raised by Giants", "Legendary Enchantment — Background", "Commander creatures you own have base power and toughness 10/10.");
        card("ayara", "Ayara, First of Locthwain", "Legendary Creature — Elf Noble", "Whenever Ayara…");
        let q = |o: &str| partner_search(&conn, o).unwrap();
        assert_eq!(q("tymna").as_deref(), Some("(keyword:partner) legal:commander"));
        assert_eq!(q("pir").as_deref(), Some("(!\"Toothy, Imaginary Friend\") legal:commander"));
        assert_eq!(q("wilson").as_deref(), Some("((t:background t:enchantment)) legal:commander"));
        assert_eq!(q("bg").as_deref(), Some("(o:\"choose a background\") legal:commander"));
        assert_eq!(q("ayara"), None, "pairs with nothing");
        assert!(can_pair_cards(&conn, "wilson", "bg").unwrap());
        assert!(!can_pair_cards(&conn, "tymna", "bg").unwrap());
    }
}
