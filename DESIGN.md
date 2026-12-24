---
name: Khonsu
description: A Commander collection and deck manager lit by the art of the commander in front of you.
colors:
  accent: "hsl(280, 80%, 66%)"
  accent-deep: "hsl(298, 80%, 46%)"
  on-accent: "#fff"
  night: "hsl(225, 45%, 5%)"
  night-lifted: "hsl(225, 50%, 13%)"
  glass: "hsla(225, 50%, 22%, 0.42)"
  glass-strong: "hsla(225, 50%, 16%, 0.74)"
  edge: "hsla(225, 60%, 78%, 0.16)"
  text: "hsl(225, 30%, 95%)"
  text-soft: "hsl(225, 18%, 78%)"
  muted: "hsl(225, 14%, 62%)"
  faint: "hsl(225, 14%, 36%)"
  day-accent: "hsl(280, 70%, 44%)"
  day-accent-deep: "hsl(298, 70%, 32%)"
  day-ground: "hsl(225, 40%, 94%)"
  day-ground-lifted: "hsl(225, 45%, 86%)"
  day-glass: "hsla(225, 70%, 98%, 0.78)"
  day-glass-strong: "hsla(225, 55%, 93%, 0.92)"
  day-text: "hsl(225, 45%, 11%)"
  day-muted: "hsl(225, 18%, 36%)"
  win: "#3ddc97"
  danger: "#ff6b74"
  info: "#6fb6e8"
  status-here: "#3ccf9a"
  status-box: "#5aa6cf"
  status-other-deck: "#c9a95e"
  day-win: "hsl(152, 70%, 24%)"
  day-danger: "hsl(352, 65%, 42%)"
  day-info: "hsl(204, 60%, 34%)"
  day-status-here: "hsl(152, 70%, 24%)"
  day-status-box: "hsl(204, 60%, 34%)"
  day-status-other-deck: "hsl(41, 60%, 28%)"
  bracket-1: "#5fb894"
  bracket-2: "#5aa6cf"
  bracket-3: "#c9a95e"
  bracket-4: "#c98a5e"
  bracket-5: "#c46a78"
  bracket-ink: "#1b1b22"
  mana-white: "#f1e6b8"
  mana-blue: "#3d8fd6"
  mana-black: "#6b5a75"
  mana-red: "#d9534a"
  mana-green: "#3f9e5e"
  mana-multicolour: "#d4ad3c"
  mana-colourless: "#a3a6ad"
  buy-first-gold: "#d9b23e"
typography:
  display:
    fontFamily: "Mulish Variable, Mulish, system-ui, sans-serif"
    fontSize: "26px"
    fontWeight: 600
  headline:
    fontFamily: "Mulish Variable, Mulish, system-ui, sans-serif"
    fontSize: "24px"
    fontWeight: 600
    lineHeight: 1.15
  title:
    fontFamily: "Mulish Variable, Mulish, system-ui, sans-serif"
    fontSize: "17px"
    fontWeight: 500
  body:
    fontFamily: "Mulish Variable, Mulish, system-ui, sans-serif"
    fontSize: "15px"
    fontWeight: 400
  control:
    fontFamily: "Mulish Variable, Mulish, system-ui, sans-serif"
    fontSize: "14px"
    fontWeight: 400
  chip:
    fontFamily: "Mulish Variable, Mulish, system-ui, sans-serif"
    fontSize: "13px"
    fontWeight: 400
  label:
    fontFamily: "Mulish Variable, Mulish, system-ui, sans-serif"
    fontSize: "12px"
    fontWeight: 400
rounded:
  thumb: "8px"
  input: "10px"
  control: "12px"
  choice: "14px"
  panel: "22px"
  tabbar: "24px"
  pill: "999px"
  round: "50%"
spacing:
  xs: "4px"
  sm: "6px"
  md: "8px"
  row: "10px"
  lg: "12px"
  xl: "16px"
