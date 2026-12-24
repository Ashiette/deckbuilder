# The card scanner

The scanner recognises a Magic card with the camera or from a photo, says which printing it is, and adds it to a
box. It works **offline**: no picture leaves the device. The code is in `scan-core/` (no Tauri in it), the app's side
in `src-tauri/src/scan.rs`, the screen in `src/lib/ScanView.svelte`, the rules for counting cards in `src/lib/scan.ts`.

## What is printed on a card, and when

"The number identifies the card" is only true of recent cards:

| Years | Bottom of the card | What identifies the printing |
| --- | --- | --- |
| 1993 to 1998 | artist, sometimes a year | nothing: only the art, the frame, the border, the set symbol, the year |
| 1998 (Exodus) to 2014 | `™ & © 1993–2009 Wizards … 49/62` | a number, no set code: the set comes from the symbol and the year |
| 2014 (Magic 2015) to 2023 | `168/269 U` / `M15 • EN ARTIST` | set + number + language |
| since 2023 | `R 0192` / `SOC • EN ARTIST` | the same, without the total |

Traps: a foil has `★` instead of `•` (only since 2015); The List reprints keep the first printing's number and add a
small planeswalker mark at the bottom left; stamped promos keep the ordinary card's number; World Championship decks
copy the original number with a gold border. And the print is about a millimetre high: on a blurred picture nobody can
read it. So the picture finds the card, and the small print chooses between its printings.

## How it works

1. **Where is the card?** `outline.rs` finds straight lines near the frame on the screen, then anywhere, tilted.
   `sides.rs` (network of our own) then places each of the four sides exactly.
2. **Which card?** `look.rs` (network of our own) turns the picture into 256 yes/no answers, compared with those of
   every printing (`index.rs`, about 108,000 sides). Under `SURE` the card is known; between `SURE` and `MAYBE` the
   title must agree; over it, the scanner says nothing rather than guess.
3. **Which printing?** `which_printing` in `lib.rs` weighs clues: how alike the picture is, the number, the set code and
   the year read at the bottom (`reader.rs`, `text.rs`), the set symbol (`symbols.rs`), the border's colour, The List's
   mark. It says "exact" only when one printing is clearly ahead; if not, the screen offers the others.
4. **Foil?** `signs.rs` looks for the star. Before 2015 nothing is printed: the screen lets you say it.

The lamp is taken out of the picture before step 2 (its colour, haze, the slope of its light), so a card looks the same
under a candle and in daylight. Reading is the slow part: lines are read one by one, only while there is a doubt.

The camera sends quick looks (card well in the frame) and a thorough one when a quick one finds nothing. The first picture
of a card only names it, the next one reads its small print; a card counts when two pictures agree. **A card already in the
list is never added again by itself**: the screen says so, and a tap on the picture adds a copy.

## The files in `scan-core/data`

| File | What | Made by |
| --- | --- | --- |
| `cards.scan` | every paper printing and its fingerprint (no pictures) | `scripts/build-scan-index.sh` |
| `look.bin` | the fingerprint's network | `train/views.py`, `train/look.py` |
| `sides.bin` | the four sides' networks | `train/photos.py`, `train/sides.py` |
| `star.bin`, `mark.bin` | the foil star, The List's mark | `train/signs.py` |
| `symbols.bin` | the set symbols' outlines | `src/bin/build-symbols.rs` |
| `reader.onnx` | reads printed text: PaddleOCR `en_PP-OCRv4_rec`, Apache 2.0 (`LICENSE-reader`) | not ours |

**New sets** need no training: `scripts/build-scan-index.sh` before a release, or "Learn the newer cards" in the app.
**A new `look.bin`** changes every fingerprint: rebuild `cards.scan` right after (an index made with another network is
refused, and the app falls back to its own).

## Training

Everything is written with numpy and OpenCV, no other library, and runs on a PC without a graphics card. From
`src-tauri/target/scan` (git-ignored, where `build-scan-index.sh` puts the pictures):

```sh
T=../../../scan-core/train
python3 $T/views.py pack small look && python3 $T/views.py clean look            # every card, small
for s in $(seq 1 11); do python3 $T/views.py make look 0 200000 1 $s & done; wait   # 11 bad photos of each
HIDDEN=512 python3 $T/look.py look cards.jsonl.gz ../../../scan-core/data/look.bin 10000   # about half an hour
python3 $T/photos.py <folder of large pictures> small photos-x 5                 # test photos, true corners known
SCENES=<folder of pictures of surfaces> PER=6 python3 $T/photos.py <large pictures> small photos-y 6   # scenes and lights
TIMES=5 python3 $T/sides.py ../../../scan-core/data/sides.bin photos-x photos-y    # about 4 minutes
python3 $T/signs.py foil ../../../scan-core/data/star.bin cards.jsonl.gz <folders of scans>   # and `list` for mark.bin
scan-bench cards.scan photos-x --clues=x.clues; python3 $T/rank.py x.clues       # WEIGHTS in lib.rs
```

## Measuring

`scripts/scan-bench.sh`, or the programs in `scan-core/src/bin`: `scan-bench` (test photos; `--unknown` takes the cards
out of the index first, so every answer is a false alarm), `scan-real` (real photos), `scan-far` (to choose `SURE` and
`MAYBE`), `scan-time`. `cargo test --release` in `scan-core` runs the offline tests.

Results on 2026-12-24. The last two sets were made from 400 cards never used for tuning, and measured once:

| Photos | Card right | Edition right | Foil sign read / wrong |
| --- | --- | --- | --- |
| Made from scans: easy to hard, sleeved, skewed, dim (1,602) | 99.9 % | 98.7 % | 96 % / 1.4 % |
| Made from scans, in scenes: wood, cloth, carpets, playmats, binder pages, a hand; bulb, candle, neon, coloured lamps, shadow, haze, light from behind (1,600) | 99.2 % | 96.4 % | 93 % / 2.3 % |
| Real photos from other projects (303 of 101 cards) | 96.7 % | 98.2 % (215 of the 219 whose set is known) | not known |

The worst light is a candle (card 96.9 %, edition 91.2 %), the worst place a hand with fingers over the card (97.6 %, 91.9 %).
Every printing's clean picture was used to train the fingerprint, as it is in the index; cards whose names were kept out of
the training are found as well as the others. On a PC a first look takes about 10 ms, a full reading about 35 ms.
**The phone's own camera has not been measured.**

## What it cannot do

- Tell foils from before 2015 (nothing is printed), or read the star on a blurred picture: it then says nothing.
- Tell apart printings that are the same to the eye: Alpha and Beta without a sharp corner, Collectors' Edition fronts,
  World Championship decks of two players, promos identical to the set's card. It offers the list.
- See a card half hidden under others, or turned more than about 35 degrees in the frame.

## Where the ideas come from

[tmikonen, magic card detector](https://tmikonen.github.io/quantitatively/2020-01-01-magic-card-detector),
[Yet Another Magic Card Recognizer](https://github.com/ForOhForError/Yet-Another-Magic-Card-Recognizer),
[hj3yoo, mtg_card_detector](https://github.com/hj3yoo/mtg_card_detector),
[LauriHursti, visions](https://github.com/LauriHursti/visions),
[Building an MTG scanner](https://capsncrunch.github.io/articles/mtg-scanner.html),
[MTG Wiki, information below the text box](https://mtg.wiki/page/Information_below_the_text_box),
[ocrs](https://github.com/robertknight/ocrs) (its engine `rten` runs the text model). No code was copied from them.
