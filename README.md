<p align="center">
  <img src="src-tauri/icons/128x128@2x.png" width="128" alt="Khonsu's icon: a crescent moon with a rising spark and a ring" />
</p>

<h1 align="center">Khonsu : MTG Commander Deckbuilder</h1>

<p align="center">
  A Magic: The Gathering collection and Commander deck manager for Android, Linux and Windows.<br />
  Your cards, your decks, your games: on your own devices, without an account.
</p>

---

Khonsu keeps track of the cards you own and where each one physically is (a storage box or a deck), builds
and checks Commander decks against that collection, and helps at the table. It was written to replace
ManaBox for one player's collection, and is shared in case it helps others.

*Khonsu is the Egyptian god of the moon and protector of travellers, which suits a game whose heroes,
the planeswalkers, travel between planes.*

## What it does

**Collection**
- Import from ManaBox (binder CSV, deck TXT), or paste a decklist.
- Every physical copy has a place: a box, a deck, or "missing". Cards shared between decks are sorted out
  in one place.
- Browse by colour, type, set or box, with filters, search, prices (Scryfall's euro prices, which follow
  Cardmarket), a wishlist and a shopping list.

**Decks**
- For each card of a decklist: here, a proxy, in a box, in another deck, or missing. "Pull everything from
  boxes" gathers a deck.
- Stats: mana curve, colours and land sources with mana-base advice, card types, Commander rule checks
  (size, colour identity, banned cards) and a bracket estimate.
- EDHREC suggestions matched against what you own, two-card combos from Commander Spellbook, swaps to
  consider, notes and per-deck colours.
- **Build** tab: start a deck from a commander you own (partners too), by EDHREC theme, bracket or budget.

**At the table**
- **Play a game**: life, commander damage, counters, commander tax, monarch, dice, turns; saved after
  every change.
- **Playmat**: a solo goldfish table with zones, mulligans, tapping, library search, tokens and drag and
  drop on PC.
- Game log and history: who played what, who won, your nemesis, stats by deck and table size.

**Proxies**
- A print sheet (A4 PDF, 3×3 cards at real size with cut marks) for proxies and copy tokens. Card images
  are printed as Scryfall serves them, never altered.

**Everywhere**
- Works offline once cards are cached; dark, light or automatic theme, with colours taken from your
  commander's art; layouts for phone, tablet and PC; undo.
- Optional sync between your own devices through a small server you host yourself (see below).

## Getting the app

