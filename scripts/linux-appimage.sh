#!/usr/bin/env bash
# Builds the Linux app as one file: dist/Khonsu_<version>_x86_64.AppImage
#     scripts/linux-appimage.sh              Warren's build (with Ratadrabik's Zombie copies)
#     FEATURES= scripts/linux-appimage.sh    a build to share (as the GitHub releases)
#     scripts/linux-appimage.sh --pack       packs the program built last time again
# An AppImage runs on systems as recent as the one it was built on: one made here runs here and on other
# up-to-date distributions; for older ones, use the one GitHub builds (Ubuntu 24.04).
# The packing tools come from GitHub the first time, into src-tauri/target/tools (not in git).
set -euo pipefail
cd "$(dirname "$0")/.."
features=${FEATURES-ratadrabik}
tools=$PWD/src-tauri/target/tools
export XDG_CACHE_HOME=$tools
export APPIMAGE_EXTRACT_AND_RUN=1 # no FUSE needed to run the tools
export NO_STRIP=true              # the tools' own strip is too old for today's libraries; ours is stripped by cargo
export ARCH=x86_64
export LDAI_RUNTIME_FILE=$tools/runtime-x86_64 # the AppImage's start-up part, kept instead of fetched each time

mkdir -p "$tools" dist
[ -s "$LDAI_RUNTIME_FILE" ] || {
  curl -fsSL -o "$LDAI_RUNTIME_FILE.part" https://github.com/AppImage/type2-runtime/releases/download/continuous/runtime-x86_64
  mv "$LDAI_RUNTIME_FILE.part" "$LDAI_RUNTIME_FILE"
}

# Without patchelf on this PC, the packing tool's own is used (it is there after Tauri's first download).
own_patchelf() {
  command -v patchelf >/dev/null && return 1
  local deploy
  deploy=$(find "$tools/tauri" -name 'linuxdeploy-*.AppImage' ! -name '*plugin*' 2>/dev/null | head -1)
  [ -n "$deploy" ] || return 1
  if [ ! -x "$tools/linuxdeploy/usr/bin/patchelf" ]; then
    rm -rf "$tools/unpack" "$tools/linuxdeploy" && mkdir -p "$tools/unpack"
    (cd "$tools/unpack" && env -u APPIMAGE_EXTRACT_AND_RUN "$deploy" --appimage-extract >/dev/null)
    mv "$tools/unpack/squashfs-root" "$tools/linuxdeploy" && rmdir "$tools/unpack"
  fi
  mkdir -p "$tools/bin"
  ln -sf "$tools/linuxdeploy/usr/bin/patchelf" "$tools/bin/patchelf"
  PATH=$tools/bin:$PATH
}
version=$(scripts/version.sh) # the latest tag's, shown in Settings and in the file's name
config=(--config "{\"version\":\"$version\"}")
bundle() { npx tauri bundle "${config[@]}" --bundles appimage ${features:+--features "$features"}; }

[ "${1:-}" = --pack ] || npx tauri build "${config[@]}" --no-bundle ${features:+--features "$features"}
rm -f src-tauri/target/release/bundle/appimage/*.AppImage
own_patchelf || true
bundle || { own_patchelf && bundle; } || {
  echo "Packing failed. To see why: npx tauri bundle --verbose --bundles appimage" >&2
  exit 1
}

file=dist/Khonsu_${version}_x86_64.AppImage
mv -f src-tauri/target/release/bundle/appimage/*.AppImage "$file"
ls -lh "$file"
