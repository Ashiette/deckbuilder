#!/usr/bin/env bash
# Builds the Khonsu sync server for Linux as one static file, and packs it with its installer:
#     scripts/build-server.sh [target]        default target: aarch64-unknown-linux-musl (64-bit ARM)
# Targets (once each: rustup target add <target>):
#     x86_64-unknown-linux-musl         PCs and most rented servers (uname -m says x86_64)
#     aarch64-unknown-linux-musl        Raspberry Pi with a 64-bit OS, ARM servers (aarch64)
#     armv7-unknown-linux-musleabihf    Raspberry Pi with a 32-bit OS (armv7l)
# Result: dist/khonsu-sync-server_<version>_linux-<arch>.tar.gz (VERSION=... sets <version>),
# holding deckbuilder-server, deckbuilder-sync.service, install.sh and README.md.
set -euo pipefail
cd "$(dirname "$0")/.."
target=${1:-aarch64-unknown-linux-musl}
case "$target" in
  x86_64-*) arch=x86_64 ;;
  aarch64-*) arch=arm64 ;;
  armv7-*) arch=armv7 ;;
  *) arch=$target ;;
esac
version=${VERSION:-$(sed -n 's/^version = "\(.*\)"/\1/p' server/Cargo.toml | head -1)}

(cd server && cargo build --release --target "$target" --config "target.$target.linker=\"rust-lld\"")
bin=server/target/$target/release/deckbuilder-server

name=khonsu-sync-server_${version#v}_linux-$arch
stage=$(mktemp -d)
mkdir "$stage/$name"
cp "$bin" server/deckbuilder-sync.service server/install.sh "$stage/$name/"
cp docs/SYNC.md "$stage/$name/README.md"
mkdir -p dist
tar -C "$stage" -czf "dist/$name.tar.gz" "$name"
rm -rf "$stage"
ls -lh "$bin" "dist/$name.tar.gz"
echo
echo "On the server: tar xzf $name.tar.gz && sudo $name/install.sh"
