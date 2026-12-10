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
- Files are saved through the system save dialog (`chooseSavePath` in `api.ts`, then a Rust command
  writes to the chosen path or Android content:// address with `tauri-plugin-fs`).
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
| `src-tauri/src/stats.rs` | Deck stats, mana-base advice, Commander rule checks, bracket estimate |
| `src-tauri/src/tags.rs` | Scryfall lists kept offline, refreshed weekly: commanders, mass land denial, extra turns |
| `src-tauri/src/proxies.rs` | Proxy list, Ratadrabik Zombie copies, copy tokens, language fallback, the print sheet |
| `src-tauri/src/wishlist.rs` | Wishlist (card or pinned printing, Cardmarket links and text export; never calls Cardmarket) |
| `src-tauri/src/web.rs` | EDHREC (json.edhrec.com, 7 days) and Commander Spellbook (find-my-combos, 1 day), cached in `web_cache` |
| `src-tauri/src/advice.rs` | EDHREC suggestions matched against the collection, role tally, deck combos |
| `src-tauri/src/pdf.rs` | Hand-written A4 PDF: 3×3 cards at 63×88 mm, cut marks, the token frame |
| `src-tauri/src/sync_db.rs` | Records as sync/backup data (permanent `uid`s), applying received ones, JSON backup, TXT decklists |
| `src-tauri/src/sync_client.rs` | Talking to flavros (`--features sync` only) |
| `sync-core/` | Sync wire format and conflict rules, shared by the app and the server |
| `server/` | `deckbuilder-server` for flavros (axum, systemd unit); set-up in `docs/SYNC.md` |
| `src/lib/api.ts` | Typed wrappers around the commands |
| `src/lib/grouping.ts` | Colour group / type / rarity rules of the Collection screen |
| `src/lib/playmat.ts` | Playmat game rules (zones, mulligan 7, 7, 6, 5…, tokens), separate from `PlaymatView.svelte` |
| `src/lib/markdown.ts` | Small Markdown renderer for deck notes (escapes everything first) |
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
scripts/test-sync.sh                       # app sync code against a local server
scripts/build-server.sh                    # server for flavros (aarch64, static)
```

Sync: migration 5 adds `uid` to location/copy/deck_slot, `change_log` (filled by triggers while
`sync_state.tracking` is on and `applying` is off) and `sync_conflict`. Any new synced column must be
added to `sync_db::record` and `apply_one`.

The repository uses SHA-256 commit IDs: `actions/checkout` does not support them, so workflows fetch with plain git.

## Progress

1. Skeleton and GitHub build: done
2. Scryfall layer, database, image cache: done
3. Import (binder CSV, deck TXT, shared cards): done
4. Collection tab: done
5. Decks tab, card detail with location tracking and moves: done
6. Stats, rule checks, mana-base advice, bracket estimate: done (two-card combos wait for phase 10)
7. Sync with flavros (Warren's Raspberry Pi, over WireGuard), JSON backup, TXT decklists: done (flavros set-up: `docs/SYNC.md`)
8. Proxy list and token maker (A4 PDF, 63×88 mm 3 mm apart, original images unaltered; Ratadrabik 2/2 black Zombie copies): done
9. Search/filters, wishlist (Cardmarket links, no API), deck notes, pasted decklists with a crown for the commander,
   planned decks (list only) and "Pull everything from boxes": done
10. Playmat (replaces the test hand): zones, tap, draw, search; mulligan = 7, 7, 6, 5… with the discarded cards shuffled back: done
11. EDHREC (unofficial json.edhrec.com, read-only, cached 7 days) and Commander Spellbook (two-card combos count in the bracket): done
12. Build tab: start a deck from a commander Warren owns, using what he has (created as a planned deck): done
13. Visual style, decided with Warren step by step (mock-ups first, nothing applied before he picks):
    - Look: modelled closely on the Behance design "Infinite Skies Game" (its colours, panels, feel),
      transcribed to this app; light and dark themes as a setting; smooth, readable at a glance.
      Warren saves the design's images in `shots/design/` (Behance can't be fetched from here).
    - Dynamic colours (on/off setting): the theme takes its tint and accent from the commander art on
      screen (computed once in Rust, stored per deck); a deck setting can override the accent ("Default"
      reverts). Tabs without a deck use, by setting: last deck viewed, most played deck, or a chosen one.
      Bracket and win/loss colours stay fixed. The exact rule is in `shots/mockups/OPEN-QUESTIONS.md`.
    - Navigation: icon bar at the bottom on the phone, at the top on the PC.
    - Tabs: Home first (opens on it), then Collection, Decks, Build, Lists; Import/Settings in a menu.
    - Home: collection bar, most played decks (big panels), recently played, quick actions (Log a game,
      Build a new deck, Cards missing, Wishlist), stats of your games.
    - Game log (new, synced): deck, date (automatic, editable), win/loss/draw, number of players,
      opponents' commanders, a short note; per-deck stats from it. Entered from Home.
    - Card lists: switch between rows and a grid; thumbnails of one card per type and per rarity.
    - Later (after the design is set): a "New Game" screen under "Log a game": life, poison and
      commander-damage counters for the table, logging the game at the end. Open design questions are
      kept in `shots/mockups/OPEN-QUESTIONS.md` (not in git).
14. PC apps: Linux AppImage (built locally), Windows installer (GitHub Actions on a Windows runner),
    both syncing with flavros like the phone.
