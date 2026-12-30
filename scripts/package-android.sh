#!/usr/bin/env bash
# Pure NativeActivity. Android's SDK tools can assemble this APK without Java app code.
set -euo pipefail
cd "$(dirname "$0")/.."
: "${ANDROID_HOME:?Set ANDROID_HOME to the Android SDK directory}"
export ANDROID_NDK_HOME="${ANDROID_NDK_HOME:-$ANDROID_HOME/ndk/29.0.14206865}"
case "$(uname -s)" in
  Linux) host=linux-x86_64 ;;
  Darwin) host=darwin-x86_64 ;;
  *) echo "Use a macOS or Linux build host." >&2; exit 1 ;;
esac
ndk="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/$host"
sdk="$ANDROID_HOME/build-tools/36.0.0"
target="${CARGO_TARGET_DIR:-target}"
triple=aarch64-linux-android
export CC_aarch64_linux_android="$ndk/bin/${triple}28-clang"
export CXX_aarch64_linux_android="$ndk/bin/${triple}28-clang++"
export AR_aarch64_linux_android="$ndk/bin/llvm-ar"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$CC_aarch64_linux_android"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS="-C link-arg=-Wl,-z,max-page-size=16384"
cargo clippy --locked -p farsiege --lib --release --target "$triple" -- -D warnings
cargo rustc --locked -p farsiege --lib --release --target "$triple" --crate-type cdylib
mkdir -p dist "$target"
# Do not put an APK staging directory or signing material in a shared Cargo cache.
stage=$(mktemp -d "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/farsiege-android.XXXXXX")
trap 'rm -rf -- "$stage"' EXIT
mkdir -p "$stage"/{lib/arm64-v8a,res/drawable-nodpi,assets}
cp assets/farsiege.png "$stage/res/drawable-nodpi/"
cp assets/fonts/OFL.txt "$stage/assets/Barlow-OFL.txt"
so="$stage/lib/arm64-v8a/libfarsiege.so"
"$ndk/bin/llvm-strip" --strip-unneeded "$target/$triple/release/libfarsiege.so" -o "$so"
"$ndk/bin/llvm-readelf" --dyn-syms --wide "$so" >"$stage/symbols"
grep -E ' GLOBAL +DEFAULT +[0-9]+ +ANativeActivity_onCreate$' "$stage/symbols"
grep -E ' GLOBAL +DEFAULT +[0-9]+ +android_main$' "$stage/symbols"
"$ndk/bin/llvm-readelf" -d "$so" >"$stage/needed"
if grep -Fq 'libc++_shared.so' "$stage/needed"; then
  cp "$ndk/sysroot/usr/lib/$triple/libc++_shared.so" "$stage/lib/arm64-v8a/"
fi
"$sdk/aapt2" compile --dir "$stage/res" -o "$stage/resources.zip"
"$sdk/aapt2" link -I "$ANDROID_HOME/platforms/android-36/android.jar" \
  --manifest clients/android/AndroidManifest.xml --version-code "${GITHUB_RUN_NUMBER:-1}" \
  --version-name "${RELEASE_VERSION:-0.2.0}" --replace-version \
  -A "$stage/assets" -o "$stage/raw.apk" "$stage/resources.zip"
(cd "$stage" && zip -0 -q raw.apk lib/arm64-v8a/*.so)
"$sdk/zipalign" -P 16 -f 4 "$stage/raw.apk" "$stage/aligned.apk"
# Keep development credentials out of the APK, the source tree and uploaded artifacts.
# A local distributor can set a persistent keystore and alias to enable in-place updates.
if [[ -z "${RIFTWARD_KEYSTORE:-}" ]]; then
  RIFTWARD_KEYSTORE="$stage/test.keystore"
  RIFTWARD_KEY_ALIAS=farsiege
  export RIFTWARD_KEY_PASSWORD
  RIFTWARD_KEY_PASSWORD=$(openssl rand -hex 24)
  keytool -genkeypair -keystore "$RIFTWARD_KEYSTORE" -alias "$RIFTWARD_KEY_ALIAS" \
    -storepass:env RIFTWARD_KEY_PASSWORD -keypass:env RIFTWARD_KEY_PASSWORD \
    -keyalg RSA -keysize 3072 -validity 3650 -dname "CN=Farsiege Development"
fi
apk=dist/Farsiege-android-arm64.apk
"$sdk/apksigner" sign --ks "$RIFTWARD_KEYSTORE" --ks-key-alias "${RIFTWARD_KEY_ALIAS:?}" \
  --ks-pass env:RIFTWARD_KEY_PASSWORD --key-pass env:RIFTWARD_KEY_PASSWORD \
  --v4-signing-enabled false --out "$apk" "$stage/aligned.apk"
"$sdk/apksigner" verify --verbose "$apk"
"$sdk/zipalign" -c -P 16 4 "$apk"
"$sdk/aapt" dump badging "$apk" >"$stage/badging"
grep -F "launchable-activity: name='android.app.NativeActivity'" "$stage/badging"
grep -F "native-code: 'arm64-v8a'" "$stage/badging"
