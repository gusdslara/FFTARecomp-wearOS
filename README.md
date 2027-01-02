<h1 align="center">FFTARecomp for Wear OS</h1>

<p align="center">
  <b>Final Fantasy Tactics Advance, statically recompiled to native ARM code on your watch or phone, 32 and 64 bits.</b><br>
  Round-screen layout, tap &amp; drag controls, rotary crown. Plus the upstream FFTARecomp installers for Windows, Linux and Steam Deck.
</p>

<p align="center">
  <a href="https://github.com/gusdslara/FFTARecomp-wearOS/releases/latest"><img src="https://img.shields.io/github/v/release/gusdslara/FFTARecomp-wearOS?include_prereleases&label=release" alt="Latest release"></a>
  <a href="https://github.com/gusdslara/FFTARecomp-wearOS/actions/workflows/build.yml"><img src="https://img.shields.io/github/actions/workflow/status/gusdslara/FFTARecomp-wearOS/build.yml?branch=main&label=build" alt="Build status"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-green" alt="MIT license"></a>
  <img src="https://img.shields.io/badge/platform-Wear%20OS%20%7C%20Android%20%7C%20Windows%20%7C%20Linux%20%7C%20Steam%20Deck-blue" alt="Platforms">
  <img src="https://img.shields.io/badge/built%20with-Rust%20%2B%20Kotlin-orange" alt="Rust and Kotlin">
  <a href="https://recomp.fyi/game/final-fantasy-tactics-advance-gba"><img src="https://img.shields.io/badge/listed%20on-recomp.fyi-3361d6" alt="Listed on recomp.fyi"></a>
</p>

