//! Reading imports: ManaBox binder CSV files, and TXT decklists in MTG Arena format.
//! Pure parsing only: no database or network here, so it is easy to test.

use crate::i18n::tr;
use serde::Serialize;

/// One row of a ManaBox binder CSV.
#[derive(Debug, Clone, PartialEq)]
pub struct CsvRow {
    pub line: usize,
    pub name: String,
    pub scryfall_id: String,
    pub qty: i64,
    /// "normal", "foil" or "etched".
    pub finish: String,
    pub condition: Option<String>,
    pub lang: Option<String>,
    pub is_proxy: bool,
    pub purchase_price: Option<f64>,
    pub added_at: Option<String>,
}

#[derive(Debug, Default)]
pub struct CsvFile {
    pub rows: Vec<CsvRow>,
    /// Lines that could not be read, with the reason.
    pub errors: Vec<String>,
}

/// Reads a ManaBox binder CSV. Columns are found by name (any case); only
/// "Scryfall ID" and "Quantity" are required.
pub fn parse_csv(text: &str) -> Result<CsvFile, String> {
    let mut rdr = csv::ReaderBuilder::new().flexible(true).from_reader(text.as_bytes());
    let headers: Vec<String> = rdr
        .headers()
        .map_err(|e| format!("{}: {e}", tr("cannot read the header line", "ligne d'en-tête illisible")))?
        .iter()
        .map(|h| h.trim().trim_start_matches('\u{feff}').to_lowercase())
        .collect();
    let col = |name: &str| headers.iter().position(|h| h == name);
    let id_col = col("scryfall id").ok_or(tr("the file has no \"Scryfall ID\" column", "le fichier n'a pas de colonne « Scryfall ID »"))?;
    let qty_col = col("quantity").ok_or(tr("the file has no \"Quantity\" column", "le fichier n'a pas de colonne « Quantity »"))?;
    let (name_col, foil_col, cond_col, lang_col, proxy_col, price_col, added_col) = (
        col("name"),
        col("foil"),
        col("condition"),
        col("language"),
        col("proxy"),
        col("purchase price"),
        col("added"),
    );

    let mut out = CsvFile::default();
    for (i, rec) in rdr.records().enumerate() {
        let line = i + 2;
        let rec = match rec {
            Ok(r) => r,
            Err(e) => {
                out.errors.push(format!("{} {line}: {e}", tr("line", "ligne")));
                continue;
            }
        };
        let get = |c: Option<usize>| c.and_then(|c| rec.get(c)).map(str::trim).filter(|s| !s.is_empty());
        let name = get(name_col).unwrap_or("?").to_string();
        let Some(id) = get(Some(id_col)).map(str::to_lowercase) else {
            out.errors.push(format!("{} {line} ({name}): {}", tr("line", "ligne"), tr("no Scryfall ID", "pas de Scryfall ID")));
            continue;
        };
        let qty = match get(Some(qty_col)).and_then(|q| q.parse::<i64>().ok()) {
            Some(q) if q > 0 => q,
            _ => {
                out.errors.push(format!("{} {line} ({name}): {}", tr("line", "ligne"), tr("bad quantity", "quantité incorrecte")));
                continue;
            }
        };
        out.rows.push(CsvRow {
            line,
            name,
            scryfall_id: id,
            qty,
            finish: match get(foil_col).map(str::to_lowercase).as_deref() {
                Some("foil") | Some("true") => "foil".into(),
                Some("etched") => "etched".into(),
                _ => "normal".into(),
            },
            condition: get(cond_col).map(String::from),
            lang: get(lang_col).map(String::from),
            is_proxy: get(proxy_col).is_some_and(|p| p.eq_ignore_ascii_case("true")),
            purchase_price: get(price_col).and_then(|p| p.replace(',', ".").parse().ok()),
            added_at: get(added_col).map(String::from),
        });
    }
    Ok(out)
}

/// Which part of a deck a line belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Board {
    Commander,
    Main,
    Maybe,
}

impl Board {
    pub fn as_str(self) -> &'static str {
        match self {
            Board::Commander => "commander",
            Board::Main => "main",
            Board::Maybe => "maybe",
        }
    }
}

