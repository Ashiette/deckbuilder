#!/usr/bin/env bash
# Builds the Android app (with sync), signs it with your own key and installs it
# on the phone connected by USB (or Wi-Fi adb). Run it from anywhere:
#     scripts/android-release.sh
# Settings, if yours differ:
#     KEYSTORE=~/keys/deckbuilder.jks KEY_ALIAS=deckbuilder FEATURES="sync" scripts/android-release.sh
# Leave FEATURES empty for a build to share with colleagues: FEATURES="" scripts/android-release.sh
set -euo pipefail

KEYSTORE="${KEYSTORE:-$HOME/keys/deckbuilder.jks}"
KEY_ALIAS="${KEY_ALIAS:-deckbuilder}"
FEATURES="${FEATURES-sync}"

cd "$(dirname "$0")/.."
: "${ANDROID_HOME:?ANDROID_HOME is not set: see docs/LOCAL_BUILD.md}"
[ -f "$KEYSTORE" ] || { echo "Keystore not found: $KEYSTORE (set KEYSTORE=...)"; exit 1; }

[ -d node_modules ] || npm install
[ -d src-tauri/gen/android ] || npm run tauri android init

ARGS=(--apk --target aarch64)
[ -n "$FEATURES" ] && ARGS+=(--features "$FEATURES")
npm run tauri android build -- "${ARGS[@]}"

UNSIGNED=$(ls -t $(find src-tauri/gen/android/app/build/outputs/apk -name '*release*.apk') | head -1)
BT="$ANDROID_HOME/build-tools/$(ls "$ANDROID_HOME/build-tools" | sort -V | tail -1)"
OUT="Deckbuilder${FEATURES:+_$FEATURES}.apk"
"$BT/zipalign" -f -p 4 "$UNSIGNED" /tmp/deckbuilder-aligned.apk
echo "Signing with $KEYSTORE (it asks for the keystore password)…"
"$BT/apksigner" sign --ks "$KEYSTORE" --ks-key-alias "$KEY_ALIAS" --out "$OUT" /tmp/deckbuilder-aligned.apk

if adb get-state >/dev/null 2>&1; then
  adb install -r "$OUT"
  echo "Installed on the phone."
else
  echo "No phone connected: the APK is $(pwd)/$OUT"
fi
