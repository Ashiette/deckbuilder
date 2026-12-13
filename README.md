# Khonsu : MTG Commander Deckbuilder

A Magic: The Gathering collection and Commander deck manager for Android, Linux and Windows
(internal name and app identifier: `deckbuilder`, `fr.madwar.deckbuilder`).
Card data and images come from [Scryfall](https://scryfall.com).

Built with Tauri 2 (Rust) and SvelteKit (TypeScript).

## Getting a build

Builds are made by GitHub Actions, so nothing needs installing on your PC.

1. Open the repository on GitHub, then **Actions → Build → Run workflow**.
2. Leave **Include flavros sync** ticked for your own build. Untick it for a build to share with colleagues.
   **Sign with my own key** is ticked by default, so each new APK installs over the previous one.
   Tick **Also build the Linux AppImage** or **Also build the Windows installer** only when you need them
   (Android is built every time; Windows minutes count double on GitHub's free plan).
3. When the run finishes (about 20–30 minutes), download the files under **Artifacts** at the bottom of the run page:
   - `khonsu-linux-…`: a zip holding the AppImage
   - `khonsu-android-…`: a zip holding the APK
   - `khonsu-windows-…`: a zip holding the installer (`Khonsu_…_x64-setup.exe`)

Artifacts are deleted after 5 days to stay within the free storage.

Pushing a tag such as `v0.2.0` also starts a build of all three, with sync included.

### Linux

```sh
unzip khonsu-linux-sync.zip
chmod +x Khonsu_*.AppImage
./Khonsu_*.AppImage
```

The Linux version can also be built on your own PC (`docs/LOCAL_BUILD.md`), which is quicker.

### Windows

Unzip and run `Khonsu_…_x64-setup.exe`. It installs for your Windows account only (no administrator
rights) and adds Khonsu to the Start menu; updates install over it and keep your data.
The installer is not code-signed, so the first time Windows SmartScreen says it "protected your PC":
click **More info**, then **Run anyway**.

Your data lives in `%APPDATA%\fr.madwar.deckbuilder` (Linux: `~/.local/share/fr.madwar.deckbuilder`).
To get your collection there, sync with flavros from Settings (sync builds), or restore a JSON backup.

### Android

Copy the APK to the phone and open it. Android asks once to allow installing apps from that source.

## Signing the Android app (one-time setup)

Android only updates an app in place when every version is signed with the same key.
Without the secrets below, each build uses a throwaway key, and the app must be uninstalled before installing the next build (which deletes its data).

1. Create the key on your PC (`keytool` comes with the `jdk-openjdk` package on Arch):

   ```sh
   keytool -genkeypair -v -keystore deckbuilder.jks -storetype PKCS12 \
     -keyalg RSA -keysize 4096 -validity 10000 -alias deckbuilder
   base64 -w0 deckbuilder.jks > deckbuilder.jks.b64
   ```

2. On GitHub, open **Settings → Secrets and variables → Actions → New repository secret** and add:

   | Name | Value |
   | --- | --- |
   | `ANDROID_KEYSTORE_B64` | the content of `deckbuilder.jks.b64` |
   | `ANDROID_KEYSTORE_PASSWORD` | the password you chose |
   | `ANDROID_KEY_ALIAS` | `deckbuilder` |

   The first value is one very long line. The surest way to copy it whole is to put it straight into the clipboard
   (Wayland: `wl-copy < deckbuilder.jks.b64`, from the `wl-clipboard` package) and paste it into the secret.
   With the GitHub CLI installed, this also works: `gh secret set ANDROID_KEYSTORE_B64 -R Ashiette/deckbuilder < deckbuilder.jks.b64`.

   If the secrets don't work, the build still succeeds with a throwaway key and shows a warning on the run page.

3. Keep `deckbuilder.jks` and its password somewhere safe, outside the repository. If they are lost, the app can no longer be updated in place.

## Build options

| Option | Effect |
| --- | --- |
| `--features sync` | Includes sync with the flavros server. Leave it out for colleagues' builds. |

## Developing locally (optional)

On Arch Linux:

```sh
sudo pacman -S --needed webkit2gtk-4.1 base-devel curl wget file openssl libappindicator-gtk3 librsvg xdotool nodejs npm rustup
rustup default stable
npm install
npm run tauri dev -- --features sync
```
