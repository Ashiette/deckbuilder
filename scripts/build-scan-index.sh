#!/usr/bin/env bash
# Rebuilds the scanner's card list, scan-core/data/cards.scan, from Scryfall: run it before a release so
# the app comes with the newest sets (it can also learn them by itself: "Learn the newer cards").
# The first run downloads the small picture of every printing (about 1.5 GB, an hour or more);
# the next ones only what is new. Everything downloaded stays in src-tauri/target/scan (not in git).
set -euo pipefail

cd "$(dirname "$0")/.."
WORK=src-tauri/target/scan
UA="Khonsu-dev/0.1"
mkdir -p "$WORK/small"

URL=$(curl -sf -A "$UA" -H "Accept: application/json" https://api.scryfall.com/bulk-data/default-cards \
  | python3 -c 'import json,sys; print(json.load(sys.stdin)["jsonl_download_uri"])')
DAY=$(basename "$URL" | sed -E 's/.*-([0-9]{4})([0-9]{2})([0-9]{2})[0-9]*\.jsonl\.gz/\1-\2-\3/')
echo "Card list of $DAY…"
curl -sf -A "$UA" -o "$WORK/cards.part" "$URL"
mv "$WORK/cards.part" "$WORK/cards.jsonl.gz"

(cd scan-core && cargo build --release --bin build-index)
BUILD=scan-core/target/release/build-index
"$BUILD" --missing "$WORK/cards.jsonl.gz" "$WORK/small" > "$WORK/missing.cfg"
N=$(grep -c '^url' "$WORK/missing.cfg" || true)
echo "$N pictures to download…"
# A picture that cannot be had is left out of the list (counted at the end), not fatal.
[ "$N" = 0 ] || curl -sf --parallel --parallel-max 10 --retry 3 --remove-on-error -A "$UA" -K "$WORK/missing.cfg" || true
"$BUILD" "$WORK/cards.jsonl.gz" "$WORK/small" "$DAY" scan-core/data/cards.scan
