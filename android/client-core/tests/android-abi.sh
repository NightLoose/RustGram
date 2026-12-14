#!/usr/bin/env bash
# Linux, NDK r27c, qemu-user. Runs the exact Android-target Rust staticlib
# through the C++ adapter using Bionic, without a device or an Android account.
set -euo pipefail
cd "$(dirname "$0")/.."
ndk=${ANDROID_NDK_HOME:?Set ANDROID_NDK_HOME}/toolchains/llvm/prebuilt/linux-x86_64/bin
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT
for target in "${@:-aarch64-linux-android}"; do
    case "$target" in
      aarch64-linux-android) compiler="$target"; emulator=qemu-aarch64 ;;
      armv7-linux-androideabi) compiler=armv7a-linux-androideabi; emulator=qemu-arm ;;
      i686-linux-android) compiler="$target"; emulator=qemu-i386 ;;
      x86_64-linux-android) compiler="$target"; emulator="" ;;
      *) echo "Unsupported ABI $target" >&2; exit 1 ;;
    esac
    cargo build --release --frozen --lib --target "$target" --target-dir "$out/target"
    echo "Testing $target"
    "$ndk/${compiler}29-clang++" -std=c++17 -O1 -static -include jni.h -include cstdint \
        -include memory -include vector -include sys/time.h -I../tgnet -I../prebuild/include \
        tests/interop.cpp ../tgnet/{NativeByteBuffer,ByteArray,ByteStream,BuffersStorage,FileLog}.cpp \
        "$out/target/$target/release/libtelegram_client_core.a" -ldl -lm -o "$out/check"
    $emulator "$out/check"
done
