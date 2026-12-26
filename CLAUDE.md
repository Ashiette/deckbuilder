# Deckbuilder: notes for Claude

Warren's own Magic: The Gathering collection and Commander deck manager, replacing ManaBox.
Public name: "Khonsu : MTG Commander Deckbuilder" (productName "Khonsu": no ":" in file names); the internal name
("deckbuilder", crates, folders, the sync server) and the identifier `fr.madwar.deckbuilder` stay.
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
- Warren's machines (his sync server and how it is reached) are in `CLAUDE.local.md`, which git ignores:
  never write machine names, addresses or network details in tracked files.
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
- Sync is in every build (off until a server is entered in Settings › Sync; change tracking starts then).
  Cargo feature `ratadrabik` (Ratadrabik's Zombie copies): Warren's builds add `--features ratadrabik`
  (the Android scripts' default; an old `FEATURES=sync` is read as `ratadrabik`); releases leave it out.
- Sync servers, self-hosted by anyone: `server/` (Rust, Linux, `install.sh` + systemd) and `server-php/`
  (PHP 8.1 + SQLite for web hosts). Same protocol and rules as `sync-core/`: change one, change the other.
  Guide for users: `docs/SYNC.md` (no machine names in public docs). Tags release both (job `servers`).

## Layout

| Path | What |
| --- | --- |
| `src-tauri/src/commands.rs` | Every command the interface calls (also listed in `lib.rs`) |
| `src-tauri/src/db.rs` | Database, migrations, storing Scryfall cards |
| `src-tauri/src/import.rs` | ManaBox CSV / TXT parsers (pure, tested on Warren's files in `tests/fixtures/warren/`) |
| `src-tauri/src/library.rs` | Boxes, decks, copies, shared cards |
| `src-tauri/src/links.rs` | Deck links read into MTG Arena text: Archidekt, Moxfield (their JSON APIs), EDHREC average decks; others named as blocked |
| `src-tauri/src/deckimport.rs` | The deck import's check (where each card is, names corrected) and updating a deck from a new list (added / taken out / unchanged) |
| `src-tauri/src/resolve.rs` | Matching imported lines to printings (database first, then Scryfall) |
| `src-tauri/src/collection.rs` | Collection screen data and card detail |
| `src-tauri/src/decks.rs` | Deck tiles, slot status (Here / Proxy / In a box / In another deck / Missing), moves |
| `src-tauri/src/stats.rs` | Deck stats, mana-base advice, Commander rule checks, bracket estimate (a bracket set by hand is the one shown everywhere, even below the estimate) |
| `src-tauri/src/mana.rs` | The mana a card gives, read from its text (rocks, creatures, rituals, Treasures, land searches), for Recon's odds: what depends on the game counts for the least it gives, or not at all |
| `src-tauri/src/tags.rs` | Scryfall lists kept offline, refreshed weekly: commanders, mass land denial, extra turns |
| `src-tauri/src/proxies.rs` | Proxy list, Ratadrabik Zombie copies, copy tokens, language fallback, the print sheet |
| `src-tauri/src/wishlist.rs` | Wishlist (card or pinned printing, Cardmarket links and text export; never calls Cardmarket) |
| `src-tauri/src/web.rs` | EDHREC (json.edhrec.com, 7 days) and Commander Spellbook (find-my-combos, 1 day), cached in `web_cache` |
| `src-tauri/src/advice.rs` | EDHREC suggestions matched against the collection, role tally, deck combos |
| `src-tauri/src/pdf.rs` | Hand-written A4 PDF: 3×3 cards at 63×88 mm, cut marks, the token frame |
| `src-tauri/src/games.rs` | Profiles, game log, game in progress, offline list of every commander (phase 13) |
| `src-tauri/src/home.rs` | Everything the Home screen shows, in one call |
| `src-tauri/src/undo.rs` | Undo: TEMP triggers log how to reverse each change of an undoable command (`commands::undoable`) |
| `src-tauri/src/search.rs` | Search everywhere: cards, decks, boxes, opponents |
| `src-tauri/src/i18n.rs` | `tr("English")` / `trf("{n} cards", &[("n", &n)])` for messages: whole sentences, English in the code, listed in `en.ts` `engine` (`npm test` checks it) |
| `src-tauri/src/french.rs` | French card names, type lines and text from Scryfall's French printings (`card_fr`, display only, never synced) |
| `src-tauri/src/pc.rs` | PC apps only: links opened in the system's browser without the AppImage's settings, the scanner's webcam, the AppImage's entry in the applications menu |
| `src-tauri/src/palette.rs` | Theme colours (tint, accent) computed from a commander's art crop |
| `src-tauri/src/sync_db.rs` | Records as sync/backup data (permanent `uid`s), applying received ones, JSON backup, TXT decklists |
| `src-tauri/src/sync_client.rs` | Talking to the sync server (a new address = a first sync again) |
| `src-tauri/src/scan.rs` | The card scanner's app side: loading it, learning new sets (`<app data>/cards.scan`) |
| `scan-core/` | The card scanner itself, offline: every card of the picture (also covered or cut off), fingerprint, small print, printing (own small networks); `train/` = how its networks are made. Read `docs/SCANNING.md` first |
| `src/lib/ScanView.svelte`, `scan.ts` | Scan screen (camera or photos, several cards at once) and when a card counts: an identical card is only added again by a tap; tested by `npm test` |
| `sync-core/` | Sync wire format and conflict rules, shared by the app and the server |
| `server/` | `deckbuilder-server` for Linux (axum, systemd unit, `install.sh`) |
| `server-php/` | The same server in PHP + SQLite for web hosts (`index.php`, `config.example.php`, `.htaccess`) |
| `src/lib/DeckImportView.svelte` | Import a deck (round 42): link / paste / file, the check, updating one of your decks; Decks tab, Settings › Import, a deck's ⋯ |
| `src/lib/DeckBuildScreen.svelte` | A deck's build screen ("Show all" in its Build sub-tab): EDHREC, All I own, Added, search; `EdhrecFilters`, `TallyPanel`, `TypesBar` are shared with the Build tab |
| `src/lib/DeckPickBar.svelte` | Actions on several chosen cards of a deck (its list, the build screen's Added list): Where… (`PlaceCards`, Rust `decks::set_place`), wishlist, proxies, Remove… (`RemoveCards`) |
| `src/lib/api.ts` | Typed wrappers around the commands |
| `src/lib/call.ts` | The commands' order: they run beside the window's own thread (`command(async)`), a change waits for the one before it, a read for the changes. A new command that writes goes in `CHANGES` (`npm test` checks) |
| `src/lib/mouse.ts` | The mouse as a finger: a click-and-drag is told to the touch gestures, and moves rows that scroll sideways. What has its own pointer dragging wears `data-nodrag` (`finger()` does it by itself); text one may select: `READ`. On the PC whatever is turned or slid can also be clicked: `own/Arrows` (a row that goes on), `own/Turn` (previous / next), shown when `screen.mouse` |
| `src/lib/own/confluence/blobs.ts` | The PC's merging drops as curves, tested; the phone keeps `Goo`'s SVG filter (on Linux the processor computes it) |
| `src/lib/scale.ts`, `scaleWindow` in `size.svelte.ts` | PC: the interface grows with the window (the web view's zoom, so layouts see about 1500 × 900 whatever the screen), times Settings › Interface size; `density()` for canvases and picture sizes |
| `src/lib/i18n/`, `cardnames.svelte.ts` | Every text of the app, one file per language found by itself (`en.ts` is the source, also for the game rules and, in `engine`, the Rust messages; missing texts show in English; adding one: `docs/TRANSLATING.md`); card names shown in French (`cn()`) |
| `src/lib/theme.svelte.ts` | Dark / Light / Auto and the CSS variables from the commander art; `src/app.css` = shared look |
| `src/lib/palette.ts` | A palette as CSS variables: the accent readable (4.5:1) with every commander, the light theme's status colours; tested by `npm test` on hues all around the wheel |
| `src/lib/designs.ts`, `src/lib/designs/<id>.css` | The app's designs (Settings › Look and feel › Design): `khonsu` = the default, never changed by the others; a design = its CSS variables (tested on every hue) and a stylesheet under `html[data-design="<id>"]` |
| `hasLight` in `src/lib/designs.ts` | Which designs have a light look: Settings shows Dark / Light / Auto only for those (Confluence, Orbit and the own Signal are always dark); only Khonsu must be good in both |
| `src/lib/designs/kit.css` | What the designs made after Warren's reference pages share (`KITS` in `designs.ts`: page, sheet, text, main colour, mark, font, corners); `--ready` = how ready a deck is, `--life` = life left on the table |
| `src/lib/own/` | The designs of their own (phases, confluence, construct, posters = "Signal", orbit): on the phone, their bar; on every size but a phone held sideways, Home, Decks, a deck, Collection and page change (tablet, PC: the drawing beside the usual panes, `own.slot` / `own.card` = the card shown there, `DeckRows` = decks by name); everywhere, the life totals of the table (`Life`, `Digits`, `Over`, `turn`). `own.svelte.ts` = what each must give, loaded when chosen; `Sections` = a colour's cards by guild / type / rarity with the bar to change colour or go back up; a deck's cards are the app's own list under the drawing (`cards` snippet; Orbit keeps its ring, `ring`); Phases' orbits light ten decks and turn to the others; `Art` = a deck's picture, both partners side by side (style rules on `:is(img, art-pair)`; also Khonsu's Home); `tools.ts` = fingers, tweens, `onLife`; `Stage` = a drawing 412 wide scaled to the screen. The rest wears their stylesheet in `designs/` (`theme.look`; `posters` wears `signal`). "As a list" brings the plain lists back. `recon/Life` = Recon's table |
| `src/lib/recon.ts`, `ReconView.svelte`, `ReconRadar.svelte`, `recon.svelte.ts`, `recontext.ts` | Recon: a tool for building a deck: the heart of its Stats sub-tab (`inside`; the deck's value stays above it), and larger over the whole screen, always in the design's colours; what is lit and tried is shared by both (`recon.svelte.ts`); its first findings are buttons over the deck's cards; `deal` plays thousands of hands turn by turn (a land a turn, other mana as soon as it can be paid) for the turn the commander can be cast; the rules are tested by `npm test` |
| `src/lib/designs/motion.css`, `src/lib/enter.ts` | How each design moves (`--m-…` per design, shared moments); `.enter` marks a page just opened by a tap, never after a finger swipe |
| `src/lib/fab.svelte.ts` | Material's floating button: each tab registers its main action |
| `src/lib/transition.ts` | Tab slide and deck-art transitions (View Transitions API) |
| `src/lib/grouping.ts` | Collection groups (colour, type, set, box), dividers, order; the collection bar's colours |
| `src/lib/table.ts` | Play a game rules (modes: Free-for-all, Two-Headed Giant, Teams, Emperor, Star, Archenemy; life, commander damage, counters, turns, undo, losses, planar die), tested by `npm test` |
| `src/lib/history.ts` | Game history filters and stats (nemesis, by table size, by deck…), tested by `npm test` |
| `src/lib/playmat.ts` | Playmat game rules (zones, mulligan 7, 7, 6, 5…, tokens), separate from `PlaymatView.svelte` |
| `src/lib/markdown.ts` | Small Markdown renderer for deck notes (escapes everything first) |
| `src/lib/back.ts` | Back gesture: every open screen and sheet registers a close handler with its level (`BACK`); Android uses Tauri's back event, the PC the web history |
| `src/lib/prefs.svelte.ts` | Settings' preferences (how cards open per page, size, animations, vibration…) |
| `src/lib/picker.svelte.ts`, `SelectBar.svelte` | Choosing several items for one action (a deck's cards, decks, wishlist): Select all / Unselect all, the actions bar |
| `src/lib/undo.svelte.ts` | Undo toast; `UNDOABLE` lists the commands recorded as an undoable step |
| `src/lib/lands.ts`, `swaps.ts` | Land count from the curve (Karsten), swaps to consider in a deck; tested by `npm test` |
| `.github/workflows/build.yml` | Builds what is ticked: Android APK, Linux AppImage, Windows installer, sync servers |
| `src-tauri/tauri.windows.conf.json`, `scripts/windows-check.mjs` | Windows only: the window's settings (they replace the whole window entry of `tauri.conf.json`: change both) and the installer; the check installs, starts, questions and removes it on GitHub's machine |
| `.github/workflows/checks.yml` | Rust tests, including live Scryfall tests; offline tests on Windows when ticked |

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
npm test                                   # interface rules (src/lib/*.test.ts, Node's test runner)
cd src-tauri && cargo test                 # offline tests
cd src-tauri && cargo test -- --include-ignored   # + live Scryfall tests
scripts/android-dev.sh                     # live on the phone, signed with Warren's key (keeps data)
scripts/android-release.sh                 # signed APK, installed with adb
scripts/linux-appimage.sh                  # Linux AppImage in dist/ (packing tools from GitHub the first time)
scripts/test-sync.sh                       # app sync code against a local server
scripts/build-server.sh [target]           # Linux sync server, static, packed in dist/ (default aarch64)
scripts/package-server-php.sh              # PHP sync server zipped in dist/
SERVER=php scripts/test-sync.sh            # sync tests against the PHP server (needs php locally)
scripts/build-scan-index.sh                # the scanner's card list, before a release (new sets)
scripts/train-gpu.sh check                 # the scanner's training on the graphics card (docs/SCANNING.md)
scripts/scan-bench.sh                      # how well cards are recognised (docs/SCANNING.md)
cd scan-core && cargo test --release       # the scanner's offline tests
scripts/version.sh                         # the version of local builds: the latest git tag
scripts/make-icons.sh                      # every app icon from src-tauri/icons/source/*.svg (needs resvg)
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
7. Sync with a self-hosted server, JSON backup, TXT decklists: done (set-up: `docs/SYNC.md`)
8. Proxy list and token maker (A4 PDF, 63×88 mm 3 mm apart, original images unaltered; Ratadrabik 2/2 black Zombie copies): done
9. Search/filters, wishlist (Cardmarket links, no API), deck notes, pasted decklists with a crown for the commander,
   planned decks (list only) and "Pull everything from boxes": done
10. Playmat (replaces the test hand): zones, tap, draw, search; mulligan = 7, 7, 6, 5… with the discarded cards shuffled back: done
11. EDHREC (unofficial json.edhrec.com, read-only, cached 7 days) and Commander Spellbook (two-card combos count in the bracket): done
12. Build tab: start a deck from a commander Warren owns, using what he has (created as a planned deck): done
13. Visual style and new screens: design finished (mock-ups in `shots/mockups/round4`…`round36`, every
    decision in `shots/mockups/OPEN-QUESTIONS.md`, which is the reference while building). In short:
    - Look: glass panels after the Behance "Infinite Skies Game" design; Dark / Light / Auto; Mulish and
      Lucide icons bundled. Dynamic colours: tint and accent computed from the commander art (rule in
      OPEN-QUESTIONS), per-deck accent override, tabs without a deck use last viewed / most played / a
      chosen commander; text on light accents turns dark; bracket, win/loss and mana colours fixed.
      Phone: selected chips tinted, only the main button filled.
    - Navigation: Home, Collection, Decks, Build, Lists (bottom bar on the phone, top bar on the PC);
      Import in Settings; Search everywhere (Ctrl K on the PC). Transitions: tabs slide, a deck's art grows
      into the deck screen (View Transitions API, ~250 ms, none if reduced motion). No finger swipe.
    - PC: three columns (deck: commander art baked into the left with icon sub-tabs at the bottom, list in
      the middle with "‹ All decks", card details under blended art on the right).
    - New data (all synced): game log (deck, result, players, opponents = profile + commander, winner,
      date, note), opponent profiles, per-deck accent, wishlist priority ("Buy first"), flavour text and
      battle defence, offline list of every possible commander (name, colours, art). The game in progress
      is saved after every change and offered back on startup.
    - New screens: Home (most played, recently played, Play a game, quick actions, your games, Pending),
      Log a game, Game history, Lists › Opponents, Play a game (life, commander damage per commander with
      partners, counters, tax, monarch, dice, coin, turns; table always dark), Build with EDHREC themes,
      brackets, budget and "+ Decklist".
    - Build order: 1. foundation (themes, dynamic colours, tab bar, transitions, Import into Settings): done;
      2. data (migration 10: profiles, game log, deck accent, Buy first, commander list, game in progress;
      flavour text and defence read from the printing's JSON; feature `ratadrabik`): done;
      3. screens: Home, Log a game, Play a game, Game history, Decks (list, deck screen, colours) done;
      Search done (no Scryfall in it; the Build tab searches Scryfall); Collection, Lists, Build, Settings, Playmat done (below); 4. PC layouts.
    - Since: prices (Scryfall's euros = Cardmarket's), deck "To buy", Lists › Shopping, wishlist price
      drops on Home (migration 11 price_history, synced by migration 12; uid = "oracle|pinned|day"), Undo, "Ready to play?", rulings, swaps.
    - Responsiveness (round 37, OPEN-QUESTIONS item 21): 1. tabs stay open, 2. swipes follow the finger
      (`lib/pager.ts`), 3. gestures (card details swipe, pull to refresh `lib/pull.ts`, long press,
      pinch `lib/pinch.ts`, rows swiped away `lib/swipeaway.ts`), 4. feel (pressed buttons, pictures
      fade in): done. 5. sizes (`lib/size.svelte.ts`: phone, short = phone sideways, middle = tablet, pc),
      Home and Decks list per size, deck screen in two panes (`DeckCardPane.svelte`), phone fixes at 360: done;
      the PC's three-column deck screen (round 23): done.
    - Collection redesign (round 38, OPEN-QUESTIONS item 23): groups by colour / type / set / box
      (`grouping.ts buildGroups`, tested), split multicolour = each colour + its own group, Boxes | Boxes + decks,
      filters sheet / PC panel (`CollectionFilters.svelte`), colour rail, card pane beside the grid
      (`CollectionCardPane.svelte`, swipes shared with the deck's in `lib/cardswipe.ts`; pictures sharpen when shown bigger, `sharpen` in `lib/images.ts`), keys, rarity glow
      in Settings (`lib/prefs.svelte.ts`): done.
    - Lists redesign (round 39, OPEN-QUESTIONS item 24): glass panels (`.lpanel`, `.lrow`… in app.css), list + pane
      (`ListPanes.svelte`), PC column of lists (keys 1–4); Wishlist by Buy first / deck / No deck with deck chips,
      copy and save per panel, a card's options in `WishCard.svelte`; Shopping; Proxies with tick-all per panel and a
      print preview; Opponents with `OpponentPage.svelte` (full screen on the phone, "Play a game with…"); keys in
      `lib/listkeys.ts`: done.
    - Build redesign (round 40, OPEN-QUESTIONS item 25): commander tiles with "Carry on", EDHREC theme /
      bracket / budget (`web::EdhrecFilter`), + Decklist (average deck, paste, file), finish sheet, Picked pane
      on tablet and PC, card sheet in Details or Picture mode (Settings): done.
    - Settings redesign (OPEN-QUESTIONS item 26, no mock-ups): sections list + section page (phone) or two
      columns; preferences in `lib/prefs.svelte.ts` (cards per page: art / whole card, all details / picture
      only; interface size; animations `stillMotion()`; vibration `buzz()`; open on; starting life; keep
      screen on; proxy language); Data and storage (`storage_info`, `clear_cache`): done.
    - Deck import redo (round 42, OPEN-QUESTIONS item 28): one full screen (`DeckImportView.svelte`) from the Decks tab,
      Settings › Import and a deck's ⋯; links (`links.rs`), the check with pictures, lines to check, "Is this deck built?"
      (a plan for a link or paste, built for a file), missing cards to the wishlist; updating a deck asks, for each card
      taken out, which box its real copies go to (or they stay); Build › + Decklist keeps its own screen: done.
    - Playmat restyle (round 41, OPEN-QUESTIONS item 27): full screen, always dark, the commander's art as the mat;
      battlefield sorted (creatures / other permanents / lands and mana rocks, same lands stacked), commander tax,
      opening hand screen, card actions sheet, library search chips, instants and sorceries cast to the graveyard,
      three columns on tablet and PC (drag and drop, keys); the deck's Play tab opens it: done.
    - Card scanner (2026-12-24): `scan-core/`, Collection › Add and Home › Scan cards; waits for a test with the phone's camera.
    - Designs (Settings › Look and feel; phone test pending): the default look stays. Built 2026-12-25 from round 43
      (`shots/mockups/round43`) and Warren's reference pages (screenshots in `shots/design-screens`, not in git); on
      2026-12-25 Warren removed Current, Ticket, Prism, Glide, Breach and Splice and sorted the rest:
      simple themes of Khonsu: Strata (solid sheets, each deck its colour), Material (Material 3: tones of the art, a
      floating main button `fab.svelte.ts`, a rail of tabs on tablet and PC), Porcelain, Signal (a working copy, until
      its own version exists), Charge, Katana, Apogee, Meridian, Survey;
      designs of their own, with their own screens, logic and animations (mock-ups `shots/mockups/round45`, built in
      `src/lib/own/`, phone test pending): Phases (circles, moons), Confluence (drops that merge and change places), Construct
      (one large drawing, its sheet of pages), Signal (posters; the simple Signal stays too), Orbit (dials; the inner ring =
      a deck's games). Recon is no design but a tool for building a deck, with its own table.
      A swipe on the bottom bar changes the tab in every design.
      Every design but the default moves in its own way when a tab is tapped, a deck opens, a turn or a life total
      changes (`motion.css`).
14. PC apps, both syncing like the phone: Linux AppImage built 2026-12-25 (`scripts/linux-appimage.sh`, waits for its
    first start on Warren's PC: no window can open in the sandbox); Windows installer (`src-tauri/tauri.windows.conf.json`,
    built by `build.yml` and tried there by `scripts/windows-check.mjs`; nothing of Windows can be compiled here):
    ready 2026-12-25, waits for Warren's push and the first run on GitHub.
    After Warren's first try of the AppImage (2026-12-25): work off the window's thread, 60 pictures a second at most,
    nothing animated for ever (`loop` and `inUse` in `own/tools.ts`, `html.away`), the screen's own chip also with a second
    screen on the NVIDIA side, mouse gestures, interface growing with the window. Second round (2026-12-26): drops as
    curves, the app's colours change once a deck stays chosen (`theme.svelte.ts`), a deck's sub-tabs at the top of the
    PC's middle column, Settings › About › Graphics = WebKit's own report (`webkit://gpu`).

## Agent skills

### Issue tracker

Issues and specs are local markdown files under `.scratch/<feature>/`. See `docs/agents/issue-tracker.md`.

### Triage labels

The five default roles, written on each issue's `Status:` line. See `docs/agents/triage-labels.md`.

### Domain docs

Single-context: one `GLOSSARY.md` and `docs/adr/` at the repo root. See `docs/agents/domain.md`.
