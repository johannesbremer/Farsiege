# Builds and signing

[Check and ship](../.github/workflows/ship.yml) runs on pull requests, pushes to main and manual dispatch. The client jobs depend on formatting, workflow lint, ShellCheck, protocol history, strict Clippy, Rust tests, TypeScript, Wasm matches and real WebSocket tests. A fixture connects two native clients. Four live Durable Objects play through a round and a rematch.

Seven client jobs run in parallel after those checks pass, including native x86-64 and ARM64 Linux jobs. Only successful runs on the current main commit may publish. Every job must pass before any public release or deployment. The release includes eight packages, a SHA-256 manifest and its detached RFC 10073 signature. Each native GitHub environment downloads and verifies its own files. GitHub Pages serves the exact Web archive tested in Chromium. After Pages and the native deployments succeed, the workflow uploads the tested room Wasm and Worker code to the existing Cloudflare service. It verifies the commit and protocol at `https://server.farsiege.app/health`. The GitHub Actions secret `CLOUDFLARE_API_TOKEN` needs Workers Scripts Edit on the owning account. Version deployments preserve routes and require any new Durable Object migrations to be handled separately.

The protocol number is part of each room ID. Existing sockets keep playing on the previous simulation while Cloudflare defers active Durable Object updates for up to 24 hours. This is best effort. A runtime restart or a room active beyond that limit can still disconnect players. On a new connection, close code 4001 means the client needs an update and 4002 means the server is older. No client reloads or installs an update automatically during a match.

Download `SHA256SUMS` and `SHA256SUMS.sig` beside your chosen file. Authenticate the manifest as described below before comparing hashes. On Linux, run `sha256sum --ignore-missing -c SHA256SUMS`. On macOS, compare `shasum -a 256 FILE` with its entry. On Windows, use `Get-FileHash FILE -Algorithm SHA256`.

## Desktop updates

If you have Riftward installed, download Farsiege manually once. Older updaters look for the original filenames. Farsiege keeps the existing application IDs, preferences directory and browser storage keys so players can keep their settings. The room service and signing credentials also retain their original names.

Select **i** in the lobby or press **I** to see the installed version on any platform. In a Windows or macOS browser, select the download below the version to get Windows Setup or the universal macOS DMG.

Published Windows and macOS builds check the latest public GitHub release at startup. Select **Check for updates** in the info panel to check again. Select **Update & restart** in the lobby to download and install it. You can keep playing offline or ignore the offer. If installation fails, retry from the lobby or download the release manually. Keep the executable or app in a folder you can write to.

The shipping workflow embeds `RIFTWARD_UPDATE_VERSION` in the desktop builds and publishes the matching `v0.1.<run number>` tag. The updater verifies the composite signature on `SHA256SUMS` with its embedded [public key](../crates/client/update-rfc10073.pub), checks the signed release tag and selects the platform’s SHA-256 digest. It verifies the download before extraction or replacement. A missing signature, a changed manifest, a different tag or a mismatched file prevents installation. Local builds omit the variable and skip the check. Builds predating the updater need one manual upgrade.

