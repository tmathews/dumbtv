#!/usr/bin/env bash
# Builds build/dumbtv-launcher.apk. `./build.sh install` also installs it on the TV.
#
# No Gradle: cargo builds liblauncher.so, aapt2 turns the manifest into an
# APK, the .so is zipped in under lib/, then zipalign and apksigner. The APK
# has no dex (android:hasCode="false").
set -euo pipefail

ROOT=$(cd "$(dirname "$0")" && pwd)
source "$ROOT/env.sh"

API=28 # Android 9, what the TV runs
TARGET=armv7-linux-androideabi
OUT=$ROOT/build
KEYSTORE=$ROOT/launcher.keystore

export CARGO_TARGET_ARMV7_LINUX_ANDROIDEABI_LINKER=$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin/armv7a-linux-androideabi$API-clang
cargo build --release --target $TARGET --manifest-path "$ROOT/launcher/Cargo.toml"

rm -rf "$OUT" && mkdir -p "$OUT/apk/lib/armeabi-v7a"
cp "$ROOT/launcher/target/$TARGET/release/liblauncher.so" "$OUT/apk/lib/armeabi-v7a/"

"$BUILD_TOOLS/aapt2" link -o "$OUT/unaligned.apk" \
    --manifest "$ROOT/launcher/AndroidManifest.xml" \
    -I "$PLATFORM/android.jar" \
    --min-sdk-version $API --target-sdk-version $API \
    --version-code 1 --version-name 1.0
(cd "$OUT/apk" && zip -qr "$OUT/unaligned.apk" lib)
"$BUILD_TOOLS/zipalign" -p -f 4 "$OUT/unaligned.apk" "$OUT/aligned.apk"

# Keep this file: the TV refuses updates signed with a different key.
if [[ ! -f $KEYSTORE ]]; then
    keytool -genkeypair -keystore "$KEYSTORE" -storepass android -keypass android \
        -alias launcher -keyalg RSA -keysize 2048 -validity 36500 -dname CN=dumbtv
fi
"$BUILD_TOOLS/apksigner" sign --ks "$KEYSTORE" --ks-pass pass:android \
    --out "$OUT/dumbtv-launcher.apk" "$OUT/aligned.apk"
rm -rf "$OUT/apk" "$OUT/unaligned.apk" "$OUT/aligned.apk" "$OUT"/*.idsig
ls -l "$OUT/dumbtv-launcher.apk"

if [[ ${1:-} == install ]]; then
    adb install -r "$OUT/dumbtv-launcher.apk"
    adb shell cmd package set-home-activity dev.dumbtv.launcher/android.app.NativeActivity
fi
