# Builds and signing

[Check and ship](../.github/workflows/ship.yml) runs on pull requests, pushes to main and manual dispatch. The client jobs depend on formatting, workflow lint, ShellCheck, protocol history, strict Clippy, Rust tests, TypeScript, Wasm matches and real WebSocket tests. A fixture connects two native clients. Four live Durable Objects play through a round and a rematch.

Seven client jobs run in parallel after those checks pass, including native x86-64 and ARM64 Linux jobs. Only successful runs on the current main commit may publish. Every job must pass before any public release or deployment. The release includes eight packages and a SHA-256 manifest. Each native GitHub environment downloads and verifies its own files. GitHub Pages serves the exact Web archive tested in Chromium. The workflow never publishes a Cloudflare Worker or submits a build to an app store.

Download `SHA256SUMS` beside your chosen file. On Linux, run `sha256sum --ignore-missing -c SHA256SUMS`. On macOS, compare `shasum -a 256 FILE` with its entry. On Windows, use `Get-FileHash FILE -Algorithm SHA256`.

## Windows

Download [the portable x64 executable](https://github.com/johannesbremer/riftward/releases/latest/download/Riftward-windows-x86_64.exe) and run it directly. It is unsigned. The game embeds its assets and links the Visual C++ runtime statically. To read the bundled Barlow license in PowerShell, run `.\Riftward-windows-x86_64.exe --font-license | Out-Host`.

To build locally, use 64-bit Rust MSVC, Visual Studio C++ Build Tools and the Windows SDK. Run `./scripts/package-windows.ps1` in PowerShell. It checks the linked DLLs and launches the executable from an empty directory to verify the embedded license. Add `-TestRender` to play the Sky Dive drill and check its rendered frame. CI runs this test with Windows' Direct3D software renderer.

## macOS

Open [the universal disk image](https://github.com/johannesbremer/riftward/releases/latest/download/Riftward-macos-universal.dmg), drag **Riftward** onto **Applications**, eject the image and launch the app from Applications. The same app runs natively on Intel and Apple Silicon. The app uses an ad hoc signature. Building from source is an option if macOS blocks an unnotarized download.

With the Xcode command line tools installed, run `scripts/package-macos.sh` for the current Mac. For a universal image, install both targets with `rustup target add aarch64-apple-darwin x86_64-apple-darwin` and run `scripts/package-macos.sh --universal`. The script mounts the finished image read-only and verifies the Applications shortcut, app signature, architectures and executable before ejecting it.

## Linux Flatpak

On a Linux desktop with Wayland and Vulkan, run `flatpak --default-arch`. Choose [x86_64 for Intel or AMD](https://github.com/johannesbremer/riftward/releases/latest/download/Riftward-linux-x86_64.flatpak) or [aarch64 for ARM64](https://github.com/johannesbremer/riftward/releases/latest/download/Riftward-linux-aarch64.flatpak). Both builds use the same app ID and permissions. Run these commands from the download directory.

```sh
flatpak install --user "./Riftward-linux-$(flatpak --default-arch).flatpak"
flatpak info --user --show-permissions io.github.johannesbremer.riftward
flatpak run --user io.github.johannesbremer.riftward
```

The [single-file bundle](https://docs.flatpak.org/en/latest/single-file-bundles.html) references Flathub for the Freedesktop 26.08 runtime. The first install may download the runtime and graphics drivers. Once installed, bot matches and drills work offline.

| Default grant | What the game uses it for |
| --- | --- |
| `--share=network` | Connect to multiplayer rooms, including a local server. Flatpak shares the host network namespace, so this also permits local connections. |
| `--socket=wayland` | Show the window and receive keyboard, pointer and touch input. Requires a Wayland session. |
| `--device=dri` | Render the arena with the GPU. |

There is no X11 fallback, shared IPC, host filesystem permission, unrestricted device access, audio socket or additional bus permission. F12 saves to `~/.var/app/io.github.johannesbremer.riftward/data/screenshots/`. For a fully offline launch, use `flatpak run --user --unshare=network io.github.johannesbremer.riftward`.

**Sound is off by default.** Flatpak's [PulseAudio permission](https://docs.flatpak.org/en/latest/sandbox-permissions.html) also permits microphone input. Riftward only plays sound effects. To grant audio for one launch, use `flatpak run --user --socket=pulseaudio io.github.johannesbremer.riftward`. This does not save an override. CI uses a test socket to verify that access disappears on the next launch.

To package locally, install Flatpak, desktop-file-utils and the Rust build dependencies. On Ubuntu these include `libasound2-dev libudev-dev libxkbcommon-dev libwayland-dev pkg-config`. With Flathub configured for your user, install `org.freedesktop.Sdk//26.08` and `org.freedesktop.Platform//26.08`. Run `scripts/package-linux.sh` on the target architecture. On both architectures, [the sandbox test](../scripts/test-flatpak.sh) installs the bundle, verifies its architecture, rejects extra permissions, checks that a host file stays hidden and renders a practice match under Weston with networking switched off. Then it launches the same Flatpak with its default permissions and checks from a second seat that a real local room acknowledges the player’s input.

## Web

Use Node 24, the Rust Wasm target and the wasm-bindgen CLI matching Cargo.lock.

```sh
rustup target add wasm32-unknown-unknown
cargo install --locked wasm-bindgen-cli --version 0.2.131
scripts/build-web.sh
npm --prefix clients/web ci
clients/web/node_modules/.bin/playwright install chromium --only-shell
npm --prefix clients/web test
```

Serve the contents of `dist/web` over HTTP with the Wasm MIME type `application/wasm`. The HTML loads all assets relative to its own directory. For a browser test against a real local room, install Worker dependencies with `npm --prefix worker ci` and run `RIFTWARD_WEB_ROOM=1 scripts/with-room.sh npm --prefix clients/web test`. A browser may ask for permission to contact a loopback server. Use a secure `wss://` origin for remote multiplayer.

## iOS

Both downloads are for developers. The Simulator build tests the app in CI. The unsigned IPA contains the ARM64 device executable and cannot be installed directly on a phone. For a beta that players can install, [Apple’s distribution workflow](https://developer.apple.com/documentation/xcode/distributing-your-app-for-beta-testing-and-releases/) uses a signed device archive uploaded to App Store Connect and distributed through TestFlight. Riftward does not currently publish to TestFlight or the App Store.

Use an Apple Silicon Mac with Xcode and an installed iOS simulator runtime.

```sh
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
scripts/package-ios.sh
scripts/test-ios.sh
```

The simulator ZIP includes a signed app bundle. To run a downloaded ZIP, extract it, start an iPhone simulator and use `xcrun simctl install booted Riftward.app`, then `xcrun simctl launch booted io.github.johannesbremer.riftward`. The separate device IPA is an unsigned development package. A physical phone requires a signing identity, matching app identifier and provisioning profile. CI has no Apple distribution credentials.

## Android

Use Linux or macOS with JDK 21, the Android SDK platform 36, Build Tools 36.0.0 and NDK 29.0.14206865. Set `ANDROID_HOME` to your SDK path and `ANDROID_NDK_HOME` to the NDK if installed separately.

```sh
rustup target add aarch64-linux-android
scripts/package-android.sh
adb install dist/Riftward-android-arm64.apk
```

The APK uses NativeActivity. The build checks both native entry points, 16 KB ZIP alignment and the APK signature. Default packages are signed using a disposable test key. For repeatable local updates, set `RIFTWARD_KEYSTORE`, `RIFTWARD_KEY_ALIAS` and `RIFTWARD_KEY_PASSWORD` in your private build environment. The keystore and key must share the password. Keep credentials outside version control.
