//! The mana a card gives, read from its (English) rules text: mana rocks, mana creatures, spells that put lands
//! onto the battlefield, Treasures, rituals, lands worth two. For Recon's odds of casting the commander
//! (src/lib/recon.ts deals the hands). What depends on the game (opponents, other cards, "for each…") counts for
//! the least it gives, or not at all: the odds must not promise more than the deck does.
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Gives {
    /// "source": every turn; "once": kept until it is needed (Lotus Petal, a Treasure); "ritual": only as it is
    /// cast; "lands": lands onto the battlefield.
    pub kind: &'static str,
    /// Mana, or lands.
    pub n: i64,
    /// Its colours among the deck's (W, U, B, R, G); empty: colourless only.
    pub mana: String,
    /// Paid on top of the card's own cost before it gives anything (Wayfarer's Bauble).
    pub extra: i64,
    /// Not before the next turn: a creature, or something that comes in tapped.
    pub wait: bool,
    /// Lands that go to the hand as well (Cultivate).
    pub hand: i64,
}

const TYPES: [(&str, char); 5] = [("Plains", 'W'), ("Island", 'U'), ("Swamp", 'B'), ("Mountain", 'R'), ("Forest", 'G')];

/// Colours of the lands a text goes to find: the basic land types it names, or every colour of the deck for "a basic land".
pub fn fetched(text: &str, identity: &str) -> String {
    let out: String = TYPES.iter().filter(|(ty, _)| text.contains(ty)).map(|(_, c)| *c).collect();
    if out.is_empty() && text.contains("land card") { identity.to_string() } else { out }
}

/// The text without reminders "(…)" and abilities given to other cards "\"…\"".
fn plain(text: &str) -> String {
    let (mut out, mut depth, mut quoted) = (String::new(), 0, false);
    for c in text.chars() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            '"' => quoted = !quoted,
            _ if depth == 0 && !quoted => out.push(c),
            _ => {}
        }
    }
    out
}

fn number(word: &str) -> Option<i64> {
    ["a", "one", "two", "three", "four", "five", "six", "seven"].iter().position(|w| *w == word).map(|i| (i as i64).max(1))
}

/// What the symbols of a cost add up to ("{2}{G}" = 3); None when it holds an X or a tap symbol.
fn total(cost: &str) -> Option<i64> {
    let mut n = 0;
    for s in cost.split('{').skip(1) {
        let s = s.split('}').next()?;
        n += match s {
            "X" | "T" | "Q" => return None,
            _ => s.parse().unwrap_or(1),
        };
    }
    Some(n)
}

/// How much "Add …" adds: "{C}{C}" 2, "{W} or {B}" 1, "three mana of any one color" 3, "{G} for each Elf" 1.
fn added(what: &str) -> Option<i64> {
    let what = what.split('.').next()?.trim();
    // Only what other cards on the table could make, or X.
    if what.contains(" among ") || what.contains(" X ") || what.starts_with("X ") {
        return None;
    }
    let n = if let Some(rest) = what.strip_prefix("an additional ") {
        return added(rest);
    } else if what.starts_with('{') {
        let run: String = what.split(|c: char| c == ' ' || c == ',').next()?.into();
        total(&run)?
    } else {
        number(what.split(' ').next()?).filter(|_| what.contains("mana"))?
    };
    Some(if what.contains("for each") || what.contains("equal to") { 1 } else { n })
}

enum Cost {
    /// Paid each time.
    Again(i64),
    /// The card is sacrificed.
    Gone(i64, bool),
}
/// The cost of an activated ability, when the card pays it alone.
fn paid(cost: &str, name: &str) -> Option<Cost> {
    let (mut mana, mut taps, mut gone) = (0, false, false);
    let first = name.split([',', ' ']).next().unwrap_or(name);
    for part in cost.split(", ") {
        let part = part.trim();
        if part == "{T}" {
            taps = true;
        } else if part.starts_with('{') {
            mana += total(part)?;
        } else if part.starts_with("Pay ") && part.ends_with("life") {
        } else if part.starts_with("Sacrifice this ") || part.strip_prefix("Sacrifice ").is_some_and(|x| x.starts_with(first)) {
            gone = true;
        } else {
            return None;
        }
    }
    if gone { Some(Cost::Gone(mana, taps)) } else if taps { Some(Cost::Again(mana)) } else { None }
}

