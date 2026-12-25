# Building on GitHub and making releases

## Making a release

Push a tag such as `v0.4.0` (`git tag v0.4.0 && git push origin v0.4.0`). GitHub builds, with that version
number:

- the three apps (Android APK signed with the own key, Linux AppImage, Windows installer), without the
  owner's extras (Ratadrabik's copies);
- the sync servers: the Linux program for x86_64, arm64 and armv7, each packed with its installer, and the
  PHP version as a zip (see [SYNC.md](SYNC.md));

and puts them all in a **draft** release. Check it under **Releases**, edit the notes if needed, then
**Publish release**. Each new tag must be a higher version than the last, or phones won't take the update.
The builds made by the scripts here wear the latest tag's version too (`scripts/version.sh`); the version written in
`src-tauri/tauri.conf.json` is only the fallback, for a build without tags at hand.

## Building without a release (Actions)

1. Fork or open the repository on GitHub, then **Actions → Build → Run workflow**.
2. Choose the options:
   - **Include Ratadrabik's Zombie copies**: only for the owner's builds; untick it for a build to share.
   - **Sign with my own key**: needs the signing secrets below; otherwise a throwaway key is used.
   - **Build the Android APK**: untick it to build only the others.
   - **Also build the Linux AppImage** / **Also build the Windows installer** / **Also build the sync servers**.
     Windows minutes count double on GitHub's free plan.
3. After 20–30 minutes, download the files under **Artifacts** at the bottom of the run page
   (kept 5 days): `khonsu-android-…` (APK), `khonsu-linux-…` (AppImage), `khonsu-windows-…` (installer),
   `khonsu-sync-servers-…`.

The Windows installer is also tried on GitHub's machine (`scripts/windows-check.mjs`): installed, started, asked
a few things, removed. `khonsu-windows-check` holds two pictures of it running. If only that step fails, the
installer can still be downloaded.

## Signing the Android app

Android only updates an app in place when every version is signed with the same key. Without the secrets
below, GitHub builds use a throwaway key, and the app must be uninstalled (losing its data) before the
next build installs.

1. Create a key (`keytool` comes with any JDK):

   ```sh
   keytool -genkeypair -v -keystore deckbuilder.jks -storetype PKCS12 \
     -keyalg RSA -keysize 4096 -validity 10000 -alias deckbuilder
   base64 -w0 deckbuilder.jks > deckbuilder.jks.b64
   ```

2. On GitHub, **Settings → Secrets and variables → Actions**, add:

   | Name | Value |
   | --- | --- |
   | `ANDROID_KEYSTORE_B64` | the content of `deckbuilder.jks.b64` (one long line) |
   | `ANDROID_KEYSTORE_PASSWORD` | the password you chose |
   | `ANDROID_KEY_ALIAS` | `deckbuilder` |

   With the GitHub CLI: `gh secret set ANDROID_KEYSTORE_B64 < deckbuilder.jks.b64`.

3. Keep the keystore and its password safe, outside the repository: without them the app can no longer
   be updated in place. Local scripts read the password from `.env` (see `.env.example`), which git ignores.
