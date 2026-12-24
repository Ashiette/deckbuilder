# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

One interface (SvelteKit in a Tauri 2 shell) for Android, Linux and Windows. Android comes first; phone, tablet
and PC each have their own layouts.

## Users

- **First: Warren, the author.** An experienced Commander player with a paper collection kept in boxes and
  several built decks. When needs conflict, his use wins.
- **Second: his colleagues.** Commander players, French speakers among them, who use the app without sync. They
  must be able to manage without reading documentation, but not at the cost of the first user.
- Anyone else can download it from the Releases page; they are welcome, but do not decide priorities.

Situations: at home with the boxes open, sorting cards or pulling a deck together; browsing and building decks on
the phone, tablet or PC; at the table during a game, with the device shared or lying flat.

## Product Purpose

Khonsu manages a Magic: The Gathering collection and Commander decks. It replaces ManaBox for its author. It
answers three questions:

1. What cards do I own, and where are they?
2. Can I build this deck with what I have?
3. Who's winning?

It succeeds when what the app says matches the physical cards, and when a deck can be planned, gathered, played
and logged without leaving it.

## Positioning

- **It knows where each physical card is.** Every copy has a place: a box, a deck, or a proxy standing in. A
  decklist therefore shows what can really be built today, not only what is owned.
- **It belongs to its user.** No account, analytics or advertising. Data stays on the devices and works offline
  once cached; sync goes only through a server the user hosts.
- **From collection to table in one app.** Collection, deck building, proxies, life counter, game history and a
  solo playmat share the same decks and cards.

## Operating Context

- Five tabs: Home, Collection, Decks, Build, Lists. Import, Sync, backup and preferences are in Settings.
- Cards come in from ManaBox's binder CSV, and from decklists as text, files or links (Archidekt, Moxfield, EDHREC).
- Card data, pictures and prices come from Scryfall; suggestions from EDHREC; combos from Commander Spellbook.
  Cardmarket is only opened as a link, never called.
- Proxies are printed on A4 at real card size, then cut.
- Games are played with two to six players, in several modes; the game in progress is saved after every change.

## Capabilities and Constraints

- **Offline first:** a screen must work with cached data and say plainly when something needs the network.
- **The list and the cards are separate:** a decklist is what the deck asks for; copies are where the cards
  physically are. Adding to a list never moves a card, and + on a suggestion never asks where the card is.
- **Status words:** Here, Proxy, In a box, In another deck, Missing. Basic lands are tracked only in decks.
- **Brackets:** the bracket shown is the one aimed for, or higher when the cards require it. Browsing never changes it.
- **Undo:** changes to cards and decks are undoable steps wherever possible.
- **Card pictures are never cropped or altered** by the app or in print; art-only views use Scryfall's own art crops.
- **Languages:** English and French, one file per language (`docs/TRANSLATING.md`); French is longer and
  impersonal in style. Card names are shown in French where a French printing exists.
- **Back** (gesture, swipe or button) goes to the parent screen and never closes the app by surprise.
- Sizes to design for: phones from 360 px wide, phone sideways, tablet, PC with keyboard.
- Licence: GPL-3.0-or-later.

Undecided:

- **Minimum Android version.** The README and the build say Android 7; the project notes say Android 12.
- Online play with friends: wanted later, not designed.

## Brand Commitments

- Public name: "Khonsu : MTG Commander Deckbuilder", "Khonsu" for short. "deckbuilder" is only the internal name.
- Khonsu is the Egyptian god of the moon and protector of travellers. The icon is a crescent moon with a rising
  spark and a ring (sources in `src-tauri/icons/source/`).
- Voice: plain, short and factual. It says what happened and what did not.
- Visual decisions already made are recorded in `shots/mockups/OPEN-QUESTIONS.md`, the reference for the interface.

## Evidence on Hand

- `README.md`, `docs/SYNC.md`, `docs/RELEASING.md`, `docs/TRANSLATING.md`.
- Mock-ups and decisions in `shots/mockups/`.
- Not available, never to be invented: user numbers, testimonials, reviews, press.

## Product Principles

1. **The physical card is the truth.** Never show a card as available, moved or owned unless it is.
2. **Fast for the person who uses it daily.** Fewer questions, sensible defaults, several items at once, Undo
   instead of confirmations.
3. **Nothing leaves the device without a reason the user chose.**
4. **One set of cards and decks everywhere.** A change in one place shows in all the others.
5. **Readable by a colleague on first use.** Plain words, no knowledge of the code or of sync needed.

## Accessibility & Inclusion

Target: **WCAG 2.2 AA** for new and changed screens. The existing screens have not been audited against it.

Already in place and to be kept: interface size setting, reduced animations (system setting or the app's own),
dark text on light accents, keyboard use on the PC.
