# Adding a language to Khonsu

Each language is one file in `src/lib/i18n/`, named after its code. `en.ts` is the source: every text
of the app is in it. `fr.ts` is a complete translation.

1. Copy `en.ts` to the new code, for example `de.ts` for German.
2. Replace the first and last lines of the copy, so that it reads:

   ```ts
   import type { Translation } from "./en";

   const de: Translation = {
     language: { name: "Deutsch", locale: "de-DE" },
     // … the texts …
   };

   export default de;
   ```

   `const s = …` near the top adds an "s" to English plurals: change it or remove it.
   Remove the types too, such as `(n: number)` → `(n)` and `as Record<string, string>`.
3. Translate the texts on the right of each `:`. Leave the names on the left as they are.
   - `${…}` in a text is filled in by the app: keep it, and move it wherever the sentence needs it.
   - In `engine`, the left side is the English text itself; `{n}`, `{name}`… are filled in the same way.
4. Run `npm run check` and `npm test`.

The language is then in Settings by itself, and used on phones set to it. A text left out shows in
English, so a language can be translated little by little. Once it is complete, `Messages` instead of
`Translation` makes the check fail when a text is missing (as `fr.ts` does).

Card names, types and rules texts are not in these files: they come from Scryfall, in English, and in
French when the app is in French.
