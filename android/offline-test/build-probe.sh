#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-2.0-or-later
# Build a disposable network-free test app with its own throwaway signature.
# Usage: bash build-probe.sh /path/to/Telegram-Android /path/to/Probe.apk
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
tg=$(cd "$1/TMessagesProj" && pwd)
m=$tg/src/main/java/org/telegram/messenger
c=$tg/src/main/java/org/telegram/ui/Components
sdk=${ANDROID_HOME:?}
ndk=${ANDROID_NDK_HOME:?}/toolchains/llvm/prebuilt/linux-x86_64/bin
android=$sdk/platforms/android-36/android.jar
d=$(mktemp -d)
trap 'rm -rf "$d"' EXIT
export PATH="$sdk/build-tools/36.0.0:$PATH"
mkdir -p "$d"/{classes,lib/arm64-v8a}
python3 - "$c" "$d" "$here" <<'PY'
from pathlib import Path
import sys
src=(Path(sys.argv[1])/'RustGramPalette.java').read_text()
(Path(sys.argv[2])/'RustGramPalette.java').write_text('''package org.telegram.ui.Components;
import android.text.*;
import android.text.style.*;
import org.telegram.messenger.RustGramTags;
import org.telegram.tgnet.TLRPC;
public final class RustGramPalette {
'''+next(line for line in src.splitlines() if 'static final String PREFIX' in line)+'\n'+src[src.index('    public static CharSequence render('):])
# Add counters to two test-only copies. The editor still uses the original unmodified class.
for version,source in [('ArtR7',Path(sys.argv[3])/'ArtR7.java.inc'),('ArtR8',Path(sys.argv[1])/'RustGramArt.java')]:
    code=source.read_text().replace('RustGramArt',version).replace('new LinearGradient(', 'counted(')
    code=code[:code.rindex('}')] + """
    public static int allocations;
    private static LinearGradient counted(float a,float b,float c,float d,int e,int f,Shader.TileMode mode){
        allocations++;return new LinearGradient(a,b,c,d,e,f,mode);
    }
    private static LinearGradient counted(float a,float b,float c,float d,int[] e,float[] f,Shader.TileMode mode){
        allocations++;return new LinearGradient(a,b,c,d,e,f,mode);
    }
}
"""
    (Path(sys.argv[2])/(version+'.java')).write_text(code)
PY
javac -encoding UTF-8 -source 8 -target 8 -classpath "$android" -d "$d/classes" "$here"/{TLRPC,Probe,Utilities,ConnectionsManager,MediaChecks,EditorChecks,MotionChecks,LiveEditor}.java "$m"/{RustCore,RustGramGrant,RustGramTags,RustGramSync,SecureDocumentKey}.java "$m/secretmedia/EncryptedFileInputStream.java" "$c/RustGramArt.java" "$c/RustGramTagEditor.java" "$d/RustGramPalette.java" "$d/ArtR7.java" "$d/ArtR8.java"
jar cf "$d/all.jar" -C "$d/classes" .
d8 --min-api 23 --lib "$android" --output "$d" "$d/all.jar"
core="$tg/jni/client-core"
echo '#include "media_ctr.h"' >"$d/ctr.c"
"$ndk/aarch64-linux-android23-clang" -I"$core" -I"$tg/jni/third_party/boringssl/include" -fPIC -O2 -c "$d/ctr.c" -o "$d/ctr.o"
cargo build --manifest-path "$core/Cargo.toml" --lib --frozen --target aarch64-linux-android --release --target-dir "$d/target"
"$ndk/aarch64-linux-android23-clang++" -std=c++17 -O2 -Wl,-z,max-page-size=16384 -fPIC -shared -static-libstdc++ -Wl,--gc-sections -s "$core/bridge.cpp" "$d/ctr.o" "$tg/jni/prebuild/lib/arm64-v8a/libcrypto.a" "$d/target/aarch64-linux-android/release/libtelegram_client_core.a" -lm -ldl -llog -o "$d/lib/arm64-v8a/libprobe.so"
aapt2 link -I "$android" --manifest "$here/AndroidManifest.xml" -o "$d/app.apk"
(cd "$d" && zip -q app.apk classes.dex lib/arm64-v8a/libprobe.so)
zipalign -P 16 -f 4 "$d/app.apk" "$d/aligned.apk"
pass=$(openssl rand -hex 16)
export PROBE_PASS="$pass"
keytool -genkeypair -alias probe -storetype PKCS12 -keyalg RSA -keysize 2048 -validity 2 -dname 'CN=Offline Test' -keystore "$d/test.p12" -storepass:env PROBE_PASS
apksigner sign --ks "$d/test.p12" --ks-pass env:PROBE_PASS --out "$2" "$d/aligned.apk"
apksigner verify "$2"
