#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-2.0-or-later
# Run prepare.sh first. Build the ARM64 debug app in this checkout only.
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd -P)
cd -- "${1:-Telegram-Android}"
if [[ ! -f TMessagesProj/jni/client-core/core.h || "$(git rev-parse HEAD)" != 4a0740dc2a41e53bbb563eee9dafdcf3999bb8d7 ]]; then
    echo 'Pass the directory created with prepare.sh.' >&2
    exit 1
fi
: "${ANDROID_HOME:?Set ANDROID_HOME to the Android SDK path}"
: "${JAVA_HOME:?Set JAVA_HOME to the JDK 17 path}"
export ANDROID_NDK_HOME="$ANDROID_HOME/ndk/27.2.12479018"
export PATH="$JAVA_HOME/bin:$ANDROID_HOME/cmake/3.22.1/bin:$ANDROID_HOME/build-tools/36.0.0:$PATH"
test -f "$ANDROID_NDK_HOME/build/cmake/android.toolchain.cmake" || { echo 'Missing NDK r27c' >&2; exit 1; }
command -v cargo >/dev/null
rustup target add aarch64-linux-android
cargo fetch --locked --manifest-path TMessagesProj/jni/client-core/Cargo.toml
# Only modules needed by the application targets. Upstream ships the other
# static archives and headers with this exact parent commit.
git submodule update --init --depth 1 --jobs 4 -- \
    TMessagesProj_Modules/{media,jlatexmath} \
    TMessagesProj/jni/{tlottie,td,tgcalls,tinylid,mtproto-engine,voip/webrtc} \
    TMessagesProj/jni/third_party/{absl,boringssl,boost-regex,dav1d,ffmpeg,libprisma,libsrtp,libvpx,libyuv,openh264,sframe,xiph/ogg,xiph/opus,xiph/opusfile}
B="$PWD/build/rust-arm64"
OUT="$PWD/build/rust-jni"
cmake -G Ninja -S TMessagesProj/jni -B "$B" \
    -DCMAKE_TOOLCHAIN_FILE="$ANDROID_NDK_HOME/build/cmake/android.toolchain.cmake" \
    -DANDROID_STL=c++_static -DANDROID_PLATFORM=android-23 \
    -DANDROID_ABI=arm64-v8a -DANDROID_SUPPORT_FLEXIBLE_PAGE_SIZES=ON \
    -DCMAKE_BUILD_TYPE=Release -DCMAKE_CXX_FLAGS_RELEASE="-O1 -DNDEBUG -g0 -fno-lto" \
    -DCMAKE_C_FLAGS_RELEASE="-O1 -DNDEBUG -g0 -fno-lto"
cmake --build "$B" --target tmessages.49 twidget -j "${JOBS:-4}"
mkdir -p "$OUT/arm64-v8a"
cp "$B/libtmessages.49.so" "$B/libtwidget.so" "$OUT/arm64-v8a/"
if [[ -n ${GRADLE_BIN:-} ]]; then
    gradle_cmd=("$GRADLE_BIN")
else
    gradle_cmd=(bash gradlew)
fi
"${gradle_cmd[@]}" --no-daemon --no-parallel --max-workers=2 \
    '-Dorg.gradle.jvmargs=-Xmx4000m -XX:ActiveProcessorCount=3 -XX:+UseSerialGC -XX:MaxMetaspaceSize=800m -Dfile.encoding=UTF-8' \
    -Pkotlin.compiler.execution.strategy=in-process -Pandroid.injected.testOnly=false \
    "-Pandroid.aapt2FromMavenOverride=$ANDROID_HOME/build-tools/36.0.0/aapt2" "-PrustDebugLibs=$OUT" :TMessagesProj_App:assembleAfatDebug
for d in outputs intermediates; do
    apk="$PWD/TMessagesProj_App/build/$d/apk/afat/debug/app.apk"
    if [[ -s "$apk" ]]; then
        bash "$HERE/check-apk.sh" "$apk"
        printf 'APK %s\n' "$apk"
        exit 0
    fi
done
echo 'APK missing after Gradle build' >&2
exit 1
