#!/usr/bin/env bash
# Builds the Android app (with Ratadrabik's copies), signs it with your own key and installs it
# on the phone connected by USB (or Wi-Fi adb). Run it from anywhere:
#     scripts/android-release.sh
# Settings, if yours differ:
#     KEYSTORE=~/keys/deckbuilder.jks KEY_ALIAS=deckbuilder FEATURES="ratadrabik" scripts/android-release.sh
# Leave FEATURES empty for a build to share: FEATURES="" scripts/android-release.sh
#
# The same settings, and the keystore password, can be kept in a .env file at the project's root
# (copy .env.example). .env is never committed to git.
set -euo pipefail

cd "$(dirname "$0")/.."
# A FEATURES given on the command line wins over the one in .env.
CLI_FEATURES="${FEATURES-__none__}"
if [ -f .env ]; then
  set -a
  # shellcheck disable=SC1091
  . ./.env
  set +a
fi
[ "$CLI_FEATURES" != "__none__" ] && FEATURES="$CLI_FEATURES"

KEYSTORE="${KEYSTORE:-$HOME/keys/deckbuilder.jks}"
KEY_ALIAS="${KEY_ALIAS:-deckbuilder}"
FEATURES="${FEATURES-ratadrabik}"
# "sync" was the old name (sync is now in every build); it brought Ratadrabik's copies.
FEATURES="${FEATURES//sync/ratadrabik}"

: "${ANDROID_HOME:?ANDROID_HOME is not set: see docs/LOCAL_BUILD.md}"
# Gradle refuses two different SDK paths; Arch's android-sdk-cmdline-tools package sets
# ANDROID_SDK_ROOT=/opt/android-sdk in /etc/profile.d. ANDROID_HOME is the one used.
export ANDROID_SDK_ROOT="$ANDROID_HOME"
[ -f "$KEYSTORE" ] || { echo "Keystore not found: $KEYSTORE (set KEYSTORE=...)"; exit 1; }

[ -d node_modules ] || npm install
[ -d src-tauri/gen/android ] || npm run tauri android init
# The app icon (Khonsu): the generated project starts with Tauri's; ours are in src-tauri/icons/android.
cp -r src-tauri/icons/android/. src-tauri/gen/android/app/src/main/res/
scripts/android-camera.sh

ARGS=(--apk --target aarch64 --config "{\"version\":\"$(scripts/version.sh)\"}")  # the latest tag's version, shown in Settings
[ -n "$FEATURES" ] && ARGS+=(--features "$FEATURES")
npm run tauri android build -- "${ARGS[@]}"

UNSIGNED=$(ls -t $(find src-tauri/gen/android/app/build/outputs/apk -name '*release*.apk') | head -1)
BT="$ANDROID_HOME/build-tools/$(ls "$ANDROID_HOME/build-tools" | sort -V | tail -1)"
OUT="Khonsu${FEATURES:+_$FEATURES}.apk"
"$BT/zipalign" -f -p 4 "$UNSIGNED" /tmp/deckbuilder-aligned.apk
PASS_ARGS=()
if [ -n "${KEYSTORE_PASSWORD:-}" ]; then
  export KEYSTORE_PASSWORD
  PASS_ARGS=(--ks-pass env:KEYSTORE_PASSWORD)
else
  echo "Signing with $KEYSTORE (it asks for the keystore password)…"
fi
"$BT/apksigner" sign --ks "$KEYSTORE" --ks-key-alias "$KEY_ALIAS" "${PASS_ARGS[@]}" --out "$OUT" /tmp/deckbuilder-aligned.apk

if adb get-state >/dev/null 2>&1; then
  adb install -r "$OUT"
  echo "Installed on the phone."
else
  echo "No phone connected: the APK is $(pwd)/$OUT"
fi
