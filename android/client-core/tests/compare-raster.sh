#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-2.0-or-later
# Extract the actual algorithms from the immutable Telegram Android base.
# Run from a prepared checkout. No photos, microphone or account used.
set -euo pipefail
cd "$(dirname "$0")/.."
d=$(mktemp -d)
trap 'rm -rf "$d"' EXIT
base=4a0740dc2a41e53bbb563eee9dafdcf3999bb8d7
git show "$base:TMessagesProj/jni/image.cpp" > "$d/image.cpp"
git show "$base:TMessagesProj/jni/audio.c" > "$d/audio.c"
python3 - "$d" <<'PY'
from pathlib import Path
import sys
d=Path(sys.argv[1])
src=(d/'image.cpp').read_text()
part=src[src.index('static inline uint64_t getColors('):src.index('JNIEXPORT jboolean JNICALL Java_org_telegram_messenger_Utilities_drawDitheredGradient')]
start=src.index('Java_org_telegram_messenger_Utilities_averageBitmapColor(')
part+='\nint '+src[start:src.index('\n}',start)+2]
# The upstream MAX macro has no parentheses around its ternary expression.
# Keep it intact and compile a second, single-edit oracle for the top border.
stack=part[part.index('JNIEXPORT void Java_org_telegram_messenger_Utilities_stackBlurBitmap'):part.index('int Java_org_telegram_messenger_Utilities_averageBitmapColor')]
assert stack.count('yi = MAX(0, yp) + x;')==1
fixed=stack.replace('yi = MAX(0, yp) + x;', 'yi = (MAX(0, yp)) + x;').replace('Java_org_telegram_messenger_Utilities_stackBlurBitmap','correctedStackBlur')
(d/'original.inc').write_text(part+'\n'+fixed)
src=(d/'audio.c').read_text()
part=src[src.index('static inline void set_bits('):src.index('int16_t *sampleBuffer = NULL;')]
part=part.replace('jclass class','jclass unused').replace('(*env)->','env->').replace('uint16_t *samples = calloc','uint16_t *samples = (uint16_t*)calloc').replace('uint8_t *bytes = calloc','uint8_t *bytes = (uint8_t*)calloc')
(d/'audio.inc').write_text(part)
PY
if [[ "${RUSTGRAM_ARM64:-0}" == 1 ]]; then
    ndk=${ANDROID_NDK_HOME:?Set ANDROID_NDK_HOME}/toolchains/llvm/prebuilt/linux-x86_64/bin
    target=aarch64-linux-android
    cargo build --lib --frozen --release --target "$target" --target-dir "$d/target"
    "$ndk/${target}29-clang++" -std=gnu++17 -O3 -static -I"$d" tests/raster.cpp \
        "$d/target/$target/release/libtelegram_client_core.a" -ldl -lm -o "$d/check"
    # Emulation is for compatibility checks, never timings.
    qemu-aarch64 "$d/check" check
    exit 0
fi
cargo build --lib --frozen --release --target-dir "$d/target"
"${CXX:-c++}" -std=gnu++17 -O3 -I"$d" tests/raster.cpp "$d"/target/release/libtelegram_client_core.a -lpthread -lm -ldl -o "$d/check"
"$d/check" "$@"
