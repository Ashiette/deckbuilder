#!/usr/bin/env bash
# Runs the app live on the phone (`tauri android dev`), signed with your own key, so it
# installs over the signed app and keeps its database. Run it from anywhere:
#     scripts/android-dev.sh
# Same settings as android-release.sh (KEYSTORE, KEY_ALIAS, FEATURES, KEYSTORE_PASSWORD), from .env
# or the command line. Extra arguments go to tauri, e.g. scripts/android-dev.sh --open
set -euo pipefail

cd "$(dirname "$0")/.."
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
if [ -z "${KEYSTORE_PASSWORD:-}" ]; then
  # Gradle cannot ask for it, so ask here (not shown, not saved).
  read -rsp "Keystore password for $KEYSTORE: " KEYSTORE_PASSWORD
  echo
fi
export KEYSTORE KEY_ALIAS KEYSTORE_PASSWORD

[ -d node_modules ] || npm install
[ -d src-tauri/gen/android ] || npm run tauri android init
# The app icon (Khonsu): the generated project starts with Tauri's; ours are in src-tauri/icons/android.
cp -r src-tauri/icons/android/. src-tauri/gen/android/app/src/main/res/
scripts/android-camera.sh

# The generated Gradle file is not in git: (re)add the line that loads the signing settings.
GRADLE=src-tauri/gen/android/app/build.gradle.kts
LINE='apply(from = rootProject.file("../../../scripts/android-dev-signing.gradle"))'
grep -qF "$LINE" "$GRADLE" || printf '\n// Debug builds signed with your own key (scripts/android-dev.sh)\n%s\n' "$LINE" >> "$GRADLE"

# The latest tag's version, shown in Settings.
ARGS=(--config "{\"version\":\"$(scripts/version.sh)\"}")
[ -n "$FEATURES" ] && ARGS+=(--features "$FEATURES")
npm run tauri android dev -- "${ARGS[@]}" "$@"
