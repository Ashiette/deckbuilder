// Translations. `en.ts` holds every text of the interface (the source); `fr.ts` the same texts in
// French, with the same shape: a missing or extra text fails the type check. Texts that depend on a
// number or a name are functions. The language is the phone's unless chosen in Settings › Look;
// changing it reloads the app, so screens simply read `t` once.
import { invoke } from "@tauri-apps/api/core";
import { en, type Messages } from "./en";
import { fr } from "./fr";
import { setGroupLabels } from "$lib/grouping";
import { setTableText } from "$lib/table";
import { setPlaymatText } from "$lib/playmat";
import { HISTORY_TEXT } from "$lib/history";
import { frHistory, frPlaymat, frTable } from "./rules.fr";

export type Lang = "en" | "fr";
export type LangChoice = Lang | "system";

function stored(): LangChoice {
  try {
    const v = JSON.parse(localStorage.getItem("deckbuilder.lang") ?? '"system"');
    return v === "en" || v === "fr" ? v : "system";
  } catch {
    return "system";
  }
}

/** The choice in Settings (system = the phone's language). */
export const langChoice: LangChoice = stored();
const systemLang: Lang = typeof navigator !== "undefined" && navigator.language?.toLowerCase().startsWith("fr") ? "fr" : "en";
/** The language shown. */
export const lang: Lang = langChoice === "system" ? systemLang : langChoice;
/** Every text of the interface, in the language shown. */
export const t: Messages = lang === "fr" ? fr : en;
/** For dates and numbers (Intl, toLocaleString). */
export const locale = lang === "fr" ? "fr-FR" : "en-GB";

if (typeof document !== "undefined") document.documentElement.lang = lang;
// The Collection's group names (grouping.ts stays free of this module, for Node's tests), and the
// texts the game rules write (table.ts, playmat.ts, history.ts keep English for the same reason).
setGroupLabels(t.collection.groupLabels);
if (lang === "fr") {
  setTableText(frTable);
  setPlaymatText(frPlaymat);
  Object.assign(HISTORY_TEXT, frHistory);
}
// The Rust side writes its messages (errors, undo labels, advice) in the same language.
invoke("set_language", { lang }).catch(() => {});

/** Settings › Look › Language: remembered, then the app reloads in it. */
export function setLang(v: LangChoice) {
  try {
    localStorage.setItem("deckbuilder.lang", JSON.stringify(v));
  } catch {
    /* kept for this run only */
  }
  location.reload();
}

/** A number in the language shown, with exactly `digits` decimals (2,5 in French). */
export const num = (n: number, digits = 0) => n.toLocaleString(locale, { minimumFractionDigits: digits, maximumFractionDigits: digits });
