#!/usr/bin/env bash
# Packs the Khonsu sync server for web hosts (PHP) as a zip to upload:
#     scripts/package-server-php.sh            (VERSION=... sets the version in the name)
# Result: dist/khonsu-sync-server_<version>_php.zip, holding a khonsu-sync/ folder.
set -euo pipefail
cd "$(dirname "$0")/.."
version=${VERSION:-$(sed -n 's/^version = "\(.*\)"/\1/p' server/Cargo.toml | head -1)}
name=khonsu-sync-server_${version#v}_php
stage=$(mktemp -d)
mkdir "$stage/khonsu-sync"
cp -r server-php/. "$stage/khonsu-sync/"
rm -f "$stage/khonsu-sync/config.php" "$stage/khonsu-sync/data/"*.sqlite*
rm -rf "$stage/khonsu-sync/data/backups"
cp docs/SYNC.md "$stage/khonsu-sync/README.md"
mkdir -p dist
rm -f "dist/$name.zip"
(cd "$stage" && python3 -m zipfile -c "$OLDPWD/dist/$name.zip" khonsu-sync)
rm -rf "$stage"
ls -lh "dist/$name.zip"
