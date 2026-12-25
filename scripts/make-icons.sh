#!/usr/bin/env bash
# Makes every app icon (Linux, Windows, macOS, Android, the in-app logo, the favicon) from the SVGs in
# src-tauri/icons/source/. Needs resvg (Arch: pacman -S resvg). Run it again after changing the SVGs.
#   khonsu.svg        desktop icon (rounded square)
#   android-fg.svg    Android adaptive icon, foreground (the launcher shows the middle 72 of 108 dp)
#   android-bg.svg    Android adaptive icon, background (night sky)
#   android-mono.svg  Android 13+ themed icon (one colour, tinted by the system)
#   square.svg        whole square icon: the logo in the app bar and the favicon (shown in a circle)
set -euo pipefail
cd "$(dirname "$0")/.."
SRC=src-tauri/icons/source
TMP=$(mktemp -d)
for f in khonsu android-fg android-bg android-mono; do resvg -w 1024 -h 1024 "$SRC/$f.svg" "$TMP/$f.png"; done
cat > "$TMP/icon.json" <<JSON
{ "default": "khonsu.png", "android_fg": "android-fg.png", "android_bg": "android-bg.png",
  "android_monochrome": "android-mono.png", "android_fg_scale": 100, "bg_color": "#151536" }
JSON
npx tauri icon "$TMP/icon.json"
# The app bar shows it in a 40 px circle: framed closer (the middle 400 of 512) so the spark reads.
sed 's/viewBox="0 0 512 512"/viewBox="56 50 400 400"/' "$SRC/square.svg" > "$TMP/logo.svg"
resvg -w 128 -h 128 "$TMP/logo.svg" static/logo.png
resvg -w 64 -h 64 "$SRC/khonsu.svg" static/favicon.png
rm -rf "$TMP"
# tauri icon writes the Android ones into the generated project; keep a copy in git (the build scripts
# and GitHub Actions copy them back after "tauri android init").
RES=src-tauri/gen/android/app/src/main/res
if [ -d "$RES" ]; then mkdir -p src-tauri/icons/android && cp -r "$RES"/mipmap-* src-tauri/icons/android/; fi
rm -rf src-tauri/icons/ios
python3 scripts/installer-images.py # the Windows installer's pictures (needs Pillow)
echo "Icons made."