**This is a fork of [FFTARecomp](https://github.com/Jorge262007/FFTARecomp) by Jorge Rios**, which is itself built on [gba-recomp](https://github.com/JRickey/gba-recomp) by JRickey. The recompiler, the game work and the desktop installers are theirs: for those, go to the original. Our version adds:

- a **Wear OS front end** for round watches ([`AndroidPort/android/wear`](AndroidPort/android/wear)): touch gestures, crown, screen presets;
- **32-bit ARM** support, which Galaxy Watches need, next to 64-bit, on the watch and the phone;
- **ROM transfer to the watch** by QR code, by the watch's own network, or from a [phone companion app](AndroidPort/android/companion);
- a script to [compile with your own ROM on a computer](#-build-with-your-own-rom-on-a-computer) for slow devices.

> [!IMPORTANT]
> **Bring your own ROM.** We do not host, include, send or link to ROMs or BIOS files. You need your own legally obtained copy of *Final Fantasy Tactics Advance* (GBA); the app turns *your* ROM into native code on *your* device. See [Legal](#%EF%B8%8F-legal).

**How the game runs:** recompiled on every platform listed here. The app translates the game's code to C and compiles it with TinyCC on your device. The GBA's video, sound and timers are reproduced by a runtime library, and code that the game rewrites in memory, or that is not compiled yet, goes through a built-in interpreter. There is no mGBA or other emulator inside.

<p align="center">
  <img src="AndroidPort/android/wear/watch_fftarecomp_demo.png" alt="FFTARecomp on Wear OS: the recompiled game in an undistorted round layout with buttons in the free space" width="760">
</p>

## 📦 Downloads

Grab the files from the **[latest release](https://github.com/gusdslara/FFTARecomp-wearOS/releases/latest)**. Every release ships a `SHA256SUMS` file.

| File | Install on | Notes |
| --- | --- | --- |
| `FFTARecomp-wearos.apk` | Wear OS watch, 32 or 64 bits | The game. Package `com.fftarecomp.port.wear`. |
| `FFTARecomp-wearos-companion.apk` | Android phone paired with the watch | Optional. Sends the ROM over Bluetooth or Wi-Fi. Same package and key as the watch app. |
| `FFTARecomp-android.apk` | Android 7+ phone or tablet, 32 or 64 bits | The game, played on the phone itself. Package `com.gusdslara.fftarecomp`, so it can sit next to the companion and the upstream app. |
| `FFTARecomp-windows-x86_64.zip` | Windows 10/11 x64 | Upstream installer: pick your ROM, recompile, play. |
| `FFTARecomp-linux-x86_64.tar.gz` | Linux x86_64 | Upstream installer (glibc 2.35+). |
| `FFTARecomp-SteamDeck-linux-x86_64.tar.gz` | Steam Deck | Linux build with the **Y** port-menu shortcut. |

Verify a download with `sha256sum -c SHA256SUMS --ignore-missing`.

Slow watch or phone? [Build with your own ROM on a computer](#-build-with-your-own-rom-on-a-computer) and skip the compilation on the device.

## 🗺️ Platform support

| Platform | Status | How |
| --- | --- | --- |
| ⌚ Wear OS (armeabi-v7a and arm64-v8a) | ✅ This fork | Release-signed APK |
| 📱 Android phone (armeabi-v7a and arm64-v8a) | ✅ Full game and companion (ROM sender) | Release-signed APKs |
| 🪟 Windows x64 | ✅ Upstream code, built by this repo's CI | `.zip` installer |
| 🐧 Linux x86_64 / Steam Deck | ✅ Upstream code, built by this repo's CI | `.tar.gz` installer |
| 🍎 macOS | ❌ Not supported | The runtime C compiler (TinyCC) is only built for Windows (PE) and Linux/Android (ELF) targets; there is no Mach-O backend in the pinned revision. |
| 📱 iOS / iPadOS | ❌ Not possible | The recompiler compiles code **at runtime** and loads it into executable memory. iOS forbids that for sideloaded apps (no JIT / `dlopen` of generated code without special entitlements), so no `.ipa` is offered. |

> [!NOTE]
> **What was tested:** the watch app on the Wear OS emulator, and the 32-bit recompiler with its test suite and another GBA game on emulated ARM. Playing FFTA itself on a physical 32-bit watch is not on record yet. Reports with the watch model are welcome.

## ⌚ Wear OS

- **⚙️ Native recompilation on the watch.** First launch analyzes the ROM, emits C for every ARM/Thumb block and compiles it to native ARM code (32 or 64 bits) with TinyCC. The compiled cache makes later launches go straight to the game.
- **🖼️ Undistorted round layout.** The full 240×160 frame drawn as the largest 3:2 picture that fits the round glass: nothing cropped, bent or stretched.
- **🔍 Three screen presets.** Tap **`M`** to cycle **Whole screen**, **Zoom** (1.15×) and **Strong zoom** (1.30×), remembered between sessions.
- **🎮 Buttons in the free space.** `L` / `M` / `R` on the top cap, `B` / `>>` / `A` on the bottom cap, `SELECT` / `START` on the side crescents. No button covers a game pixel.
- **👆 Tap & drag gestures.** Drag anywhere for the D-pad, quick tap = `A`, two-finger tap = `B`, hold `M` for diagonal drag on isometric battle maps, `>>` for 3× speed.
- **⌚ Rotary crown / bezel.** One crown click = one step in menus, lists and abilities.
- **📲 Three ways to send the ROM.** QR code for a phone on the same Wi-Fi, the watch's own network when there is no router, or the companion phone app over Bluetooth.
- **🎛️ Gamepads.** Bluetooth controllers and keyboards also work.

### Requirements

- A Wear OS 3+ watch. 32-bit systems (`armeabi-v7a`, which includes Galaxy Watches with 64-bit processors) and 64-bit ones (`arm64-v8a`) both work.
- About 40 MB of free storage for the ROM and the compiled cache.
- Your own unmodified FFTA ROM, **USA** (`AFXE`) or **Europe** (`AFXP`). The Japanese release is not supported by the recompiler.

### Install

1. On the watch, enable **Developer options → ADB debugging** and **Debug over Wi-Fi**.
2. From a computer on the same network:
   ```bash
   adb connect <WATCH_IP>:<PORT>
   adb install FFTARecomp-wearos.apk
   ```
   (Apps such as *Wear Installer* or *Bugjaeger* can do the same from a phone.)
3. Optional: install `FFTARecomp-wearos-companion.apk` on the paired phone for Bluetooth transfer.
4. Open the app on the watch, send your `.gba` (QR / watch network / companion), and wait for the one-time recompilation.

Keep the watch unlocked with the app on screen during the upload (Wear OS blocks the network for background apps).

> [!NOTE]
> **Upgrading from an older build?** Builds before `v3.1-wear.1` were signed with a debug key. Android refuses to update an app signed with a different key, so **uninstall the old app once** (watch and phone companion) before installing the release. Your ROM and cache are re-created on first launch.

More details: **[Wear OS README](AndroidPort/android/wear/README.md)**.

## 💻 Build with your own ROM on a computer

For a slow watch or phone: the computer does the translation and the compilation, and the app opens straight in the game.

1. Clone this repository: `git clone https://github.com/gusdslara/FFTARecomp-wearOS && cd FFTARecomp-wearOS`
2. Put your own FFTA `.gba` (USA or Europe, unmodified) in that folder.
3. Run `./build-with-rom.sh`

The APKs are written to `personal/`. Options: `--target phone|watch`, `--abi arm64-v8a|armeabi-v7a`, `--rom FILE`, and `--install SERIAL` to install on a connected device.

You need Linux, macOS or WSL with Rust (targets `aarch64-linux-android` and `armv7-linux-androideabi`), Python 3.9+, gcc or clang, JDK 17 or 21, and the Android SDK with platform 35 and NDK `28.2.13676358`. The script checks all of it and says what is missing.

> [!WARNING]
> A personal APK contains your ROM and code made from it. It is for your own use: **do not share or publish it**. It does not auto-update, and it is signed with your debug key unless you set `FFTA_SIGNING_PROPERTIES`, so an app installed from the releases has to be uninstalled first.

## 🖥️ Desktop (Windows, Linux, Steam Deck)

These are the upstream installers, built from this tree by GitHub Actions.

- **Windows:** extract `FFTARecomp-windows-x86_64.zip`, run `Installer.exe`, choose your ROM and press **Recompile & Install**, then **Play**.
- **Linux / Steam Deck** (Desktop Mode on the Deck):
  ```bash
  mkdir -p FFTARecomp-linux && tar -xzf FFTARecomp-linux-x86_64.tar.gz -C FFTARecomp-linux
  cd FFTARecomp-linux && ./FFTAInstaller
  ```

> [!TIP]
> The executables are not code-signed, so Windows SmartScreen or an antivirus may warn. Click **More info → Run anyway**, or right-click the `.zip` → **Properties** → **Unblock** before extracting.

## 🔨 Building from source

**Phone, Wear OS + companion** (Linux, macOS or Windows host). You need Rust with the `aarch64-linux-android` and `armv7-linux-androideabi` targets, Python 3.9+, JDK 17, and the Android SDK with NDK `28.2.13676358`:

```bash
rustup target add aarch64-linux-android armv7-linux-androideabi
cd AndroidPort
python3 scripts/build_android.py --sdk "$ANDROID_HOME" --wear            # debug-signed APKs in APK/
FFTA_SIGNING_PROPERTIES=/path/to/release.properties \
  python3 scripts/build_android.py --sdk "$ANDROID_HOME" --wear --release  # release-signed
```

`release.properties` holds `storeFile`, `storePassword`, `keyAlias` and `keyPassword`; it can also be passed as `-PfftaSigning=<file>` to Gradle. Keep the keystore outside the repository. The watch and companion apps must be signed with the same key.

**Before publishing locally signed APKs** (GitHub Release or `apps.gustavolara.pro`), run the same check CI runs; it fails if a package contains a ROM/save, `gba-pack` output (`translation.dll/.so/.dylib`, `recomp.pack.toml`, `src-c/`) or compiled `.o` objects:

```bash
bash scripts/check-no-game-data.sh AndroidPort/APK/FFTARecomp-*.apk
```

**Auto-update:** the watch, companion and phone APKs carry `AndroidPort/android/gl-updater` (a copy of `apps-hub/android/gl-updater`), which, when the app opens and a newer release build is on `apps.gustavolara.pro`, asks before downloading it and installs it over the current one (same key, data kept). The desktop installers do not auto-update. Publish with `../apps-hub/publish.py android fftarecomp-wearos-wear <watch.apk> --channel wearos` and `../apps-hub/publish.py android fftarecomp-wearos-companion <companion.apk> --channel android`; the phone game is `fftarecomp-phone`.

**Desktop:** on Linux run `bash scripts/package_ffta_linux.sh`; on Windows run `.\build-all.ps1` (see [BUILDING.md](BUILDING.md)).

## 🤖 CI and releases

- [`build.yml`](.github/workflows/build.yml) runs on every push and pull request: Rust tests, the Linux/Steam Deck and Windows installers, and the phone, Wear OS and companion APKs, with [`scripts/check-no-game-data.sh`](scripts/check-no-game-data.sh) checking that no game data or game-derived code ends up in any package.
- [`release.yml`](.github/workflows/release.yml) runs on `v*` tags: it builds every platform and re-runs the game-data check on every asset and attaches the packages plus `SHA256SUMS` to a GitHub Release. APKs are attached only when they are release-signed (signing secrets present); otherwise the maintainer uploads locally signed APKs.

## ⚖️ Legal

- This repository and its releases contain **no ROM, BIOS, save or game asset**, and no code generated from the game. The recompiler and the installers only produce game code on the player's device, from the player's own ROM.
- You must own a legal copy of *Final Fantasy Tactics Advance* and dump it yourself. Do not ask for, or share, ROMs in this repository's issues.
- This is an unofficial fan project. It is **not affiliated with, endorsed by or sponsored by Square Enix or Nintendo**. *Final Fantasy*, *Final Fantasy Tactics Advance* and *Game Boy Advance* are trademarks of their respective owners.

## 🙏 Credits

- **[FFTARecomp](https://github.com/Jorge262007/FFTARecomp)** by **Jorge Rios (Jorge.R)**: the recompiler, the Rust core, the desktop installers and the Android port this watch build runs on.
- **[gba-recomp](https://github.com/JRickey/gba-recomp)** by **JRickey**: the static recompilation foundation and `gamedb.sqlite` (CC0-1.0).
- **[TinyCC](https://github.com/TinyCC/tinycc)** (LGPL-2.1-or-later), loaded as a separate replaceable `libtcc` library; source and build settings ship with every package.
- **[ZXing](https://github.com/zxing/zxing)** (Apache-2.0) for the QR code, and the Rust crates listed in [THIRD_PARTY_NOTICES.md](Licenses/THIRD_PARTY_NOTICES.md).
- Wear OS front end and companion app by **Gustavo Lara** ([@gusdslara](https://github.com/gusdslara)).
- Full component table: [Licenses/CREDITS.md](Licenses/CREDITS.md).

## 📜 License

MIT, see [LICENSE](LICENSE). It keeps the copyright lines of Jorge.R and JRickey. Portions from gba-recomp are also available under Apache-2.0 ([Licenses/LICENSE-APACHE](Licenses/LICENSE-APACHE)). Third-party components keep their own licenses ([Licenses/](Licenses)).

---

## 📖 Upstream FFTARecomp

The sections below come from the upstream README and describe the desktop/Android game itself.

<p align="center">
  <img src="Image/logo.png" alt="FFTARecomp logo" width="40%">
</p>

### ✨ What is this?

**FFTARecomp** turns *Final Fantasy Tactics Advance* into a native program for Windows, Linux, Steam Deck and Android. Instead of running in an emulator, the game is recompiled from your own ROM, so it runs smoothly, needs no BIOS, and gets modern options. It is based on [gba-recomp](https://github.com/JRickey/gba-recomp) by JRickey.

### 🆕 What's new in v3.1

- 🕹️ **Steam Deck:** the port menu now opens with **Y**.
- 📱 **Much better mouse and touch support on Android.** Most of the game is now playable with this mode.
- 📜 **Scrollbars** were added so menus are more comfortable to use with the mouse and touch.
- 💾 **Reworked save system.**
  - The game now creates an **auto save every 5 seconds**, so you can close the game at any time, anywhere, without losing progress.
  - The slot limit of the base game was raised: you can now have **more than 2 save slots**.
- ⏩ **New x1.5 speed** for fast forward.
- 🖥️ **Menus redesigned for widescreen**, without black borders, repeating the gradient patterns of the game's own textures.
  - Please keep in mind that the menu background is just an image, and stretching the render area doesn't magically extend everything in the menu. This is my best effort to widen it; a better option would be to recreate the artwork from scratch, but I don't have much artistic experience.
- 🔍 **Smooth zoom:** zooming in and out is now animated instead of instant, and some UI elements that didn't scale with zoom out now do.
- 💬 **Visual bugs fixed** related to text bubbles.
- 🎞️ **Visual bugs fixed** related to the enter and exit animations of the menus, plus other visual fixes.

### 🎮 Features

- 🤖 **Native Android version,** with touch support that works like the PC mouse support. To enable it, go to **Input > Touchscreen > Touch Controls**.
- ⌚ **Wear OS version** (32 and 64 bits), recompiled on the watch with the same core as the Android version, with a round layout, tap & drag controls and the rotary crown. See [AndroidPort/android/wear](AndroidPort/android/wear/README.md).
- 🖱️ **Mouse support:** it doesn't cover the whole game yet, but support keeps expanding. To enable it, go to **Input > Mouse and Keyboard** and turn it on. On Windows, mouse mode comes with its own remappable layout that doesn't affect the keyboard controls.
- ⚡ **Lightweight install:** the install size is only about 11 MB (it used to be roughly 800 MB), and compile time is about 4 seconds (it used to be roughly 120 seconds).
- 💬 **Fully reworked game UI and editable text bubbles:** the **Text Bubbles** option in the Settings menu lets you adjust their length and size in-game.
- 🇪🇺 **European ROM support.** Saves are compatible between regions.
- 🖥️ **Widescreen:** Auto, 16:10, 16:9 (default), 20:9, 21:9 and 32:9.
- 🔍 **Zoom in and out.**
- 🎨 **Video options:** screen model, grid, scaling and vsync.
- 🔊 **Audio options** and volume control.
- 🔊 **Normal audio mode:** the game fast-forwards while the audio keeps playing at normal speed.
- ⏩ **Fast forward.**
- 🎛️ **Completely redesigned menu.**
- 🎮 **Gamepad support** (reworked generic XInput).
- 🐧 **Native Linux version.**
- 🕹️ **Steam Deck support,** with a dedicated installer (the Linux installer also works).
- 🛠️ **Reworked installer** and a **one-click installer:** pick your ROM and you're done.
- 🚫 **No console BIOS needed.**

### 🕹️ Controls

> 💡 To open the **Options Menu**, press **Esc** while in-game.

| PC | Game Boy Advance |
|----|------------------|
| Z | A |
| X | B |
| A | L |
| S | R |
| Enter | Start |
| Right Shift | Select |
| Up Arrow | Up |
| Down Arrow | Down |
| Left Arrow | Left |
| Right Arrow | Right |
| Tab | Fast Forward |
| + | Zoom in |
| - | Zoom out |

Controls can be remapped from the Options Menu.

### 🎮 Gamepad default

| Gamepad | Action |
|---------|--------|
| A | GBA A |
| B | GBA B |
| LT | GBA L |
| RT | GBA R |
| LB | Zoom out |
| RB | Zoom in |
| Left stick click | Hold Fast Forward |
| Right stick click | Toggle Fast Forward |
| Start / Menu | Start |
| Back / View | Select |
| D-pad or left stick | Move |
| Guide | Options Menu |
| Y (Steam Deck) | Port menu |

### ⏩ Fast forward modes

| Mode | Behavior |
|------|----------|
| Silent | No audio (default) |
| Fast audio | Audio speed follows the fast forward speed |
| Normal | Audio keeps playing at normal speed |

### 💬 Text Bubbles

| Option | Behavior |
|--------|----------|
| Manual length | Changes the length of the text bubbles |
| Size | Changes the size of the text bubbles |

### ⚠️ Good to know

- ⚠️ (Upstream note, about the desktop version) The USA version of the game is temporarily not supported with the new changes. Your saves are compatible between regions, so there should be no problems: you only need to switch to the European ROM.
- 🚧 This is a work in progress.

---

<p align="center">Made by fans, for fans.</p>
