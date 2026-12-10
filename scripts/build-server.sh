#!/usr/bin/env bash
# Builds the sync server for flavros (Raspberry Pi, 64-bit OS) as one static file.
# Once, before the first build:  rustup target add aarch64-unknown-linux-musl
# 32-bit Pi OS instead:          rustup target add armv7-unknown-linux-musleabihf
#                                scripts/build-server.sh armv7-unknown-linux-musleabihf
set -euo pipefail
cd "$(dirname "$0")/../server"
target=${1:-aarch64-unknown-linux-musl}
cargo build --release --target "$target" --config "target.$target.linker=\"rust-lld\""
bin=target/$target/release/deckbuilder-server
ls -lh "$bin"
echo
echo "Copy it to flavros and (re)start the service:"
echo "  scp $PWD/$bin flavros:/tmp/"
echo "  ssh flavros 'sudo install -m 755 /tmp/deckbuilder-server /usr/local/bin/ && sudo systemctl restart deckbuilder-sync'"
