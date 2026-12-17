//! The language of the messages written here (errors, undo labels, advice), set by the interface
//! at startup (`set_language`). English unless it says French.

use std::sync::atomic::{AtomicBool, Ordering};

static FRENCH: AtomicBool = AtomicBool::new(false);

pub fn set(lang: &str) {
    FRENCH.store(lang == "fr", Ordering::Relaxed);
}

pub fn french() -> bool {
    FRENCH.load(Ordering::Relaxed)
}

/// The English or the French text, by the language chosen.
pub fn tr<'a>(en: &'a str, fr: &'a str) -> &'a str {
    if french() { fr } else { en }
}