Download the latest version from the [Releases page](https://github.com/Ashiette/deckbuilder/releases):
the Android APK, the Linux AppImage and the Windows installer. Or build it yourself, either on GitHub
(nothing to install) or on your PC.

### Making a release

Push a tag such as `v0.2.0` (`git tag v0.2.0 && git push origin v0.2.0`). GitHub builds all three apps
with that version number, without the owner's sync, the APK signed with the own key, and puts them in a
**draft** release. Check it under **Releases**, edit the notes if needed, then **Publish release**.
Each new tag must be a higher version than the last, or phones won't take the update.

### On GitHub (Actions)

1. Fork or open the repository on GitHub, then **Actions → Build → Run workflow**.
2. Choose the options:
   - **Include flavros sync**: only for the owner's builds; untick it for a build to share.
   - **Sign with my own key**: needs the signing secrets below; otherwise a throwaway key is used.
   - **Also build the Linux AppImage** / **Also build the Windows installer** (Android is always built).
     Windows minutes count double on GitHub's free plan.
3. After 20–30 minutes, download the files under **Artifacts** at the bottom of the run page
   (kept 5 days): `khonsu-android-…` (APK), `khonsu-linux-…` (AppImage), `khonsu-windows-…` (installer).

### Installing

- **Android** (7 or later; made on Android 15): copy the APK to the phone and open it; Android asks once to allow installing
  apps from that source.
- **Linux**: `chmod +x Khonsu_*.AppImage && ./Khonsu_*.AppImage`
- **Windows** (10 or 11): run `Khonsu_…_x64-setup.exe`. It installs for your account only, without
  administrator rights. The installer is not code-signed, so SmartScreen warns the first time:
  **More info → Run anyway**.

Your data lives in the app's folder: Android's app storage, `~/.local/share/fr.madwar.deckbuilder` on
Linux, `%APPDATA%\fr.madwar.deckbuilder` on Windows. Settings can save a JSON backup and restore it.

## Building on your own computer

You need Rust (stable), Node.js 20.19 or later, and for the desktop app WebKitGTK 4.1 on Linux
(WebView2 on Windows). The full set-up on Arch Linux, Android SDK and NDK included, is in
[`docs/LOCAL_BUILD.md`](docs/LOCAL_BUILD.md).

```sh
npm install
npm run tauri dev                                   # run the desktop app, reloading as the code changes
npm run tauri build -- --bundles appimage           # Linux AppImage
npm run tauri android init                          # once, for Android
scripts/android-dev.sh                              # live on a connected phone, signed with your key
scripts/android-release.sh                          # signed release APK, installed with adb
```

Tests:

```sh
npm run check                                       # Svelte and TypeScript
npm test                                            # interface rules (game table, playmat, filters…)
cd src-tauri && cargo test                          # backend, offline
cd src-tauri && cargo test -- --include-ignored     # also the tests that call Scryfall
```

### Build options

| Cargo feature | Effect |
| --- | --- |
| *(none)* | The shareable app: everything above except sync. |
| `--features sync` | Sync with your own server (`server/`, set-up in [`docs/SYNC.md`](docs/SYNC.md)); also brings `ratadrabik`. |
| `--features ratadrabik` | Proxy sheets for Ratadrabik of Urborg's 2/2 Zombie copies. |

### Signing the Android app

Android only updates an app in place when every version is signed with the same key. Without the secrets
below, GitHub builds use a throwaway key, and the app must be uninstalled (losing its data) before the
next build installs.

1. Create a key (`keytool` comes with any JDK):

   ```sh
   keytool -genkeypair -v -keystore deckbuilder.jks -storetype PKCS12 \
     -keyalg RSA -keysize 4096 -validity 10000 -alias deckbuilder
   base64 -w0 deckbuilder.jks > deckbuilder.jks.b64
   ```

2. On GitHub, **Settings → Secrets and variables → Actions**, add:

   | Name | Value |
   | --- | --- |
   | `ANDROID_KEYSTORE_B64` | the content of `deckbuilder.jks.b64` (one long line) |
   | `ANDROID_KEYSTORE_PASSWORD` | the password you chose |
   | `ANDROID_KEY_ALIAS` | `deckbuilder` |

   With the GitHub CLI: `gh secret set ANDROID_KEYSTORE_B64 < deckbuilder.jks.b64`.

3. Keep the keystore and its password safe, outside the repository: without them the app can no longer
   be updated in place. Local scripts read the password from `.env` (see `.env.example`), which git ignores.

## How it is made

- [Tauri 2](https://tauri.app): a Rust backend (`src-tauri/`) with SQLite, and a
  [SvelteKit](https://svelte.dev) interface (Svelte 5, TypeScript) in `src/`.
- `sync-core/` holds the sync format shared by the app and `server/`, the optional sync server (axum).
- Card data and images come from [Scryfall](https://scryfall.com) and are cached on the device; deck
  suggestions from [EDHREC](https://edhrec.com) and combos from
  [Commander Spellbook](https://commanderspellbook.com), read-only and cached. No account, no analytics.
- The app icon is drawn from SVG sources in `src-tauri/icons/source/`; `scripts/make-icons.sh` renders
  every size.

| Path | What |
| --- | --- |
| `src-tauri/src/` | Database and migrations, Scryfall client, import, decks, stats, proxies and PDF, sync |
| `src/lib/` | Screens and the pure rules behind them (`table.ts`, `playmat.ts`, `grouping.ts`…, tested) |
| `server/`, `sync-core/` | The sync server and its shared format |
| `scripts/` | Android builds, icons, the sync server build |
| `docs/` | Local set-up, sync set-up |

## Credits

- Card data and images: [Scryfall](https://scryfall.com). Deck data: [EDHREC](https://edhrec.com),
  [Commander Spellbook](https://commanderspellbook.com).
- Mana symbols: [Mana](https://mana.andrewgioia.com) by Andrew Gioia. Icons: [Lucide](https://lucide.dev).
  Fonts: [Mulish](https://fonts.google.com/specimen/Mulish), [Crimson Pro](https://fonts.google.com/specimen/Crimson+Pro).

## Licence

Khonsu is free software: you can redistribute it and/or change it under the terms of the
[GNU General Public License](LICENSE), version 3 or (at your option) any later version.
It comes with no warranty. Card data, pictures and the fonts and icons above keep their own terms.

## Fan content

Khonsu : MTG Commander Deckbuilder is unofficial Fan Content permitted under the Fan Content Policy.
Not approved/endorsed by Wizards. Portions of the materials used are property of Wizards of the Coast.
©Wizards of the Coast LLC. Magic: The Gathering is a trademark of Wizards of the Coast. Khonsu is free and
will stay free.