components:
  button:
    backgroundColor: "{colors.glass-strong}"
    textColor: "{colors.text}"
    rounded: "{rounded.control}"
    padding: "0.5rem 0.9rem"
  button-primary:
    backgroundColor: "{colors.accent}"
    textColor: "{colors.on-accent}"
    rounded: "{rounded.control}"
    padding: "0.5rem 0.9rem"
  button-round:
    backgroundColor: "{colors.glass-strong}"
    textColor: "{colors.text}"
    rounded: "{rounded.round}"
    size: "44px"
  input:
    backgroundColor: "{colors.glass-strong}"
    textColor: "{colors.text}"
    rounded: "{rounded.input}"
    padding: "0.45rem 0.6rem"
  pill:
    backgroundColor: "{colors.glass-strong}"
    textColor: "{colors.text}"
    typography: "{typography.chip}"
    rounded: "{rounded.pill}"
    padding: "4px 12px"
  pill-selected:
    textColor: "{colors.accent}"
    typography: "{typography.chip}"
    rounded: "{rounded.pill}"
    padding: "4px 12px"
  panel:
    backgroundColor: "{colors.glass}"
    textColor: "{colors.text}"
    rounded: "{rounded.panel}"
  list-panel:
    backgroundColor: "{colors.glass-strong}"
    textColor: "{colors.text}"
    rounded: "{rounded.panel}"
    padding: "12px 14px"
  tab-bar:
    backgroundColor: "{colors.night-lifted}"
    textColor: "{colors.muted}"
    rounded: "{rounded.tabbar}"
    height: "66px"
  bracket-hexagon:
    textColor: "{colors.bracket-ink}"
    size: "34px"
---

# Design System: Khonsu

## Overview

**Creative North Star: "The Commander's Moonlit Table"**

A table at night, lit by the commander in front of you. Their art is the light source: it fills the top of the screen, fades into a dark ground, and gives its colours to everything around it. Panels of tinted glass lie on that table and hold the cards, counts and controls. Change the deck and the light changes with it.

The app should feel rich like a game. That richness comes from the art, from depth and from movement: an image that grows into its screen, a page that follows the finger, a panel through which the table shows. It does not come from decorating controls. Buttons and chips stay compact and quiet, so the art keeps its power and a row of ninety-nine cards stays quick to read.

It must never look like a barebones list app, a neon gamer interface, a business dashboard or fake fantasy parchment.

**Key Characteristics:**

- The commander's art colours the whole interface; two hues are computed from it.
- Tinted glass panels with large corners over a dark, softly lit ground. A light theme follows the same rules.
- One filled button per area; selected things are tinted, not filled.
- Dense rows: art thumbnail, name, then values in fixed columns.
- Colours that carry meaning (bracket, mana, win and loss) never follow the art.
- Short, physical movement that disappears when animations are off.

## Colors

Two moving hues over a dark ground, plus a small fixed set of colours that mean something in the game.

The values in the frontmatter are the app's own palette (tint 225, accent 280), used without art or with dynamic colours off. With a commander, only the hues change; `src/lib/palette.ts` keeps saturation and lightness, except that warm accents (330° to 75°) are 8 points lighter, and that a lightness whose text could not be read moves just enough to reach 4.5:1. `npm test` checks this on hues all around the wheel, in both themes.

### Primary

- **Commander's Light** (`accent`, CSS `--a1`): the art's second vivid hue, or a hue derived from its main one. Used for the main button, selected states, links, focus rings and progress bars.
- **Deep Light** (`accent-deep`, `--a2`): the same hue turned 18° and darker. Only the far end of the accent gradient.
- **Filled light** (`--f1` to `--f2`, and `--b1` to `--b2` for the main button): the same two colours, adjusted where needed so that Ink on Light can be read. Always use these, not `--a1`, behind `--on-accent`.
- **Accent on its own tint** (`--soft-text`): the text of selected, tinted things.
- **Ink on Light** (`on-accent`, `--on-accent`): white, or a very dark shade of the accent, whichever changes the accent less.

### Neutral

- **Night Table** (`night`, `--bg`) and **Lit Night** (`night-lifted`, `--bg2`): the ground, a radial glow at the top fading down. Both carry the art's main hue.
- **Glass** (`glass`, `--glass`) and **Thick Glass** (`glass-strong`, `--glass-strong`): panels, and the controls and list panels that need more solidity.
- **Glass Edge** (`edge`, `--edge`): the 1px border of every panel and control, and the line between rows.
- **Text**, **Soft Text**, **Muted**, **Faint** (`--text`, `--text-soft`, `--muted`, `--faint`): content, secondary content, labels and notes, and empty tracks or unticked boxes. Faint is never a text colour.
- The `day-` tokens are the same roles in the light theme.

### Fixed meanings