/// "Search your library for up to two basic land cards, … onto the battlefield tapped": lands put into play, in hand, tapped.
fn search(line: &str) -> Option<(i64, i64, bool)> {
    let after = line.split("earch your library for ").nth(1)?;
    let (what, then) = after.split_once(" card")?;
    if !(what.contains("land") || TYPES.iter().any(|(t, _)| what.contains(t))) || !then.contains("onto the battlefield") || what.contains('X') {
        return None;
    }
    let words = what.strip_prefix("up to ").unwrap_or(what);
    let found = number(words.split(' ').next()?).unwrap_or(1);
    let split = ["put one onto", "put one of them onto", "puts one onto"].iter().any(|s| then.contains(s));
    let n = if split { 1 } else { found };
    Some((n, if split && then.contains("into your hand") { found - 1 } else { 0 }, then.contains("battlefield tapped")))
}

pub fn gives(name: &str, type_line: &str, text: &str, produced: &str, identity: &str) -> Option<Gives> {
    let front = type_line.split(" // ").next().unwrap_or("");
    let (land, creature, spell) = (front.contains("Land"), front.contains("Creature"), front.contains("Instant") || front.contains("Sorcery"));
    let text = plain(text);
    let ours = |s: &str| -> String { identity.chars().filter(|c| s.contains(*c)).collect() };
    let lower = text.to_lowercase();
    // Paid with creatures or artifacts one may not have.
    if spell && lower.contains("additional cost to cast this spell, sacrifice a") && !lower.contains("spell, sacrifice a land") {
        return None;
    }
    let make = |kind, n, mana, extra, wait| Gives { kind, n, mana, extra, wait, hand: 0 };
    let tapped = text.lines().any(|l| (l.starts_with("This ") || l.starts_with(name)) && l.trim_end().ends_with("enters tapped."));
    let kicked = if text.contains("Multikicker {2}") { 2 } else { 0 };
    // Better: more each turn; then what lasts.
    let mut best: Option<Gives> = None;
    let mut keep = |g: Gives| {
        let worth = |g: &Gives| (g.n * if g.kind == "source" { 2 } else { 1 }, -g.extra);
        if g.n > 0 && best.as_ref().is_none_or(|b| worth(&g) > worth(b)) {
            best = Some(g);
        }
    };
    let price = if lower.contains("sacrifice two lands") { 2 } else if lower.contains("sacrifice a land") { 1 } else { 0 };
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with("Max speed") {
            continue;
        }
        // A mode or an ability word before the ability itself.
        let line = line.split_once(" — ").map_or(line, |(_, l)| l).trim_start_matches("• ");
        let picky = line.contains("Spend this mana only") && !["commander", "legendary", "cast creature spell", "cast a creature spell"].iter().any(|w| line.contains(w));
        if picky || line.contains("Activate only if") || line.contains("if an opponent") {
            continue;
        }
        // Lands from the library.
        if !land {
            if let Some((n, hand, slow)) = search(line) {
                let n = n - price;
                let how = if spell {
                    Some((0, false))
                } else if line.starts_with("When ") && line.contains(" enters") && !line.contains("dies, ") {
                    Some((0, false))
                } else {
                    match line.split_once(": ").and_then(|(c, _)| paid(c, name)) {
                        Some(Cost::Gone(m, taps)) => Some((m, taps && creature)),
                        _ => None,
                    }
                };
                if let (Some((extra, late)), true) = (how, n > 0) {
                    keep(Gives { hand, ..make("lands", n, ours(&fetched(line, identity)), extra, slow || late) });
                }
                continue;
            }
        }
        // Treasures as it comes.
        let arrives = spell || (line.starts_with("When ") && line.contains(" enters"));
        if arrives && !line.contains("for each") && !line.contains("Whenever") {
            // "create two tapped Treasure tokens"; not "its controller creates".
            let treasures = line.split_once(" Treasure token").and_then(|(b, _)| b.rsplit_once("reate ")).and_then(|(_, n)| number(n.trim_end_matches(" tapped")));
            if let Some(n) = treasures {
                keep(make("once", n, identity.into(), 0, line.contains("tapped Treasure")));
                continue;
            }
        }
        // Bloom Tender: its own colour at least.
        if line.starts_with("{T}: For each color among permanents you control, add one mana") {
            keep(make("source", 1, ours("G"), 0, creature));
            continue;
        }
        let Some((before, what)) = line.split_once("Add ").or_else(|| line.split_once("adds ")) else { continue };
        let Some(n) = added(what) else { continue };
        // Fellwar Stone: its colours hang on the opponents' lands.
        let produced = if what.contains("could produce") { "" } else { produced };
        if spell {
            // The first amount only: more is for a condition (threshold…).
            if before.is_empty() || before.ends_with(". ") {
                keep(make("ritual", n, ours(produced), 0, false));
                break;
            }
        } else if front.contains("Aura") && before.contains("nchanted land is tapped") || before.contains("nchanted Forest is tapped") {
            keep(make("source", n, ours(produced), 0, false));
        } else if let Some(cost) = before.trim_end().strip_suffix(':') {
            match paid(cost, name) {
                // Mana Vault, Grim Monolith: once, unless one pays for it.
                Some(Cost::Again(m)) if text.contains("doesn't untap during your untap step") => keep(make("once", n - m, ours(produced), 0, creature || tapped)),
                Some(Cost::Again(m)) => keep(make("source", n - m, ours(produced), kicked, (creature || tapped) && !text.contains("Haste"))),
                Some(Cost::Gone(m, taps)) if !land => keep(make("once", n - m, ours(produced), 0, (creature && taps) || tapped)),
                _ => {}
            }
        }
    }
    // A land gives one mana anyway: only those worth more are worth saying.
    best.filter(|g| !land || (g.kind == "source" && g.n > 1 && !text.contains("return a")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mana_of_well_known_cards() {
        let tell = |name: &str, ty: &str, text: &str, produced: &str| {
            gives(name, ty, text, produced, "WB").map(|g| format!("{} {}{}{}{}{}", g.kind, g.n, g.mana, if g.wait { " wait" } else { "" }, if g.extra > 0 { " paid" } else { "" }, if g.hand > 0 { " hand" } else { "" })).unwrap_or_default()
        };
        assert_eq!(tell("Sol Ring", "Artifact", "{T}: Add {C}{C}.", "C"), "source 2");
        assert_eq!(tell("Orzhov Signet", "Artifact", "{1}, {T}: Add {W}{B}.", "BW"), "source 1WB");
        assert_eq!(tell("Fellwar Stone", "Artifact", "{T}: Add one mana of any color that a land an opponent controls could produce.", "BGRUW"), "source 1");
        assert_eq!(tell("Birds of Paradise", "Creature — Bird", "Flying\n{T}: Add one mana of any color.", "BGRUW"), "source 1WB wait");
        assert_eq!(tell("Lotus Petal", "Artifact", "{T}, Sacrifice this artifact: Add one mana of any color.", "BGRUW"), "once 1WB");
        assert_eq!(tell("Dark Ritual", "Instant", "Add {B}{B}{B}.", "B"), "ritual 3B");
        assert_eq!(tell("Wayfarer's Bauble", "Artifact", "{2}, {T}, Sacrifice this artifact: Search your library for a basic land card, put that card onto the battlefield tapped, then shuffle.", ""), "lands 1WB wait paid");
        assert_eq!(tell("Cultivate", "Sorcery", "Search your library for up to two basic land cards, reveal those cards, put one onto the battlefield tapped and the other into your hand, then shuffle.", ""), "lands 1WB wait hand");
        assert_eq!(tell("Roiling Regrowth", "Instant", "Sacrifice a land. Search your library for up to two basic land cards, put them onto the battlefield tapped, then shuffle.", ""), "lands 1WB wait");
        assert_eq!(tell("Ancient Tomb", "Land", "{T}: Add {C}{C}. This land deals 2 damage to you.", "C"), "source 2");
        // Not one's own, not for sure, or not mana.
        assert_eq!(tell("Path to Exile", "Instant", "Exile target creature. Its controller may search their library for a basic land card, put that card onto the battlefield tapped, then shuffle.", ""), "");
        assert_eq!(tell("An Offer You Can't Refuse", "Instant", "Counter target noncreature spell. Its controller creates two Treasure tokens.", "BGRUW"), "");
        assert_eq!(tell("Smothering Tithe", "Enchantment", "Whenever an opponent draws a card, that player may pay {2}. If the player doesn't, you create a Treasure token.", "BGRUW"), "");
        assert_eq!(tell("Ashnod's Altar", "Artifact", "Sacrifice a creature: Add {C}{C}.", "C"), "");
        assert_eq!(tell("Plains", "Basic Land — Plains", "({T}: Add {W}.)", "W"), "");
    }

    #[test]
    #[ignore = "a listing to read"]
    fn listing() {
        let all: Vec<serde_json::Value> = serde_json::from_str(&std::fs::read_to_string(std::env::var("MANA").unwrap()).unwrap()).unwrap();
        for c in all {
            let s = |k: &str| c[k].as_str().unwrap_or("").to_string();
            let g = gives(&s("name"), &s("type_line"), &s("text"), &s("produced"), "WUBRG");
            let land = s("type_line").contains("Land");
            if land && g.is_none() { continue; }
            let tell = g.map_or("-".into(), |g| format!("{}{}{}{}{} {}", g.kind, g.n, if g.wait { " wait" } else { "" }, if g.extra > 0 { format!(" +{}", g.extra) } else { String::new() }, if g.hand > 0 { " hand" } else { "" }, g.mana));
            println!("@{tell} | {} | {}", s("name"), s("text").replace('\n', " / ").chars().take(if tell == "-" { 210 } else { 0 }).collect::<String>());
        }
    }
}
