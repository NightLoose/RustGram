#!/usr/bin/env bash
# Compare against the pristine Android checkout, with no network or user data.
set -euo pipefail
cd "$(dirname "$0")/.."
: "${JAVA_HOME:=$(dirname "$(dirname "$(readlink -f "$(command -v javac)")")")}"
OUT=$(mktemp -d)
trap 'rm -rf "$OUT"' EXIT
base=4a0740dc2a41e53bbb563eee9dafdcf3999bb8d7
mkdir "$OUT/original"
for f in NativeByteBuffer.{h,cpp} BuffersStorage.{h,cpp}; do
    git show "$base:TMessagesProj/jni/tgnet/$f" >"$OUT/original/$f"
done
cargo build --frozen --lib --release --target-dir "$OUT/target"
build_codec(){
    local source="$1" name="$2"
    shift 2
    "${CXX:-c++}" -std=c++17 -O1 -I"$source" -I../tgnet -I../prebuild/include \
       -I"$JAVA_HOME/include" -I"$JAVA_HOME/include/linux" -include jni.h -include cstdint \
       -include sys/time.h -include memory -include vector tests/wire-diff.cpp \
       "$source"/{NativeByteBuffer,BuffersStorage}.cpp ../tgnet/{ByteArray,FileLog}.cpp \
       "$@" -lpthread -ldl -lm -o "$OUT/$name"
    "$OUT/$name" >"$OUT/$name.bin"
}
build_codec "$OUT/original" reference
build_codec ../tgnet port "$OUT/target/release/libtelegram_client_core.a"
cmp "$OUT/reference.bin" "$OUT/port.bin"
echo "4096 measurements matched upstream byte for byte, $(wc -c <"$OUT/port.bin") bytes"
sha256sum "$OUT/port.bin" | cut -d' ' -f1
