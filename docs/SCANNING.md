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

1. **Where are the cards?** `find.rs`, two networks of our own. The first sees the whole picture, small, cut in a grid:
   each point says whether it shows a card, and where that card's four corners are, even hidden under another card or
   outside the picture. Points that agree make one card. The second looks at each candidate drawn flat and says whether it
   really is a card, whether it is upside down, and how far off its corners are: what is not a card stops here. Where two
   cards cross, the one that is seen there is on top; only what shows of a card is used afterwards, and an outline of which almost nothing shows is dropped. `sides.rs` (network of
   our own) then places the sides that can be seen exactly.
2. **Which card?** `look.rs` (network of our own) turns the picture into 256 yes/no answers, compared with those of
   every printing (`index.rs`, about 108,000 sides). Under `SURE` the card is known; between `SURE` and `MAYBE` the
   title must agree; over it, the scanner says nothing rather than guess. A partly covered card has its own network
   (`covered`), which answers from the points that show; its hidden sides are moved a little to find where they fit best.
3. **Which printing?** `which_printing` in `lib.rs` weighs clues: how alike the picture is, the number, the set code and
   the year read at the bottom (`reader.rs`, `text.rs`), the set symbol (`symbols.rs`), the border's colour, The List's
   mark. It says "exact" only when one printing is clearly ahead; if not, the screen offers the others.
4. **Foil?** `signs.rs` looks for the star. Before 2015 nothing is printed: the screen lets you say it.

The lamp is taken out of the picture before step 2 (its colour, haze, the slope of its light), so a card looks the same
under a candle and in daylight. Reading is the slow part: lines are read one by one, only while there is a doubt.

Each picture has a reading budget (`Effort::read`): the cards nearest the middle that are not counted yet are read first,
the others wait for the next picture, and a card already counted is only located. The screen (`Watcher` in `scan.ts`)
follows every card from one picture to the next; one counts when two pictures agree. **A card already in the list is never
added again by itself**: its outline says so, and a tap on it adds a copy.

## The files in `scan-core/data`

| File | What | Made by |
| --- | --- | --- |
| `cards.scan` | every paper printing and its fingerprint (no pictures) | `scripts/build-scan-index.sh` |
| `look.bin` | the fingerprint's network | `train/views.py`, `train/look.py` |
| `find.onnx`, `fit.onnx` | the networks that find the cards | `train/tables.py`, `train/find.py`, `train/fit.py` |
| `cover.bin` | the fingerprint of a partly covered card | `train/cover.py` |
| `sides.bin` | the four sides' networks | `train/photos.py`, `train/sides.py` |
| `star.bin`, `mark.bin` | the foil star, The List's mark | `train/signs.py` |
| `symbols.bin` | the set symbols' outlines | `src/bin/build-symbols.rs` |
| `reader.onnx` | reads printed text: PaddleOCR `en_PP-OCRv4_rec`, Apache 2.0 (`LICENSE-reader`) | not ours |

**New sets** need no training: `scripts/build-scan-index.sh` before a release, or "Learn the newer cards" in the app.
**A new `look.bin`** changes every fingerprint: rebuild `cards.scan` right after (an index made with another network is
refused, and the app falls back to its own).

## Training

It runs on a PC without a graphics card, and much further on an NVIDIA one: `scripts/train-gpu.sh check`, then the same
commands as below through it (`scripts/train-gpu.sh find.py train tables find.pt 60`, paths from `src-tauri/target/scan`).
It needs `bwrap` and a virtual environment `src-tauri/target/scan/venv-gpu` with numpy, torch and onnx, and gives the
training nothing else of the computer: no network, no home folder. numpy and OpenCV are enough, except for `find.py`, `fit.py` and `cover.py`, which
need PyTorch (`pip install torch onnx`, in a virtual environment: only for training, never in the app). From
`src-tauri/target/scan` (git-ignored, where `build-scan-index.sh` puts the pictures):

