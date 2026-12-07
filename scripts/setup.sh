#!/usr/bin/env bash
# Downloads the Android toolchain into sdk/ and adds the Android target to
# your rustup. Safe to re-run: anything already there is skipped, so delete a
# directory under sdk/ to fetch it again.
#
#   sdk/android/platform-tools   adb, through scripts/adb.py
#   sdk/android/ndk              clang + sysroot for linking liblauncher.so
#   sdk/android/build-tools      aapt2, zipalign, apksigner
#   sdk/android/platform         android.jar, for aapt2 to link the manifest
#   sdk/jre                      Java, which apksigner and keytool need
#
# Pinned with checksums from Google's SDK repository
# (dl.google.com/android/repository/repository2-3.xml) and Adoptium.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
SDK=$ROOT/sdk
GOOGLE=https://dl.google.com/android/repository

# name  url  sha  directory the archive unpacks to
fetch() {
    local name=$1 url=$2 sum=$3 dest=$4
    if [[ -d $dest ]]; then
        echo "ok      $name"
        return
    fi
    echo "fetch   $name"
    local tmp
    tmp=$(mktemp -d "$SDK/.download.XXXXXX")
    trap 'rm -rf "$tmp"' RETURN
    curl -fL --progress-bar -o "$tmp/archive" "$url"
    local hash=sha1sum
    (( ${#sum} == 64 )) && hash=sha256sum
    echo "$sum  $tmp/archive" | $hash -c --quiet
    mkdir "$tmp/out"
    case $url in
        *.zip) unzip -q "$tmp/archive" -d "$tmp/out" ;;
        *) tar xzf "$tmp/archive" -C "$tmp/out" ;;
    esac
    # Each archive holds one top-level directory; rename it to what we want.
    mkdir -p "$(dirname "$dest")"
    mv "$tmp/out"/* "$dest"
}

need() { command -v "$1" >/dev/null || { echo "missing: $1 ($2)" >&2; exit 1; }; }
need curl "to download"
need python3 "for adb and the scripts that talk to the TV"
need unzip "to unpack the SDK"
need zip "build.sh packs the APK with it"
need rustup "the system Rust, via rustup"

mkdir -p "$SDK"
fetch ndk-r29 \
    $GOOGLE/android-ndk-r29-linux.zip \
    87e2bb7e9be5d6a1c6cdf5ec40dd4e0c6d07c30b \
    "$SDK/android/ndk"
fetch build-tools-34 \
    $GOOGLE/build-tools_r34-linux.zip \
    d6d58e0c6925a9e4d9a541e84cd1f405c2f9d2a9 \
    "$SDK/android/build-tools"
fetch platform-35 \
    $GOOGLE/platform-35_r02.zip \
    0bb560a90a7a2cbd0dd8348224d518b638fe7949 \
    "$SDK/android/platform"
fetch jre-21 \
    https://github.com/adoptium/temurin21-binaries/releases/download/jdk-21.0.13%2B9/OpenJDK21U-jre_x64_linux_hotspot_21.0.13_9.tar.gz \
    a535a1df9c6284d9618872984e026ae0352d1f7e9e0605425c0e6114f47351dd \
    "$SDK/jre"

# The TV is 32-bit ARM. This is the one thing installed outside the project.
rustup target add armv7-linux-androideabi

# adb.py pins platform-tools for every OS, so it fetches them for all scripts.
python3 "$ROOT/scripts/adb.py" version >/dev/null && echo "ok      platform-tools"

echo
echo "Done. scripts/build.sh install builds and installs the launcher on the TV."