Farsiege uses [RFC 10073](https://www.rfc-editor.org/rfc/rfc10073.html) suite `id-MLDSA87-ECDSA-P384-SHA512` (OID `1.3.6.1.5.5.7.6.49`). Both ML-DSA-87 and ECDSA P-384 must verify. The message is the exact bytes of `SHA256SUMS`, including the first line `# Farsiege v0.1.<run number>` and all line endings. The RFC context is empty. The public key file contains the standard Base64 encoding of the raw composite public key. The detached signature is binary. The verifier accepts no single-algorithm fallback.

To authenticate a manual download, run this from a trusted checkout with the Rust toolchain pinned by this project. Replace the last two paths with your downloaded files. The command exits successfully only if the signature is valid.

```sh
cargo run --locked -p rift-update-signature -- verify crates/client/update-rfc10073.pub /path/to/SHA256SUMS /path/to/SHA256SUMS.sig
```

Check that the first line of the verified manifest names the release you intended to install, then compare the file hash. This signature authenticates Farsiege releases independently of Windows Authenticode and Apple notarization. It cannot protect against a compromised signing workflow or private key.

### Release key management

Only the signing step in the main-branch publish job receives the repository Actions secret `RIFTWARD_RFC10073_SIGNING_KEY` (the Base64-encoded raw composite private key). Publication stops if the secret is missing or the signature fails verification against the checked-in public key. Deployment checks that the downloaded manifest and signature match the verified files byte for byte using SHA-256, then checks the release tag and package hashes. Pull requests and local builds do not need the private key.

Keep the production secret in place. GitHub does not expose its value for retrieval. Plan a key transition while the current key can still sign a release that trusts the successor. If the key is lost or compromised, distribute a fresh build and public key through an independently trusted channel. Existing installations cannot authenticate a replacement key on their own.

## Windows

Download [Windows Setup](https://github.com/johannesbremer/Farsiege/releases/latest/download/Farsiege-windows-x86_64-Setup.exe) and select **Install and play**. Setup installs Farsiege in `%LOCALAPPDATA%\Programs\Farsiege` for your account, creates a Start menu shortcut and launches the game. No administrator access is required. Uninstall through **Settings → Apps → Installed apps**.

For portable use, download [the portable x64 executable](https://github.com/johannesbremer/Farsiege/releases/latest/download/Farsiege-windows-x86_64.exe) and run it directly. Both Windows downloads are unsigned. The game embeds its assets and links the Visual C++ runtime statically. To read the bundled Barlow license in PowerShell, run `.\Farsiege-windows-x86_64.exe --font-license | Out-Host`.

To build locally, use 64-bit Rust MSVC, Visual Studio C++ Build Tools, the Windows SDK and [Inno Setup 6](https://jrsoftware.org/isinfo.php). Run `./scripts/package-windows.ps1` in PowerShell. It checks the linked DLLs and launches the executable from an empty directory to verify the embedded license. Add `-TestRender` to play the Capture the Flag match and check its rendered frame. CI runs this test with Windows' Direct3D software renderer, then checks silent installation, the installed file hash, the Start menu shortcut and uninstallation.

## macOS

Open [the universal DMG](https://github.com/johannesbremer/Farsiege/releases/latest/download/Farsiege-macos-universal.dmg), drag **Farsiege** onto **Applications**, eject the disk image and launch Farsiege from Applications. The same app runs natively on Intel and Apple Silicon. The app uses an ad hoc signature. Building from source is an option if macOS blocks an unnotarized download.

Install the Xcode command line tools and `dmgbuild` with `pipx install dmgbuild==2.0.0` using Python 3.11 or newer. Run `scripts/package-macos.sh` for the current Mac. For a universal image, install both targets with `rustup target add aarch64-apple-darwin x86_64-apple-darwin` and run `scripts/package-macos.sh --universal`. The script packages the same signed bundle in a DMG for installation and a ZIP for updates. It tests the extracted ZIP and mounts the DMG to check the Applications shortcut, Finder layout, app contents, signature and launch.

## Linux Flatpak

On a Linux desktop with Wayland and Vulkan, run `flatpak --default-arch`. Choose [x86_64 for Intel or AMD](https://github.com/johannesbremer/Farsiege/releases/latest/download/Farsiege-linux-x86_64.flatpak) or [aarch64 for ARM64](https://github.com/johannesbremer/Farsiege/releases/latest/download/Farsiege-linux-aarch64.flatpak). Both builds use the same app ID and permissions. Run these commands from the download directory.

```sh
flatpak install --user "./Farsiege-linux-$(flatpak --default-arch).flatpak"
flatpak info --user --show-permissions io.github.johannesbremer.riftward
flatpak run --user io.github.johannesbremer.riftward
```

The [single-file bundle](https://docs.flatpak.org/en/latest/single-file-bundles.html) references Flathub for the Freedesktop 26.08 runtime. The first install may download the runtime and graphics drivers. Once installed, bot matches work offline.

| Default grant | What the game uses it for |
| --- | --- |
| `--share=network` | Connect to multiplayer rooms, including a local server. Flatpak shares the host network namespace, so this also permits local connections. |
| `--socket=wayland` | Show the window and receive keyboard, pointer and touch input. Requires a Wayland session. |
| `--device=dri` | Render the arena with the GPU. |

There is no X11 fallback, shared IPC, host filesystem permission, unrestricted device access, audio socket or additional bus permission. F12 saves to `~/.var/app/io.github.johannesbremer.riftward/data/screenshots/`. For a fully offline launch, use `flatpak run --user --unshare=network io.github.johannesbremer.riftward`.

**Sound is off by default.** Flatpak's [PulseAudio permission](https://docs.flatpak.org/en/latest/sandbox-permissions.html) also permits microphone input. Farsiege only plays sound effects. To grant audio for one launch, use `flatpak run --user --socket=pulseaudio io.github.johannesbremer.riftward`. This does not save an override. CI uses a test socket to verify that access disappears on the next launch.

To package locally, install Flatpak, desktop-file-utils and the Rust build dependencies. On Ubuntu these include `libasound2-dev libudev-dev libxkbcommon-dev libwayland-dev pkg-config`. With Flathub configured for your user, install `org.freedesktop.Sdk//26.08` and `org.freedesktop.Platform//26.08`. Run `scripts/package-linux.sh` on the target architecture. On both architectures, [the sandbox test](../scripts/test-flatpak.sh) installs the bundle, verifies its architecture, rejects extra permissions, checks that a host file stays hidden and renders a bot match under Weston with networking switched off. Then it launches the same Flatpak with its default permissions and checks from a second seat that a real local room acknowledges the player’s input.

## Web

Use Node 24 and the Rust Wasm target. Both web and room binding builds check the wasm-bindgen version against Cargo.lock. Run `scripts/find-wasm-bindgen.sh` to see which CLI they will use. They check PATH, the Cargo target directory, and `target/tools/wasm-bindgen` in the current and primary Git checkouts. Linked worktrees can reuse the primary checkout’s tool without installing another copy.

```sh
rustup target add wasm32-unknown-unknown
scripts/find-wasm-bindgen.sh || cargo install --locked wasm-bindgen-cli --version 0.2.131
scripts/build-web.sh
npm --prefix clients/web ci
clients/web/node_modules/.bin/playwright install chromium --only-shell
npm --prefix clients/web test
```

Serve the contents of `dist/web` over HTTP with the Wasm MIME type `application/wasm`. The HTML loads all assets relative to its own directory. For a browser test against a real local room, install Worker dependencies with `npm --prefix worker ci` and run `RIFTWARD_WEB_ROOM=1 scripts/with-room.sh npm --prefix clients/web test`. A browser may ask for permission to contact a loopback server. Use a secure `wss://` origin for remote multiplayer.

## iOS

CI builds the ARM64 device IPA and the Apple Silicon simulator ZIP. It checks both archives, then installs and launches the app in Simulator. Both builds are available for seven days in the `ci-iOS` artifact on the GitHub Actions run. Neither is published to GitHub Releases.

Use an Apple Silicon Mac with Xcode and an installed iOS simulator runtime.

```sh
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
scripts/package-ios.sh
scripts/test-ios.sh
```

The simulator ZIP includes a signed app bundle. To run a downloaded ZIP, extract it, start an iPhone simulator and use `xcrun simctl install booted Farsiege.app`, then `xcrun simctl launch booted io.github.johannesbremer.riftward`. The separate device IPA is an unsigned development package. A physical phone requires a signing identity, matching app identifier and provisioning profile. CI has no Apple distribution credentials.

## Android

Use Linux or macOS with JDK 21, the Android SDK platform 36, Build Tools 36.0.0 and NDK 29.0.14206865. Set `ANDROID_HOME` to your SDK path and `ANDROID_NDK_HOME` to the NDK if installed separately.

```sh
rustup target add aarch64-linux-android
scripts/package-android.sh
adb install dist/Farsiege-android-arm64.apk
```

The APK uses NativeActivity. The build checks both native entry points, 16 KB ZIP alignment and the APK signature. Default packages are signed using a disposable test key. For repeatable local updates, set `RIFTWARD_KEYSTORE`, `RIFTWARD_KEY_ALIAS` and `RIFTWARD_KEY_PASSWORD` in your private build environment. The keystore and key must share the password. Keep credentials outside version control.