- **Brackets 1 to 5** (`bracket-1` to `bracket-5`): soft, muted solids with dark numbers, always in a hexagon.
- **Mana** (`mana-*`): the collection's colour bar and every chart of colours.
- **Where a card is:** Here (`status-here`), In a box (`status-box`), In another deck (`status-other-deck`), Missing (`danger`). A proxy uses the accent. In CSS: `--st-here`, `--st-box`, `--st-other`; the light theme has its own darker ones (`day-status-*`).
- **Win**, **Danger**, **Info**: results, errors and removals, neutral marks.
- **Buy First Gold** (`buy-first-gold`): the border of the wishlist's first panel only.

### Named Rules

**The Commander Lights the Room Rule.** Never write an accent or ground colour by hand. Use the CSS variables, and check a new screen with a cool, a warm and a grey commander.

**The Fixed Meaning Rule.** Bracket, mana, status and win or loss colours never follow the art, and are never used as decoration.

**The One Filled Button Rule.** One filled button per area. Everything selected is tinted: 20 to 22% accent behind accent text, with a 55% accent border where it has one.

## Typography

**Display and Body Font:** Mulish Variable (with Mulish, system-ui, sans-serif), bundled with the app.
**Print Font:** Crimson Pro, only for the text drawn on printed token cards.
**Symbols:** Mana font for mana costs and colour identities; Lucide for every other icon.

One rounded, open sans at small, close sizes. Hierarchy comes from weight, colour and position more than from size.

### Hierarchy

- **Display** (600, 26px): totals such as a list's price.
- **Headline** (600, 24px, line-height 1.15): the name over a commander's art, white with a shadow in both themes.
- **Title** (500, 17px): panel headings and the app's name.
- **Body** (400, 15px): card names and row text.
- **Control** (400, 14px): secondary text in sheets, sub-tabs, action buttons.
- **Chip** (400, 13px): pills, chips and short notes.
- **Label** (400, 12px): the second line of a row and status pills. 11px is used for tab names and tally captions; do not go lower for text that must be read.
- **Group label** (12px or less, uppercase, 0.06 to 0.08em): a few group headings in game screens and forms. Not a default heading style.

### Named Rules

**The Longer Language Rule.** French is longer than English. Every label must fit in French at 360px wide, by wrapping or by a shorter word, before it is cut with an ellipsis.

## Layout

Four window sizes, set in `src/lib/size.svelte.ts`:

- **Phone** (under 600px wide): one column, app bar on top, floating bar of five tabs at the bottom. Content padding 14px.
- **Phone sideways** (600px or wider, under 500px high): two panes, and the bottom bar in a single row.
- **Tablet** (600 to 899px): a narrower PC, not a wider phone. Top bar and two panes.
- **PC** (900px and wider): top bar, a main column with a side panel, and three columns for a deck. Content padding 20px.

Home is limited to 760px in one column and 1320px in two; a deck's build screen to 1500px. Interface size (90 to 125%) scales everything.

Gaps are 8 or 10px inside rows and groups, 6px between small chips, 12px between larger parts. A deck's card row is a grid: 62px art, the name, 78px mana cost, 76px status. Fixed columns make a long list readable by scanning down.

Floating bars and selection bars need room under the last row. Allow for the phone's safe areas on every edge a screen touches.

## Elevation & Depth

Depth is layered: art at the back, the lit ground, glass panels, then bars, then sheets. Transparency and tint do most of the work; shadows support them.

### Shadow Vocabulary

- **Panel, dark** (`0 10px 30px rgba(0, 0, 0, 0.4)`): under glass panels.
- **Panel, light** (`0 6px 18px hsla(225, 40%, 25%, 0.1), 0 1px 2px hsla(225, 40%, 25%, 0.08)`): softer, tinted with the ground's hue.
- **Bottom bar** (`0 -6px 24px rgba(0, 0, 0, 0.35)`): the phone's floating tab bar.
- **Glow** (`0 0 14px var(--glow)`, 10 to 18px in use): the logo, the current tab and a few live or active marks.

Glass blurs what is behind it by 18px. While a page moves under the finger the blur is dropped, and on the Linux PC app it is replaced by Thick Glass.

### Named Rules

**The Rare Glow Rule.** Glow marks what is active or alive now: the current tab, the player whose turn it is. It never decorates an ordinary button, chip or panel.

**The Readable Glass Rule.** Glass holds panels resting on the ground. A bar that content scrolls under is almost opaque.

## Shapes

Large, soft corners outside, smaller ones inside: panels and sheets 22px (sheets rise with 24px top corners on the phone), the tab bar 24px, choices 14px, buttons 12px, inputs 10px, thumbnails 8px. Chips, segmented choices and status marks are full pills. Icon buttons are circles.

