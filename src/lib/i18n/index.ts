// Translations: one file per language in this folder (`en.ts`, `fr.ts`…), found by itself. `en.ts` is
// the source and holds every text of the app: the interface, the game rules' texts and the Rust side's
// messages. What a language lacks shows in English. Texts that depend on a number or a name are
// functions. The language is the phone's unless chosen in Settings › Look; changing it reloads the
// app, so screens simply read `t` once. Adding a language: docs/TRANSLATING.md.
import { invoke } from "@tauri-apps/api/core";
import { en, type Messages, type Translation } from "./en";
import { setGroupLabels } from "$lib/grouping";
import { setTableText } from "$lib/table";
import { setPlaymatText } from "$lib/playmat";
import { HISTORY_TEXT } from "$lib/history";

const files = import.meta.glob<Translation>(["./*.ts", "!./index.ts"], { eager: true, import: "default" });
const LANGUAGES: Record<string, Translation> = Object.fromEntries(
  Object.entries(files).map(([path, m]) => [path.slice(2, -3), m]),
);

/** A language's code: its file's name ("en", "fr"…). */
export type Lang = string;
export type LangChoice = Lang | "system";
/** The languages offered: code and own name, English first. */
export const languages: [Lang, string][] = Object.entries(LANGUAGES)
  .map(([code, m]): [Lang, string] => [code, m.language?.name ?? code])
  .sort(([a, x], [b, y]) => Number(b === "en") - Number(a === "en") || x.localeCompare(y));

function stored(): LangChoice {
  try {
    const v = JSON.parse(localStorage.getItem("deckbuilder.lang") ?? '"system"');
    return typeof v === "string" && Object.hasOwn(LANGUAGES, v) ? v : "system";
  } catch {
    return "system";
  }
}

/** The phone's language: its exact code ("pt-BR"), else the language alone ("pt"), else English. */
function system(): Lang {
  const wanted = (typeof navigator !== "undefined" && navigator.language?.toLowerCase()) || "en";
  const codes = Object.keys(LANGUAGES);
  return codes.find((c) => c.toLowerCase() === wanted) ?? codes.find((c) => c.toLowerCase() === wanted.split("-")[0]) ?? "en";
}

/** `over` on top of `base`, group by group. */
function complete<T extends object>(base: T, over: Translation<T> | undefined): T {
  const out = { ...base } as Record<string, unknown>;
  for (const [k, v] of Object.entries(over ?? {})) {
    const b = out[k];
    const group = (x: unknown): x is object => typeof x === "object" && x !== null && !Array.isArray(x);
    if (v !== undefined) out[k] = group(b) && group(v) ? complete(b, v) : v;
  }
  return out as T;
}

/** The choice in Settings (system = the phone's language). */
export const langChoice: LangChoice = stored();
/** The language shown. */
export const lang: Lang = langChoice === "system" ? system() : langChoice;
/** Every text of the app, in the language shown. */
export const t: Messages = lang === "en" ? en : complete(en, LANGUAGES[lang]);
/** For dates and numbers (Intl, toLocaleString). */
export const locale = t.language.locale;

if (typeof document !== "undefined") document.documentElement.lang = lang;
// The Collection's group names and the texts the game rules write: those modules start in English and
// do not load this one, so that Node can test them.
setGroupLabels(t.collection.groupLabels);
setTableText(t.tableRules);
setPlaymatText(t.playmatRules);
Object.assign(HISTORY_TEXT, t.historyRules, { locale });
// The Rust side writes its messages (errors, undo labels, advice) in the same language.
invoke("set_language", { lang, texts: lang === "en" ? {} : t.engine }).catch(() => {});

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
