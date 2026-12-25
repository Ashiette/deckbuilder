<p align="center">
  <img src="src-tauri/icons/128x128@2x.png" width="128" alt="Khonsu's icon: a crescent moon with a rising spark and a ring" />
</p>

<h1 align="center">Khonsu : MTG Commander Deckbuilder</h1>

<p align="center">
  A Magic: The Gathering collection and Commander deck manager for Android, Linux and Windows.<br />
  Your cards, your decks, your games: on your own devices, without an account.
</p>

---

Khonsu answers three questions a Commander player keeps asking:

1. **What cards do I own, and where are they?** Every physical card has a place: a storage box, a deck,
   or "missing".
2. **Can I build this deck with what I have?** Decklists are checked against your collection and against
   the Commander rules, with suggestions from what you already own.
3. **Who's winning?** At the table, it keeps life totals and commander damage, and logs your games.

It is free, works offline once your cards are cached, and keeps everything on your devices. If you have
several devices, they can sync through a small server you host yourself.

*Khonsu is the Egyptian god of the moon and protector of travellers, which suits a game whose heroes,
the planeswalkers, travel between planes.*

## The apps

| | What it is | Download |
| --- | --- | --- |
| **Android** | The app on a phone or tablet (Android 7 or later) | `Khonsu_<version>_android-arm64.apk` |
| **Linux** | The same app on a PC, phone and PC layouts alike | `Khonsu_<version>_x86_64.AppImage` |
| **Windows** | The same app on a PC (Windows 10 or 11) | `Khonsu_<version>_x64-setup.exe` |
| **Sync server** *(optional)* | Keeps your devices in step: a small program for a Linux machine, or a few PHP files for a web host | `khonsu-sync-server_<version>_…` |

