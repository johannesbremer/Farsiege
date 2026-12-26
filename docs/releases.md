# Builds and signing

[Check and ship](../.github/workflows/ship.yml) runs on pull requests, pushes to main and manual dispatch. The client jobs depend on formatting, workflow lint, ShellCheck, protocol history, strict Clippy, Rust tests, TypeScript, Wasm matches and real WebSocket tests. A fixture connects two native clients. Four live Durable Objects play through a round and a rematch.

The six client jobs run in parallel after those checks pass. Only successful runs on the current main commit may publish. Every platform must pass before any public release or deployment. The release includes a SHA-256 manifest, and each native GitHub environment downloads and verifies its own files. GitHub Pages serves the exact Web archive tested in Chromium. The workflow never publishes a Cloudflare Worker or submits a build to an app store.

Download `SHA256SUMS` beside your chosen file. On Linux, run `sha256sum --ignore-missing -c SHA256SUMS`. On macOS, compare `shasum -a 256 FILE` with its entry. On Windows, use `Get-FileHash FILE -Algorithm SHA256`.

## Desktop

- Windows uses 64-bit Rust MSVC and Visual Studio C++ Build Tools. Run `./scripts/package-windows.ps1` in PowerShell.
- Linux uses x86-64 Rust, X11, Vulkan and ALSA. On Ubuntu install `libasound2-dev libudev-dev libxkbcommon-dev libx11-dev libxi-dev`. Run `scripts/package-linux.sh`. CI renders a practice match with Mesa on Xvfb.
- macOS uses the Xcode command line tools. Run `scripts/package-macos.sh` for the current machine. For a universal app, install both targets with `rustup target add aarch64-apple-darwin x86_64-apple-darwin` and run `scripts/package-macos.sh --universal`. The app uses a local ad hoc signature. Building from source is an option if macOS blocks an unnotarized download.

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
