#!/usr/bin/env bash
# End-to-end sync test: starts the sync server on this computer (throwaway data and token),
# runs the app's sync code against it, then stops the server.
set -euo pipefail
cd "$(dirname "$0")/.."

(cd server && cargo build --quiet)
data=$(mktemp -d)
token=test-token-$RANDOM-$RANDOM-$RANDOM
port=$((20000 + RANDOM % 20000))
# Two servers: the second stands for one that lost its data.
for p in $port $((port + 1)); do
  mkdir -p "$data/$p"
  DECKBUILDER_LISTEN=127.0.0.1:$p DECKBUILDER_TOKEN=$token DECKBUILDER_DATA=$data/$p \
    server/target/debug/deckbuilder-server &
done
trap 'kill $(jobs -p) 2>/dev/null; rm -rf "$data"' EXIT
sleep 1

cd src-tauri
DECKBUILDER_TEST_SERVER=http://127.0.0.1:$port DECKBUILDER_TEST_SERVER2=http://127.0.0.1:$((port + 1)) \
  DECKBUILDER_TEST_TOKEN=$token \
  cargo test --features sync --test sync_server -- --include-ignored "$@"
