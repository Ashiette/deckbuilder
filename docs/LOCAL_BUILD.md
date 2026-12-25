# Building on your own computer (Arch Linux)

One-time setup takes about 30 minutes and several GB of downloads.
After that, a build that changes only the app's code takes about a minute,
and `scripts/android-dev.sh` shows changes live on the phone.

## 1. System packages

```sh
sudo pacman -S --needed base-devel git rustup jdk17-openjdk android-tools unzip \
  webkit2gtk-4.1 curl wget file openssl libappindicator-gtk3 librsvg xdotool
sudo archlinux-java set java-17-openjdk   # if another Java is the default (check: archlinux-java status)
rustup default stable
rustup target add aarch64-linux-android
```

(`webkit2gtk-4.1` and the packages after it are only needed for the Linux version of the app.)

Node.js and npm are needed too. If you already have a Node.js package (for example `nodejs-lts-iron`, Node 20),
keep it: Node 20.19 or later works. Check with `node -v`. Don't add `nodejs` to the command above: pacman
would refuse the whole command because the two packages conflict.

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

Recent command-line tools announce that `sdkmanager` is deprecated and download Google's new "Android CLI"
(`android sdk install ...`) to do the work. When it finishes, check that the SDK landed in the right place:

```sh
ls ~/Android/Sdk          # expected: build-tools  ndk  platform-tools  platforms (and licenses)
```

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
cp .env.example .env && chmod 600 .env && nano .env      # once: fill in KEYSTORE_PASSWORD
scripts/android-release.sh
```

`.env` holds the keystore password so the script doesn't ask for it. It is ignored by git (never pushed),
`chmod 600` makes it readable by you only, and `.claude/settings.json` stops Claude Code from reading it.
Anyone who gets both `.env` and the keystore can sign apps as you, so keep the keystore out of shared folders.

**Live development** (the interface reloads by itself when its code changes):

```sh
scripts/android-dev.sh
```

It signs the debug version with your own key (same `.env` and keystore as the release script), so it installs
over your signed app and keeps its data. The signing settings are in `scripts/android-dev-signing.gradle`;
the script adds the line that loads them to `src-tauri/gen/android/app/build.gradle.kts`, which is not in git.

Plain `npm run tauri android dev -- --features ratadrabik` still works, but signs with Android's debug key:
Android then refuses to put it over your signed app, and uninstalling that app deletes its data.

**Tests:**

```sh
cd src-tauri
cargo test                      # offline tests
cargo test -- --include-ignored # also the tests that call Scryfall
```

**Linux version:**

```sh
npm run tauri dev -- --features ratadrabik      # run it
scripts/linux-appimage.sh                       # one file: dist/Khonsu_<version>_x86_64.AppImage
```

The first time, the script downloads Tauri's packing tools from GitHub into `src-tauri/target/tools`. An AppImage
runs on systems as recent as the one it was built on: one built on Arch is for Arch and other up-to-date
distributions; to share one, take the one GitHub Actions builds on Ubuntu 24.04.

What the PC app does on its own: one window at a time (starting it again brings the open one forward, also between
`tauri dev` and the AppImage), its size and place remembered, F11 for full screen.

If the window stays empty or does not open, start it from a terminal and read what it says. The graphics choices
can be set by hand: `GDK_BACKEND=x11`, `WEBKIT_DISABLE_DMABUF_RENDERER=1`.

## 7. Claude Code, sandboxed to this project

Install the sandbox tools once:

```sh
sudo pacman -S --needed bubblewrap socat
```

Then start Claude Code from the project folder:

```sh
cd ~/Projects/deckbuilder
claude
```

The project's `.claude/settings.json` turns the sandbox on for every command Claude runs:

| What | Allowed |
| --- | --- |
| Writing files | This project, `/tmp`, and the build caches (`~/.cargo`, `~/.gradle`, `~/.npm`, `~/.android`) |
| Reading files | This project and the build tools (`~/.cargo`, `~/.rustup`, `~/Android`, ...); the rest of your home folder is hidden, and so are `.env`, `~/keys`, `~/.ssh` |
| Network | crates.io, npm, Google/Maven/Gradle (Android build), Scryfall, EDHREC; anything else asks you first |
| Outside the sandbox | `scripts/android-release.sh` and `adb`, each run asking you first; `scripts/android-dev.sh` without asking (your choice, in `.claude/settings.local.json`) |
| git push | Refused: you review the commits (`git log -p`) and push yourself |

Claude Code also refuses to start if the sandbox can't run, rather than running without it.
Type `/sandbox` inside Claude Code to see the sandbox's status.

If a build fails with "permission denied" or a blocked network address, the sandbox is probably missing a
path or site the build needs: tell Claude, which will say what to add and why, and decide yourself.
