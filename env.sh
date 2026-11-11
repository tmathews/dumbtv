# Source this to use the project's Android toolchain (see setup.sh):
# `source env.sh`, then `adb shell ...` talks to the TV. Rust is the system
# one; everything Android lives under sdk/.
OLDTV=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
TV=${TV:-192.168.1.240:5555}

export JAVA_HOME=$OLDTV/sdk/jre
export ANDROID_SERIAL=$TV
NDK=$OLDTV/sdk/android/ndk
BUILD_TOOLS=$OLDTV/sdk/android/build-tools
PLATFORM=$OLDTV/sdk/android/platform
export PATH=$OLDTV/sdk/android/platform-tools:$JAVA_HOME/bin:$PATH

# adb over the network drops after the TV sleeps; reconnect quietly.
adb connect "$TV" >/dev/null 2>&1 || true
