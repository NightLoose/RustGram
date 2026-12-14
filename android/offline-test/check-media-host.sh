#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-2.0-or-later
# Linux/JDK/OpenSSL smoke test for the same Java stream, JNI wrapper and Rust offsets.
# Only this auxiliary test maps BoringSSL's CTR API to OpenSSL; Android links BoringSSL.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
tg=$(cd "$1/TMessagesProj" && pwd)
m=$tg/src/main/java/org/telegram/messenger
core=$tg/jni/client-core
: "${JAVA_HOME:=$(dirname "$(dirname "$(readlink -f "$(command -v javac)")")")}"
d=$(mktemp -d)
trap 'rm -rf "$d"' EXIT
mkdir -p "$d"/openssl
cat >"$d/openssl/mem.h" <<'EOF'
#include <openssl/crypto.h>
#include <openssl/modes.h>
#define AES_ctr128_encrypt(...) CRYPTO_ctr128_encrypt(__VA_ARGS__, (block128_f)AES_encrypt)
EOF
echo '#include "media_ctr.h"' > "$d/ctr.c"
cat >"$d/Probe.java" <<'EOF'
package org.telegram.messenger;
public final class Probe {
    static void expect(boolean ok,String error){if(!ok)throw new AssertionError(error);}
    public static void main(String[] args)throws Exception {
        System.load(args[0]);
        MediaChecks.run(new java.io.File(args[1]));
        System.out.println("PASS direct and array CTR at nine offsets, bounds, short read, EOF, skip, incomplete key and CBC stream");
    }
}
EOF
cargo build --manifest-path "$core/Cargo.toml" --frozen --release --lib --target-dir "$d/target"
cc -O2 -Wno-deprecated-declarations -fPIC -shared -I"$d" -I"$core" -I"$JAVA_HOME/include" -I"$JAVA_HOME/include/linux" "$d/ctr.c" "$d/target/release/libtelegram_client_core.a" -lcrypto -ldl -lpthread -lm -o "$d/libmedia.so"
"$JAVA_HOME/bin/javac" -encoding UTF-8 -d "$d" "$d/Probe.java" "$here"/{MediaChecks,Utilities}.java "$m/SecureDocumentKey.java" "$m/secretmedia/EncryptedFileInputStream.java"
"$JAVA_HOME/bin/java" -ea -Xcheck:jni -cp "$d" org.telegram.messenger.Probe "$d/libmedia.so" "$d"
