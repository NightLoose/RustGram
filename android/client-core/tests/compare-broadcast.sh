#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-2.0-or-later
set -euo pipefail
cd "$(dirname "$0")/.."
d=$(mktemp -d)
trap 'rm -rf "$d"' EXIT
base=4a0740dc2a41e53bbb563eee9dafdcf3999bb8d7
git show "$base:TMessagesProj/jni/voip/broadcast/BroadcastPartHeader.cpp" >"$d/Original.cpp"
cargo build --release --frozen --lib --target-dir "$d/target"
"${CXX:-c++}" -std=c++17 -Wall -Wextra -Werror -O2 -I"$d" -I../voip/broadcast tests/CompareBroadcast.cpp ../voip/broadcast/BroadcastPartHeader.cpp "$d/target/release/libtelegram_client_core.a" -ldl -lm -lpthread -o "$d/verify"
"$d/verify"