```sh
T=../../../scan-core/train
python3 $T/views.py pack small look && python3 $T/views.py clean look            # every card, small
for s in $(seq 1 11); do python3 $T/views.py make look 0 200000 1 $s & done; wait   # 11 bad photos of each
HIDDEN=512 python3 $T/look.py look cards.jsonl.gz ../../../scan-core/data/look.bin 10000   # about half an hour
python3 $T/photos.py <folder of large pictures> small photos-x 5                 # test photos, true corners known
SCENES=<folder of pictures of surfaces> PER=6 python3 $T/photos.py <large pictures> small photos-y 6   # scenes and lights
for k in $(seq 14); do SMALL=small SURF=surfaces python3 $T/tables.py shard tables/t_$k.npz 3000 $k 256 320 & done; wait   # simulated tables
SMALL=small SURF=other-surfaces python3 $T/tables.py shard tables/check.npz 1200 999 256 320
python3 $T/find.py train tables find.pt 60 && python3 $T/find.py export find.pt ../../../scan-core/data/find.onnx
python3 $T/fit.py train tables fit.pt 40 && python3 $T/fit.py export fit.pt ../../../scan-core/data/fit.onnx
python3 $T/cover.py look cards.jsonl.gz ../../../scan-core/data/look.bin ../../../scan-core/data/cover.bin 45   # after look.bin
SMALL=small BIG=<large pictures> SURF=other-surfaces python3 $T/tables.py photos tab-x 600 1   # tables to measure
TIMES=5 python3 $T/sides.py ../../../scan-core/data/sides.bin photos-x photos-y    # about 4 minutes
python3 $T/signs.py foil ../../../scan-core/data/star.bin cards.jsonl.gz <folders of scans>   # and `list` for mark.bin
scan-bench cards.scan photos-x --clues=x.clues; python3 $T/rank.py x.clues       # WEIGHTS in lib.rs
```

## Measuring

`scripts/scan-bench.sh`, or the programs in `scan-core/src/bin`: `scan-bench` (test photos; `--unknown` takes the cards
out of the index first, so every answer is a false alarm), `scan-tables` (tables with several cards; `--far` to choose the
limits in `lib.rs`), `scan-real` (real photos), `scan-time`, `scan-why` (every outline of a picture, and the closest card). `cargo test --release` in `scan-core` runs the offline tests.

Results on 2026-12-25. The simulated tables and the first two sets of photos were made from 400 cards never used for tuning.

| One card in the picture | Card right | Edition right | Foil sign read / wrong |
| --- | --- | --- | --- |
| Made from scans: easy to hard, sleeved, skewed, dim (1,602) | 99.8 %, none wrong | 98.9 % | 96 % / 1.5 % |
| Made from scans, in scenes: many surfaces, a hand, all kinds of light (1,600) | 99.3 %, 1 wrong | 97.3 % | 94 % / 1.8 % |
| Real photos from other projects (303 of 101 cards) | 99.0 %, none wrong | the 219 whose set is known | not known |

| Several cards: 600 simulated tables | Outlined | Named right | Named wrong |
| --- | --- | --- | --- |
| Whole cards (827) | 99.8 % | 98.9 % | 0 % |
| More than 60 % shows (417) | 98.6 % | 91.4 % | 0.2 % |
| 35 to 60 % shows (272) | 93.0 % | 59.2 % | 0 % |
| 20 to 35 % shows (355) | 86.5 % | 53.2 % | 0 % |
| 10 to 20 % shows (268) | 63.8 % | 35.1 % | 2.2 % |

- What is not named keeps a dashed outline and is not counted. Cards cut by the picture's edge do as well as covered ones.
- Of 55 tables without a card, none got an outline. On all 600 tables, 121 outlines were not where a card is (mostly
  guesses among cards piled up), and 1.7 % of those got a name.
- Of 286 cards taken out of the index first, 8 got the name of another card (2.8 %).
- One picture is one look: the screen counts a card only when two pictures agree.

Speed on a recent laptop PC (2 threads): one card takes 34 ms, 95 % under 66 ms, the worst of 40 about 70 ms
(up to 118 ms when everything is read); a table of five to ten
cards 80 to 100 ms, the worst 129 ms. **The phone's own camera and its speed have not been measured.**

## What it cannot do

- Tell foils from before 2015 (nothing is printed), or read the star on a blurred picture: it then says nothing.
- Tell apart printings that are the same to the eye: Alpha and Beta without a sharp corner, Collectors' Edition fronts,
  World Championship decks of two players, promos identical to the set's card. It offers the list.
- Name a covered card when neither its title nor enough of its picture shows: it is outlined, and waits.
- Always count the cards of a messy pile right: with less than a third showing, an outline can be missing or invented.
- Find well what looks unlike a card: split cards (two small cards sideways), art cards, some playtest cards.

## Where the ideas come from

[tmikonen, magic card detector](https://tmikonen.github.io/quantitatively/2020-01-01-magic-card-detector),
[Yet Another Magic Card Recognizer](https://github.com/ForOhForError/Yet-Another-Magic-Card-Recognizer),
[hj3yoo, mtg_card_detector](https://github.com/hj3yoo/mtg_card_detector),
[LauriHursti, visions](https://github.com/LauriHursti/visions),
[Building an MTG scanner](https://capsncrunch.github.io/articles/mtg-scanner.html),
[MTG Wiki, information below the text box](https://mtg.wiki/page/Information_below_the_text_box),
[ocrs](https://github.com/robertknight/ocrs) (its engine `rten` runs the text model). No code was copied from them.
