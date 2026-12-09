# Building on your own computer (Arch Linux)

One-time setup takes about 30 minutes and several GB of downloads.
After that, a build that changes only the app's code takes about a minute,
and `npm run tauri android dev` shows changes live on the phone.

## 1. System packages

```sh
sudo pacman -S --needed base-devel git nodejs npm rustup jdk17-openjdk android-tools unzip \
  webkit2gtk-4.1 curl wget file openssl appmenu-gtk-module libappindicator-gtk3 librsvg xdotool
rustup default stable
rustup target add aarch64-linux-android
```

(`webkit2gtk-4.1` and the packages after it are only needed for the Linux version of the app.)

## 2. Android SDK and NDK (without Android Studio)

The command-line tools come from the AUR:

```sh
yay -S android-sdk-cmdline-tools-latest
```

Install the SDK in your home folder, so no root rights are needed later:

```sh
export ANDROID_HOME="$HOME/Android/Sdk"
SDKM=/opt/android-sdk/cmdline-tools/latest/bin/sdkmanager
yes | $SDKM --sdk_root="$ANDROID_HOME" --licenses
$SDKM --sdk_root="$ANDROID_HOME" "platform-tools" "platforms;android-36" "build-tools;36.0.0" "ndk;27.2.12479018"
```

If `sdkmanager` says a version does not exist, list what is available with
`$SDKM --sdk_root="$ANDROID_HOME" --list | grep -E "platforms;|build-tools;|ndk;"` and take the newest stable ones.

## 3. Environment variables

Add to `~/.zshrc` (open it with `nano ~/.zshrc`), then open a new terminal:

```sh
export JAVA_HOME=/usr/lib/jvm/java-17-openjdk
export ANDROID_HOME="$HOME/Android/Sdk"
export NDK_HOME="$ANDROID_HOME/ndk/27.2.12479018"
export PATH="$PATH:$ANDROID_HOME/platform-tools"
```

## 4. Get the project

This repository uses SHA-256 commit IDs; any recent git (2.29 or later) handles it.

```sh
mkdir -p ~/Projects && cd ~/Projects
git clone https://github.com/Ashiette/deckbuilder.git
cd deckbuilder
npm install
npm run tauri android init
```

## 5. Connect the phone

On the phone: Settings → About phone → tap **Build number** 7 times, then
Settings → System → Developer options → turn on **USB debugging**.
Plug it in, accept the prompt on the phone, then check:

```sh
adb devices
```

## 6. Build

**Your signed app, installed over the current one** (keeps your data):

```sh
mkdir -p ~/keys && cp /path/to/deckbuilder.jks ~/keys/   # once
scripts/android-release.sh
```

**Live development** (the interface reloads by itself when its code changes):

```sh
npm run tauri android dev -- --features sync
```

This installs a *debug* version signed with a different key. Android refuses to put it over your signed app:
uninstall the signed app first (its data goes with it), or keep live development for when the data doesn't matter.

**Tests:**

```sh
cd src-tauri
cargo test                      # offline tests
cargo test -- --include-ignored # also the tests that call Scryfall
```

**Linux version:**

```sh
npm run tauri dev -- --features sync      # run it
npm run tauri build -- --bundles appimage --features sync
```
