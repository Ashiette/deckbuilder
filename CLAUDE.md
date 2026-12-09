# Deckbuilder: notes for Claude

Warren's own Magic: The Gathering collection and Commander deck manager, replacing ManaBox.
Android first (his phone, Android 15; minimum Android 12 so colleagues can use it), Linux later.
Warren reviews and builds; Claude writes the code. Explain things in English, plainly.

## How we work (local)

- Claude Code runs on Warren's PC in `~/Projects/deckbuilder`, sandboxed by `.claude/settings.json`:
  writes only in the project (plus the cargo/gradle/npm caches), reads blocked in the rest of the home
  folder, network limited to package registries, Scryfall and EDHREC. Don't try to work around it;
  if something legitimately needs more access, say what and why, and let Warren change the settings.
- Build and test locally (`cargo test`, `npm run check`, a Gradle/Tauri build). GitHub Actions builds are
  kept for occasional use only.
- `scripts/android-release.sh` (signs and installs) and `adb` run outside the sandbox and always ask Warren first.
  `scripts/android-dev.sh` (live on the phone, signed with the same key) runs outside the sandbox without asking:
  Warren allowed it (`.claude/settings.local.json`). It runs until stopped, so start it in the background.
  Never read `.env` or `~/keys`.
- Commit with clear messages; never push. Warren reviews (`git log -p`) and pushes himself.
Warren uses `nano` as terminal editor, zsh, Arch Linux with Hyprland.

The full specification (decisions, data model, screens, build order) is the Claude Doc
"MTG Card Manager — Specification": https://claude.ai/artifact/7tvfZSJEPkowEnKJg9WpLj

## Stack

- Tauri 2. Rust backend in `src-tauri/`, SvelteKit (Svelte 5 runes, TypeScript) interface in `src/`.
- SQLite via `rusqlite` (bundled). Schema = numbered migrations in `src-tauri/src/db.rs` (`MIGRATIONS`);
  never edit a released migration, add a new one.
- Scryfall for card data and images (`src-tauri/src/scryfall/`). Rules: User-Agent set, `/cards/collection`
  in batches of 75, 500 ms between calls, retry on 429. Images come from `*.scryfall.io` (no rate limit)
  and are never cropped or altered.
- `reqwest` 0.12 with `rustls-tls` (ring): keep it, aws-lc does not cross-compile easily for Android.
- Images are cached in `<app data>/images/<size>/<id>.jpg` and served to the interface through the
  `img` URL scheme: `cardImage(id, size)` in `src/lib/api.ts`.
- Cargo feature `sync` (off by default): Warren's builds add `--features sync`; colleagues' builds leave it out.

## Layout

| Path | What |
| --- | --- |
| `src-tauri/src/commands.rs` | Every command the interface calls (also listed in `lib.rs`) |
| `src-tauri/src/db.rs` | Database, migrations, storing Scryfall cards |
| `src-tauri/src/import.rs` | ManaBox CSV / TXT parsers (pure, tested on Warren's files in `tests/fixtures/warren/`) |
| `src-tauri/src/library.rs` | Boxes, decks, copies, shared cards |
| `src-tauri/src/resolve.rs` | Matching imported lines to printings (database first, then Scryfall) |
| `src-tauri/src/collection.rs` | Collection screen data and card detail |
| `src-tauri/src/decks.rs` | Deck tiles, slot status (Here / Proxy / In a box / In another deck / Missing), moves |
| `src/lib/api.ts` | Typed wrappers around the commands |
| `src/lib/grouping.ts` | Colour group / type / rarity rules of the Collection screen |
| `.github/workflows/build.yml` | Android APK (Linux AppImage only when asked) |
| `.github/workflows/checks.yml` | Rust tests, including live Scryfall tests |

## Data model in one paragraph

`card` (one per oracle card) and `printing` (one per Scryfall printing) hold Scryfall data.
`location` is a storage box or a deck. `copy` = physical cards (or proxies) and where they are.
`deck_slot` = what a decklist asks for, independent of where the physical copy is; a slot without a copy
in its deck means the card is in another deck or missing. `reconciled` = shared cards Warren has sorted out.
Basic lands are not tracked in the collection, only in decks.

## Commands

```sh
npm install
npm run check                              # Svelte/TypeScript
cd src-tauri && cargo test                 # offline tests
cd src-tauri && cargo test -- --include-ignored   # + live Scryfall tests
scripts/android-dev.sh                     # live on the phone, signed with Warren's key (keeps data)
scripts/android-release.sh                 # signed APK, installed with adb
```

The repository uses SHA-256 commit IDs: `actions/checkout` does not support them, so workflows fetch with plain git.

## Progress

1. Skeleton and GitHub build: done
2. Scryfall layer, database, image cache: done
3. Import (binder CSV, deck TXT, shared cards): done
4. Collection tab: done
5. Decks tab, card detail with location tracking and moves: done
6. Stats, rule checks, mana-base advice, bracket estimate: next
   - Pending fix from phase 5 (asked by Warren): a "Remove from deck" button (deck view card actions and card
     detail). Not physically in the deck: delete the slot. A copy still there: ask which box it goes to, then
     delete the slot and move the copy in one step (proxies there are deleted), so no copy is left unlisted.
7. Sync with flavros (Warren's Raspberry Pi, over WireGuard)
8. Proxy list and token maker (A4 PDF, 63×88 mm, original images unaltered; Ratadrabik 2/2 black Zombie copies)
9. Search/filters, wishlist, notes, test hand
10. EDHREC (unofficial json.edhrec.com, read-only, cached 7 days) and Commander Spellbook
11. Visual style, decided with Warren