The **hexagon** belongs to brackets alone. A deck's row can end in that same shape.

Card pictures keep the real card's rounded corners and are never cropped. Views that show only the art use Scryfall's art crop.

## Components

### Buttons

Compact and quiet, giving slightly under the finger.

- **Default:** Thick Glass, Glass Edge border, 12px corners, padding 0.5rem 0.9rem.
- **Primary:** a 135° gradient from accent to deep accent, both mixed 80% with the ground so it does not shine; no border.
- **Round:** 44px circle with an icon; 36px inside lists.
- **Danger:** a default button with danger-coloured text, never filled.
- **States:** pressed scales to 0.97; focus is a 2px accent outline, 1px away; disabled is 50% opacity.

### Chips and segmented choices

- **Pill:** Thick Glass, 13px, padding 4px 12px. Selected: tinted.
- **Deck chip:** a pill that starts with a 26px round piece of commander art.
- **Segmented choice:** one pill-shaped track with 3px padding; the chosen part is tinted and weight 600.
- **Status pill:** 12px, a border and text in the same status colour, with no fill. The word is always written.

### Panels and rows

- **Glass panel:** Glass, 22px corners, Glass Edge, blur and panel shadow. Holds one subject.
- **List panel:** Thick Glass, padding 12px 14px: a header with a 40px icon or art square, title, summary and round buttons, then rows.
- **Row:** 56 by 40px art, name, a small second line, a value on the right, a thin line above. Selected: 12% accent with a 2px inner accent ring.

### Inputs

Thick Glass, Glass Edge, 10px corners; search fields are pills with a leading icon. Checkbox squares are 26px and fill with the accent gradient when ticked; switches are 46 by 28px.

### Navigation

- **Phone:** a floating bar 66px high, 12px from the edges, with icon and 11px name. The current tab's icon sits on the accent gradient with a glow.
- **Tablet and PC:** one opaque top bar with 20px corners: logo, tabs, search, Settings.
- Tabs and sub-tabs can be swiped on touch screens. Back always goes to the parent screen.

### Sheets

From the bottom on the phone with a grab handle; a centred dialog from 900px. A 45% black shade behind; tapping it, dragging down, Back or Esc closes. The main action comes first.

### Commander header (signature)

The commander's art across the top, fading into the ground. On it: a round back button, the name in white with a shadow, a line of facts, and the bracket hexagon. Opening a deck grows its art from the row into this header.

### Bracket hexagon (signature)

A solid hexagon in the bracket's colour with a bold dark number, 34px by default. It travels with the art when a deck opens.

### Game table and playmat (signature)

Always dark, full screen. Each player's panel takes its commander's colours, life is the largest thing on screen, and the active player glows. The playmat uses the blurred commander art as its mat.

### Motion

Movement shows where things come from. Screens and panels take 200 to 280ms on `cubic-bezier(0.2, 0.8, 0.2, 1)` or ease; small states take 150 to 200ms. Pictures fade in over 240ms. System reduced motion, or Settings › Animations › Off, removes it.

## Do's and Don'ts

### Do:

- **Do** let the commander's art be the strongest thing on the screen, and give a new screen art when a deck or a card is its subject.
- **Do** use the CSS variables from `src/lib/palette.ts` for every colour that is not a fixed meaning.
- **Do** reuse the shared classes in `src/app.css` (`.glass`, `.lpanel`, `.lrow`, `.pill`, `.seg`, `.chk`, `.round`) before writing new ones.
- **Do** write a status as a word as well as a colour.
- **Do** check new screens in dark and light, in French, at 360, 412 and 800px wide, at 880 by 400, and on the PC.
- **Do** reach 4.5:1 contrast for text and 3:1 for large text and control marks (WCAG 2.2 AA), whatever the commander's hue.
- **Do** make main touch targets 44px.

### Don't:

- **Don't** show plain rows and default controls: no barebones list app.
- **Don't** put glow, saturated fills or loud effects on ordinary controls: no neon gamer interface.
- **Don't** build white cards and charts without art: no business dashboard.
- **Don't** use paper textures, ornate frames or medieval lettering: no fake fantasy parchment.
- **Don't** crop, tint or draw on a card picture.
- **Don't** theme charts of colours, brackets or results with the commander's hues.
- **Don't** use a hexagon for anything but a bracket.
- **Don't** animate blur, or run endless animations in lists or tabs kept open.