/// One card line of a decklist, e.g. `1 Gilgamesh, Master-at-Arms (PFIN) 139s *F*`.
#[derive(Debug, Clone, PartialEq)]
pub struct DeckLine {
    pub line: usize,
    pub qty: i64,
    pub name: String,
    pub set: Option<String>,
    pub collector_number: Option<String>,
    pub finish: String,
    pub board: Board,
}

#[derive(Debug, Default)]
pub struct DeckFile {
    pub lines: Vec<DeckLine>,
    pub errors: Vec<String>,
    /// The deck's name, when the list gives one (MTG Arena's "About" block: "Name My deck").
    pub name: Option<String>,
}

/// One line made plain: tabs and runs of spaces become one space, curly quotes straight ones,
/// "Æ" the "Ae" Scryfall now uses ("Æther Vial" → "Aether Vial").
fn tidy(raw: &str) -> String {
    let s: String = raw
        .trim_start_matches('\u{feff}')
        .chars()
        .map(|c| match c {
            '\t' | '\u{a0}' => ' ',
            '\u{2018}' | '\u{2019}' | '\u{2032}' => '\'',
            '\u{201c}' | '\u{201d}' => '"',
            c => c,
        })
        .collect::<String>()
        .replace('Æ', "Ae")
        .replace('æ', "ae");
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Reads a TXT decklist (MTG Arena format, as ManaBox, EDHREC, Moxfield export it). Section lines start with `//`
/// (`// COMMANDER`, `// SIDEBOARD`, ...); a blank line ends the commander section; other lines are `qty name [(SET) number] [*F*]`.
pub fn parse_deck(text: &str) -> DeckFile {
    let mut out = DeckFile::default();
    let mut board = Board::Main;
    let mut about = false;
    for (i, raw) in text.lines().enumerate() {
        let line = i + 1;
        let tidied = tidy(raw);
        let mut l = tidied.as_str();
        if l.is_empty() {
            // ManaBox ends the commander section with a blank line, without a "// MAIN" header.
            if board == Board::Commander {
                board = Board::Main;
            }
            about = false;
            continue;
        }
        if l.starts_with('#') {
            continue;
        }
        // MTG Arena: "About" then "Name <deck name>", before the cards.
        if l.eq_ignore_ascii_case("about") {
            about = true;
            continue;
        }
        if about && plain_heading(l).is_none() {
            if let Some(name) = l.strip_prefix("Name ").map(str::trim).filter(|n| !n.is_empty()) {
                out.name = Some(name.to_string());
            }
            continue;
        }
        about = false;
        // MTGO: "SB: 1 Opt" is a sideboard card.
        let mut line_board = None;
        if let Some(rest) = l.strip_prefix("SB:") {
            l = rest.trim_start();
            line_board = Some(Board::Maybe);
        }
        let heading = l.strip_prefix("//").map(str::to_string).or_else(|| plain_heading(l));
        if let Some(section) = heading {
            let s = section.trim().to_lowercase();
            board = if s.starts_with("commander") {
                Board::Commander
            } else if ["sideboard", "maybe", "considering", "tokens"].iter().any(|w| s.starts_with(w)) {
                Board::Maybe
            } else {
                Board::Main
            };
            continue;
        }
        match parse_deck_line(l) {
            Some((qty, name, set, num, finish, marked)) => out.lines.push(DeckLine {
                line,
                qty,
                name,
                set,
                collector_number: num,
                finish,
                board: line_board.or(marked).unwrap_or(board),
            }),
            None => out.errors.push(format!("{} {line}: \"{l}\" {}", tr("line", "ligne"), tr("not understood", "non comprise"))),
        }
    }
    out
}

/// A heading without "//", as in plain-text exports (EDHREC, Moxfield, Archidekt):
/// "Commander", "Creatures (25)", "Sideboard:", "Lands - 36".
fn plain_heading(l: &str) -> Option<String> {
    if l.starts_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    let word: String = l.chars().take_while(|c| c.is_alphabetic() || *c == ' ').collect();
    let rest = l[word.len()..].trim();
    let word = word.trim().to_lowercase();
    const HEADINGS: &[&str] = &[
        "commander", "commanders", "deck", "main", "mainboard", "main deck", "sideboard", "maybe", "maybeboard",
        "considering", "tokens", "creature", "creatures", "instant", "instants", "sorcery", "sorceries",
        "artifact", "artifacts", "enchantment", "enchantments", "planeswalker", "planeswalkers", "land", "lands",
        "battle", "battles", "other", "companion",
    ];
    let tail_ok = rest.is_empty()
        || rest == ":"
        || rest.trim_start_matches(['(', '-', ':', ' ']).trim_end_matches(')').chars().all(|c| c.is_ascii_digit());
    (HEADINGS.contains(&word.as_str()) && tail_ok).then_some(word)
}

/// Quantity, name, set, collector number, finish, and the board the line itself names
/// (Archidekt's "[Commander]" category, TappedOut's "*CMDR*").
type ParsedLine = (i64, String, Option<String>, Option<String>, String, Option<Board>);

/// Removes every "^…^" part (Archidekt's labels, e.g. "^Have,#37d67a^").
fn strip_labels(s: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for c in s.chars() {
        if c == '^' {
            inside = !inside;
        } else if !inside {
            out.push(c);
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn parse_deck_line(l: &str) -> Option<ParsedLine> {
    // Quantity: "1 ", "1x " or nothing (then 1).
    let digits: String = l.chars().take_while(|c| c.is_ascii_digit()).collect();
    let (qty, mut rest) = if digits.is_empty() {
        (1, l)
    } else {
        let after = &l[digits.len()..];
        let after = after.strip_prefix(['x', 'X']).unwrap_or(after);
        if !after.starts_with(char::is_whitespace) {
            return None;
        }
        (digits.parse().ok()?, after.trim_start())
    };
    let unlabelled = strip_labels(rest);
    rest = unlabelled.as_str();

    // Archidekt's categories at the end: "[Ramp]", "[Commander{top}]", "[Maybeboard{noDeck}]".
    let mut marked = None;
    if rest.ends_with(']') {
        if let Some(open) = rest.rfind(" [") {
            let cats = rest[open + 2..rest.len() - 1].to_lowercase();
            if cats.contains("commander") {
                marked = Some(Board::Commander);
            } else if ["maybeboard", "sideboard", "considering"].iter().any(|w| cats.contains(w)) {
                marked = Some(Board::Maybe);
            }
            rest = rest[..open].trim_end();
        }
    }

    // Markers at the end, in any order: *F* (foil), *E* (etched), *CMDR* (TappedOut's commander).
    let mut finish = "normal".to_string();
    loop {
        if let Some(r) = rest.strip_suffix("*CMDR*") {
            rest = r.trim_end();
            marked = Some(Board::Commander);
        } else if let Some(r) = rest.strip_suffix("*F*") {
            rest = r.trim_end();
            finish = "foil".into();
        } else if let Some(r) = rest.strip_suffix("*E*") {
            rest = r.trim_end();
            finish = "etched".into();
        } else {
            break;
        }
    }

    // Set and collector number: "... (SET) 123".
    let (mut name, mut set, mut num) = (rest.to_string(), None, None);
    if let Some(open) = rest.rfind(" (") {
        let tail = &rest[open + 2..];
        if let Some(close) = tail.find(") ") {
            let code = &tail[..close];
            let number = tail[close + 2..].trim();
            if !code.is_empty()
                && code.chars().all(|c| c.is_ascii_alphanumeric())
                && !number.is_empty()
                && !number.contains(' ')
            {
                name = rest[..open].trim().to_string();
                set = Some(code.to_uppercase());
                num = Some(number.to_string());
            }
        }
    }
    if name.is_empty() || qty <= 0 {
        return None;
    }
    Some((qty, name, set, num, finish, marked))
}

/// A file name without folder or extension, used as the box or deck name.
pub fn name_from_file(file: &str) -> String {
    let base = file.rsplit(['/', '\\']).next().unwrap_or(file);
    base.rsplit_once('.').map(|(b, _)| b).unwrap_or(base).trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::Board::{self, *};

    fn boards(text: &str) -> Vec<(String, i64, Option<String>, Option<String>, String, Board)> {
        let d = super::parse_deck(text);
        assert!(d.errors.is_empty(), "{:?}", d.errors);
        d.lines.into_iter().map(|l| (l.name, l.qty, l.set, l.collector_number, l.finish, l.board)).collect()
    }
    fn line(name: &str, qty: i64, set: Option<&str>, num: Option<&str>, finish: &str, board: Board) -> (String, i64, Option<String>, Option<String>, String, Board) {
        (name.into(), qty, set.map(Into::into), num.map(Into::into), finish.into(), board)
    }

    #[test]
    fn mtg_arena_export() {
        let text = "About\nName Atraxa Superfriends\n\nCommander\n1 Atraxa, Praetors' Voice (2X2) 190\n\nDeck\n1 Sol Ring (CMM) 400\n1 Delver of Secrets (MID) 47\n\nSideboard\n1 Opt (XLN) 65\n";
        let d = super::parse_deck(text);
        assert_eq!(d.name.as_deref(), Some("Atraxa Superfriends"));
        assert_eq!(
            boards(text),
            [
                line("Atraxa, Praetors' Voice", 1, Some("2X2"), Some("190"), "normal", Commander),
                line("Sol Ring", 1, Some("CMM"), Some("400"), "normal", Main),
                line("Delver of Secrets", 1, Some("MID"), Some("47"), "normal", Main),
                line("Opt", 1, Some("XLN"), Some("65"), "normal", Maybe),
            ]
        );
    }

    #[test]
    fn archidekt_export() {
        let text = "1x Atraxa, Praetors' Voice (2x2) 190 [Commander{top}]\n1x Sol Ring (cmm) 400 *F* [Ramp] ^Have,#37d67a^\n2x Island (unf) 236 [Land]\n1x Opt (xln) 65 [Maybeboard{noDeck}{noPrice},Draw]\n";
        assert_eq!(
            boards(text),
            [
                line("Atraxa, Praetors' Voice", 1, Some("2X2"), Some("190"), "normal", Commander),
                line("Sol Ring", 1, Some("CMM"), Some("400"), "foil", Main),
                line("Island", 2, Some("UNF"), Some("236"), "normal", Main),
                line("Opt", 1, Some("XLN"), Some("65"), "normal", Maybe),
            ]
        );
    }

    #[test]
    fn other_sites_and_messy_text() {
        // TappedOut's commander marker, MTGO's sideboard prefix, Moxfield's etched marker, tabs,
        // curly apostrophes, "Æ" and stray spaces.
        let text = "1x Atraxa, Praetors\u{2019} Voice *CMDR*\n1\tÆther Vial\n1  Sol Ring (CMM) 400 *E*\nSB: 1 Opt\n1 Sakura-Tribe Elder *F* *CMDR*\n";
        assert_eq!(
            boards(text),
            [
                line("Atraxa, Praetors' Voice", 1, None, None, "normal", Commander),
                line("Aether Vial", 1, None, None, "normal", Main),
                line("Sol Ring", 1, Some("CMM"), Some("400"), "etched", Main),
                line("Opt", 1, None, None, "normal", Maybe),
                line("Sakura-Tribe Elder", 1, None, None, "foil", Commander),
            ]
        );
    }

    #[test]
    fn plain_text_headings() {
        let d = super::parse_deck(
            "Commander\n1 Atraxa, Praetors' Voice\n\nCreatures (2)\n1 Llanowar Elves\n1x Birds of Paradise\nLands - 1\n1 Forest\n# comment\nSideboard:\n1 Opt\n",
        );
        assert!(d.errors.is_empty(), "{:?}", d.errors);
        let boards: Vec<_> = d.lines.iter().map(|l| (l.name.as_str(), l.board)).collect();
        use super::Board::*;
        assert_eq!(
            boards,
            [
                ("Atraxa, Praetors' Voice", Commander),
                ("Llanowar Elves", Main),
                ("Birds of Paradise", Main),
                ("Forest", Main),
                ("Opt", Maybe)
            ]
        );
    }

    use super::*;

    #[test]
    fn warren_red_binder() {
        let f = parse_csv(include_str!("../tests/fixtures/warren/Red.csv")).unwrap();
        assert!(f.errors.is_empty(), "{:?}", f.errors);
        assert_eq!(f.rows.len(), 189);
        assert_eq!(f.rows.iter().map(|r| r.qty).sum::<i64>(), 231);
        let gil = f.rows.iter().find(|r| r.name.starts_with("Gilgamesh")).unwrap();
        assert_eq!(gil.finish, "foil");
        assert_eq!(gil.scryfall_id, "86f7e3b4-959c-4820-9a7b-e5d178d42931");
        assert_eq!(gil.purchase_price, Some(9.63));
        assert_eq!(gil.lang.as_deref(), Some("en"));
        assert!(!gil.is_proxy);
        let assailant = f.rows.iter().find(|r| r.name == "Goblin Assailant").unwrap();
        assert_eq!(assailant.qty, 4);
    }

    #[test]
    fn csv_needs_its_key_columns() {
        assert!(parse_csv("Name,Quantity\nShock,1\n").is_err());
        let f = parse_csv("Quantity,Scryfall ID\n0,abc\nx,def\n2,GHI\n").unwrap();
        assert_eq!(f.rows.len(), 1);
        assert_eq!(f.rows[0].scryfall_id, "ghi");
        assert_eq!(f.errors.len(), 2);
    }

    #[test]
    fn warren_red_as_text() {
        let d = parse_deck(include_str!("../tests/fixtures/warren/Red.txt"));
        assert!(d.errors.is_empty(), "{:?}", d.errors);
        assert_eq!(d.lines.len(), 189);
        assert_eq!(d.lines.iter().map(|l| l.qty).sum::<i64>(), 231);
        let gil = &d.lines[7];
        assert_eq!(gil.name, "Gilgamesh, Master-at-Arms");
        assert_eq!(gil.set.as_deref(), Some("PFIN"));
        assert_eq!(gil.collector_number.as_deref(), Some("139s"));
        assert_eq!(gil.finish, "foil");
        let dfc = d.lines.iter().find(|l| l.name.starts_with("Sidequest")).unwrap();
        assert_eq!(dfc.name, "Sidequest: Play Blitzball // World Champion, Celestial Weapon");
        assert_eq!(dfc.set.as_deref(), Some("FIN"));
    }

    #[test]
    fn warren_ratadrabik_deck() {
        let d = parse_deck(include_str!("../tests/fixtures/warren/Ratadrabik.txt"));
        assert!(d.errors.is_empty(), "{:?}", d.errors);
        assert_eq!(d.lines.iter().map(|l| l.qty).sum::<i64>(), 100);
        let commanders: Vec<_> = d.lines.iter().filter(|l| l.board == Board::Commander).collect();
        assert_eq!(commanders.len(), 1);
        assert_eq!(commanders[0].name, "Ratadrabik of Urborg");
        let plains = d.lines.iter().find(|l| l.name == "Plains").unwrap();
        assert_eq!((plains.qty, plains.board, plains.set.clone()), (13, Board::Main, None));
    }

    #[test]
    fn other_line_shapes() {
        let d = parse_deck("1x Sol Ring\nArcane Signet\n2 Shock (M19) 156 *E*\nnonsense line 3\n");
        assert_eq!(d.lines[0].qty, 1);
        assert_eq!(d.lines[0].name, "Sol Ring");
        assert_eq!(d.lines[1].name, "Arcane Signet");
        assert_eq!(d.lines[2].finish, "etched");
        // Without a leading number, the whole text is taken as a name (Scryfall will reject it).
        assert_eq!(d.lines[3].name, "nonsense line 3");
    }

    #[test]
    fn file_names() {
        assert_eq!(name_from_file("/storage/emulated/0/Download/Red.csv"), "Red");
        assert_eq!(name_from_file("Ratadrabik of Urborg.txt"), "Ratadrabik of Urborg");
    }
}