Everything is on the [Releases page](https://github.com/Ashiette/deckbuilder/releases).
The three apps are the same program with the same features; the sync server is only needed to use more
than one device.

## What the app does

**Collection**
- Import decklists in MTG Arena format (a TXT file or pasted text, as EDHREC, Moxfield, Archidekt and
  ManaBox export them), and boxes from ManaBox's binder CSV.
- Browse by colour, type, set or box, with filters, search and prices (Scryfall's euro prices, which follow
  Cardmarket). Cards shared between several decks are sorted out in one place.
- A wishlist and a shopping list, with links to Cardmarket.

**Decks**
- For each card of a decklist: here, a proxy, in a box, in another deck, or missing. "Pull everything from
  boxes" gathers a deck in one go.
- Stats: mana curve, colours and land sources with mana-base advice, card types, Commander rule checks
  (deck size, colour identity, banned cards) and a bracket estimate.
- Suggestions from EDHREC matched against what you own, two-card combos from Commander Spellbook, swaps
  to consider, notes and per-deck colours.
- **Build**: start a new deck from a commander you own (partners too), by EDHREC theme, bracket or budget.

**At the table**
- **Play a game**: life, commander damage, counters, commander tax, monarch, dice, turns, and several game
  modes (free-for-all, Two-Headed Giant, teams…). Saved after every change.
- **Playmat**: a solo table to test a deck: draw, mulligan, tap, search the library, make tokens.
- **Game log and history**: who played what, who won, your nemesis, stats by deck and by table size.

**Proxies**
- A print sheet (A4 PDF, 3×3 cards at real size with cut marks) for proxies and copy tokens. Card pictures
  are printed exactly as Scryfall serves them, never altered.

**Everywhere**
- Dark, light or automatic theme, with colours taken from your commander's art; layouts for phone, tablet
  and PC; undo; English and French.
- A JSON backup of everything, to save and restore in Settings.

## Installing

- **Android**: copy the APK to the phone and open it; Android asks once to allow installing apps from that
  source. Updates install over the previous version and keep your data.
- **Linux**: `chmod +x Khonsu_*.AppImage && ./Khonsu_*.AppImage`. It is one file, nothing to install; keep it
  where you like. To have Khonsu among your other apps, turn on **Settings › Look and feel › In the applications
  menu**. To update, replace the file with the new one and start it once.
- **Windows**: run `Khonsu_…_x64-setup.exe`. It installs for your account only, without administrator
  rights. The installer is not code-signed, so SmartScreen warns the first time: **More info → Run anyway**.

Your data lives in the app's folder: Android's app storage, `~/.local/share/fr.madwar.deckbuilder` on
Linux, `%APPDATA%\fr.madwar.deckbuilder` on Windows.

## Syncing your devices

Each device works on its own. To share one collection between, say, a phone and a PC, run the **Khonsu sync
server** somewhere you control, then enter its address and token in each app (**Settings › Sync**).

- **On a Linux machine** (a Raspberry Pi at home, a small rented server…): unpack and run `sudo ./install.sh`.
  It asks how your devices reach it (your home network, a VPN such as Tailscale or WireGuard, or the
  internet with HTTPS) and prints the address and token to enter in the app.
- **On a web host** (any ordinary hosting plan with PHP): upload a folder, write the token in one file.

Step-by-step instructions for both, HTTPS and backups included: [**docs/SYNC.md**](docs/SYNC.md).

## Privacy

No account, no analytics, no advertising. The app talks only to:

- [Scryfall](https://scryfall.com), for card data, pictures and prices;
- [EDHREC](https://edhrec.com) and [Commander Spellbook](https://commanderspellbook.com), read-only, when you
  ask for suggestions or combos;
- your own sync server, if you set one up.

Cardmarket links open in your browser; the app never calls Cardmarket itself.

## Building it yourself

You need Rust (stable) and Node.js 20.19 or later; for the desktop app, WebKitGTK 4.1 on Linux (WebView2
on Windows); for Android, the Android SDK and NDK. The full set-up is in
[`docs/LOCAL_BUILD.md`](docs/LOCAL_BUILD.md).

```sh
npm install
npm run tauri dev                                   # run the desktop app, reloading as the code changes
FEATURES= scripts/linux-appimage.sh                 # Linux AppImage, in dist/
npm run tauri android init                          # once, for Android
scripts/android-dev.sh                              # live on a connected phone, signed with your key
scripts/android-release.sh                          # signed release APK, installed with adb
scripts/build-server.sh x86_64-unknown-linux-musl   # the Linux sync server (see docs/SYNC.md)
```

Tests:

```sh
npm run check                                       # Svelte and TypeScript
npm test                                            # interface rules (game table, playmat, filters…)
cd src-tauri && cargo test                          # backend, offline
cd src-tauri && cargo test -- --include-ignored     # also the tests that call Scryfall
scripts/test-sync.sh                                # sync, against a local sync server
```

GitHub can build everything too, without installing anything, and a version tag makes a release:
[`docs/RELEASING.md`](docs/RELEASING.md) (Android signing included).

One optional Cargo feature, `ratadrabik`, adds proxy sheets for Ratadrabik of Urborg's 2/2 Zombie copies
(the author's own deck); release builds leave it out.

## How it is made

- [Tauri 2](https://tauri.app): a Rust backend with SQLite, and a [SvelteKit](https://svelte.dev) interface
  (Svelte 5, TypeScript). One code base for Android, Linux and Windows.
- Card data and images come from Scryfall and are cached on the device; EDHREC and Commander Spellbook
  answers are cached too.
- The sync server exists twice with the same rules: in Rust (axum) for Linux, and in plain PHP for web hosts.

| Path | What |
| --- | --- |
| `src-tauri/src/` | The backend: database and migrations, Scryfall client, import, decks, stats, proxies and PDF, sync |
| `src/lib/` | The screens, and the pure rules behind them (`table.ts`, `playmat.ts`, `grouping.ts`…, tested) |
| `sync-core/` | The sync format and conflict rules, shared by the app and the Linux server |
| `server/` | The sync server for Linux, with its systemd service and installer |
| `server-php/` | The sync server for web hosts (PHP and SQLite) |
| `scripts/` | Android builds, the sync servers' builds and tests, icons |
| `docs/` | Local set-up, sync servers, GitHub builds and releases |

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
