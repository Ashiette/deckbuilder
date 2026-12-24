//! The language of the messages written here (errors, undo labels, advice). The code holds the
//! English text; the interface sends the chosen language's texts at startup (`set_language`), taken
//! from the `engine` part of its file (`src/lib/i18n/fr.ts`…). A text without a translation stays
//! in English. `src/lib/i18n.test.ts` checks that every text used here is listed in `en.ts`.

use std::collections::HashMap;
use std::fmt::Display;
use std::sync::RwLock;

struct Language {
    code: String,
    /// English text → its translation.
    texts: HashMap<String, &'static str>,
}

static LANGUAGE: RwLock<Option<Language>> = RwLock::new(None);

pub fn set(code: &str, texts: HashMap<String, String>) {
    // Kept until the app closes: set once at startup, and again only when the language changes.
    let texts = texts.into_iter().map(|(en, x)| (en, &*x.leak())).collect();
    *LANGUAGE.write().unwrap_or_else(|e| e.into_inner()) = Some(Language { code: code.into(), texts });
}

/// The cards themselves are shown in French then (names and texts from Scryfall, `french.rs`).
pub fn french() -> bool {
    LANGUAGE.read().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|l| l.code == "fr")
}

/// The text in the language chosen. Always called with the English text itself (not a variable), so
/// that the check finds it.
pub fn tr(en: &'static str) -> &'static str {
    LANGUAGE.read().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|l| l.texts.get(en).copied()).unwrap_or(en)
}

/// A text with values in it: `trf("{n} cards added to {name}", &[("n", &n), ("name", &deck)])`.
pub fn trf(en: &'static str, values: &[(&str, &dyn Display)]) -> String {
    fill(tr(en), values)
}

/// Read once from left to right, so a "{…}" inside a value is left alone.
fn fill(text: &str, values: &[(&str, &dyn Display)]) -> String {
    let mut out = String::with_capacity(text.len() + 24);
    let mut rest = text;
    while let Some(i) = rest.find('{') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let value = rest.find('}').and_then(|j| values.iter().find(|(k, _)| *k == &rest[1..j]).map(|(_, v)| (j, v)));
        match value {
            Some((j, v)) => {
                out.push_str(&v.to_string());
                rest = &rest[j + 1..];
            }
            None => {
                out.push('{');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_go_where_the_translation_puts_them() {
        assert_eq!(fill("{new} remplace {old}.", &[("old", &"A {new}"), ("new", &2)]), "2 remplace A {new}.");
        assert_eq!(fill("{unknown} {n", &[("n", &1)]), "{unknown} {n");
        assert_eq!(fill("{n} cards", &[("n", &3)]), "3 cards");
    }
}
