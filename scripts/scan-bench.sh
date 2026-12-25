#!/usr/bin/env bash
# How well the scanner recognises cards, on photos made from Scryfall's pictures (easy, normal, hard):
#     scripts/scan-bench.sh            # after scripts/build-scan-index.sh
#     scripts/scan-bench.sh --misses   # also lists every mistake
# Needs python with opencv. The photos are made once and kept in src-tauri/target/scan.
set -euo pipefail

cd "$(dirname "$0")/.."
WORK=src-tauri/target/scan
[ -f "$WORK/cards.jsonl.gz" ] || { echo "Run scripts/build-scan-index.sh first."; exit 1; }
[ -d "$WORK/french" ] || python3 scan-core/train/samples.py "$WORK/cards.jsonl.gz" "$WORK"
[ -f "$WORK/photos/photos.json" ] || python3 scan-core/train/photos.py "$WORK/png" "$WORK/small" "$WORK/photos"
[ -f "$WORK/photos-fr/photos.json" ] || python3 scan-core/train/photos.py "$WORK/french" "$WORK/small" "$WORK/photos-fr"
[ -f "$WORK/photos-none/photos.json" ] || python3 scan-core/train/photos.py --none "$WORK/small" "$WORK/photos-none"
(cd scan-core && cargo build --release --bin scan-bench --bin scan-tables)
BENCH=scan-core/target/release/scan-bench
echo "== Cards"; "$BENCH" scan-core/data/cards.scan "$WORK/photos" "$@"
echo "== French cards"; "$BENCH" scan-core/data/cards.scan "$WORK/photos-fr" "$@"
echo "== No card in the frame"; "$BENCH" scan-core/data/cards.scan "$WORK/photos-none" --unknown | tail -4
echo "== Cards it does not know"; "$BENCH" scan-core/data/cards.scan "$WORK/photos" --unknown | tail -3
# Tables with several cards (docs/SCANNING.md says how to make them).
if [ -f "$WORK/tab-b/photos.json" ]; then
  echo "== Several cards on a table: how many, outlined, corners exact, named, named wrongly"
  scan-core/target/release/scan-tables scan-core/data/cards.scan "$WORK/tab-b" | grep "^[0-9]"
fi
