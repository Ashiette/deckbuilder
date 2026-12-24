#!/usr/bin/env bash
# The generated Android project is not in git: adds the camera permission the card scanner needs to its
# manifest, once. The camera stays optional: phones without one can still install the app.
set -euo pipefail

cd "$(dirname "$0")/.."
MANIFEST=src-tauri/gen/android/app/src/main/AndroidManifest.xml
grep -q 'android.permission.CAMERA' "$MANIFEST" && exit 0
sed -i '0,/<uses-permission android:name="android.permission.INTERNET" \/>/s||&\n    <uses-permission android:name="android.permission.CAMERA" />\n    <uses-feature android:name="android.hardware.camera" android:required="false" />\n    <uses-feature android:name="android.hardware.camera.autofocus" android:required="false" />|' "$MANIFEST"
grep -q 'android.permission.CAMERA' "$MANIFEST" || { echo "Could not add the camera permission to $MANIFEST"; exit 1; }
