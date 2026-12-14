#!/usr/bin/env bash
# Linux, JDK 17+, C++17 and stable Rust (1.85+). Run cargo fetch --locked once before offline testing.
set -euo pipefail
cd "$(dirname "$0")"
: "${JAVA_HOME:=$(dirname "$(dirname "$(readlink -f "$(command -v javac)")")")}"
OUT=$(mktemp -d)
trap 'rm -rf "$OUT"' EXIT
APP=../../src/main/java/org/telegram/messenger
CXX=${CXX:-c++}
cargo fmt --check
cargo clippy --frozen --all-targets -- -D warnings
cargo test --frozen
cargo build --frozen --release --target-dir "$OUT/target"
LIB="$OUT/target/release/libtelegram_client_core.a"
"$CXX" -std=c++17 -O2 -Wall -Wextra -Werror -fPIC -shared -I"$JAVA_HOME/include" -I"$JAVA_HOME/include/linux" bridge.cpp "$LIB" -lpthread -ldl -lm -o "$OUT/libbridge.so"
"$JAVA_HOME/bin/javac" -d "$OUT" "$APP/RustCore.java" "$APP/RustGramGrant.java" "$APP/DownloadRanges.java" tests/BridgeTest.java
"$JAVA_HOME/bin/java" -ea -Xcheck:jni -cp "$OUT" org.telegram.messenger.BridgeTest "$OUT/libbridge.so"
"$CXX" -std=c++17 -O1 -g -I"$JAVA_HOME/include" -I"$JAVA_HOME/include/linux" -include jni.h -include cstdint -include sys/time.h -include memory -include vector -I../tgnet -I../prebuild/include \
  -fsanitize=address,undefined -fno-omit-frame-pointer tests/interop.cpp \
  ../tgnet/{NativeByteBuffer,ByteArray,ByteStream,BuffersStorage,FileLog}.cpp "$LIB" -lpthread -ldl -lm -o "$OUT/interop"
"$OUT/interop"
TMPDIR="$OUT" bash ../voip/tests/host/run.sh
