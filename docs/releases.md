# Downloads and builds

[Download Farsiege](https://github.com/johannesbremer/Farsiege/releases/latest) or [play in your browser](https://johannesbremer.github.io/Farsiege/).

## Desktop updates

Windows and macOS check for updates at launch. Select **Update & restart** in the lobby to install. If you still use Riftward, download Farsiege manually once.

To verify a manual download, save `SHA256SUMS` and `SHA256SUMS.sig` from the same release. Verify the signature from a trusted checkout.

```sh
cargo run --locked -p rift-update-signature -- verify crates/client/update-rfc10073.pub /path/to/SHA256SUMS /path/to/SHA256SUMS.sig
```

Continue only if verification succeeds and the first line of `SHA256SUMS` matches the release tag. Compare the package hash with its entry using `Get-FileHash FILE -Algorithm SHA256` on Windows, `shasum -a 256 FILE` on macOS or `sha256sum FILE` on Linux.

## Linux Flatpak

Requires Wayland and Vulkan. Download the Flatpak matching `flatpak --default-arch`, then run these commands in the download directory.

```sh
flatpak install --user "./Farsiege-linux-$(flatpak --default-arch).flatpak"
flatpak run --user io.github.johannesbremer.riftward
```

The game has network, Wayland and GPU access. Sound is off by default because PulseAudio also grants microphone access. To enable sound for one launch, run `flatpak run --user --socket=pulseaudio io.github.johannesbremer.riftward`.

## Local builds

Run commands from the repository root. See the [shipping workflow](../.github/workflows/ship.yml) for exact dependencies and tests.

| Platform | Requirements | Command |
| --- | --- | --- |
| Windows | x64 Rust MSVC, Visual Studio C++ Build Tools, Windows SDK, Inno Setup 6 | `./scripts/package-windows.ps1` |
| macOS | Xcode command line tools, `pipx install dmgbuild==2.0.0` | `scripts/package-macos.sh` (add `--universal` with both Apple Darwin targets installed) |
| Linux | Flatpak, desktop-file-utils, Freedesktop SDK and Platform 26.08 | `scripts/package-linux.sh` on the target architecture |
| Android | JDK 21, Android SDK 36, Build Tools 36.0.0, NDK 29.0.14206865, `ANDROID_HOME`, Rust target `aarch64-linux-android` | `scripts/package-android.sh` |
| iOS | Apple Silicon Mac, Xcode, Simulator, Rust targets `aarch64-apple-ios` and `aarch64-apple-ios-sim` | `scripts/package-ios.sh` then `scripts/test-ios.sh` |

Android test builds use disposable signing keys. Uninstall the previous test build before installing a new one. The iOS device IPA needs signing and provisioning.

### Web

Use Node 24. If the Wasm CLI is missing, follow the install command printed by the second step.

```sh
rustup target add wasm32-unknown-unknown
scripts/find-wasm-bindgen.sh
scripts/build-web.sh
npm --prefix clients/web ci
clients/web/node_modules/.bin/playwright install chromium --only-shell
npm --prefix clients/web test
```

Serve `dist/web` over HTTP or HTTPS with the Wasm MIME type `application/wasm`.

## Release key management

The publish job signs `SHA256SUMS` with the Actions secret `RIFTWARD_RFC10073_SIGNING_KEY` and verifies it against the [public key](../crates/client/update-rfc10073.pub). Rotate keys while the current key can still sign a build that trusts its successor. If the key is lost or compromised, distribute a fresh build and public key through an independently trusted channel.
