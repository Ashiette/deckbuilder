#!/usr/bin/env bash
# End-to-end sync test: starts two sync servers on this computer (throwaway data and token), runs
# the app's sync code against them, then stops them. The second stands for one that lost its data.
#     scripts/test-sync.sh            the Linux server (server/)
#     SERVER=php scripts/test-sync.sh the web-host server (server-php/), with this computer's PHP
#                                     (php and php-sqlite installed)
set -euo pipefail
cd "$(dirname "$0")/.."

data=$(mktemp -d)
token=test-token-$RANDOM-$RANDOM-$RANDOM
port=$((20000 + RANDOM % 20000))
trap 'kill $(jobs -p) 2>/dev/null; rm -rf "$data"' EXIT
if [ "${SERVER:-rust}" = php ]; then
  for p in $port $((port + 1)); do
    cp -r server-php "$data/$p"
    rm -f "$data/$p/config.php"
    printf "<?php return ['token' => '%s'];\n" "$token" > "$data/$p/config.php"
    # index.php as router: every address goes to it, as with the .htaccess rewrite.
    php -S 127.0.0.1:$p -t "$data/$p" "$data/$p/index.php" >/dev/null 2>&1 &
  done
else
  (cd server && cargo build --quiet)
  for p in $port $((port + 1)); do
    mkdir -p "$data/$p"
    DECKBUILDER_LISTEN=127.0.0.1:$p DECKBUILDER_TOKEN=$token DECKBUILDER_DATA=$data/$p \
      server/target/debug/deckbuilder-server &
  done
fi
sleep 1

cd src-tauri
DECKBUILDER_TEST_SERVER=http://127.0.0.1:$port DECKBUILDER_TEST_SERVER2=http://127.0.0.1:$((port + 1)) \
  DECKBUILDER_TEST_TOKEN=$token \
  cargo test --test sync_server -- --include-ignored "$@"
