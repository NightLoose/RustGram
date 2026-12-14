#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-2.0-or-later
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd -P)
BASE=4a0740dc2a41e53bbb563eee9dafdcf3999bb8d7
DEST=${1:-Telegram-Android}
UPSTREAM=${TG_SOURCE:-https://github.com/TelegramMessenger/Telegram-Android.git}
if [[ -e "$DEST" || -L "$DEST" ]]; then
    echo "Choose a new directory. Existing directory left untouched: $DEST" >&2
    exit 1
fi
mkdir -- "$DEST"
cd -- "$DEST"
git init -q
git remote add origin "$UPSTREAM"
git fetch --depth 1 --no-tags origin "$BASE"
git checkout -q --detach FETCH_HEAD
test "$(git rev-parse HEAD)" = "$BASE"
git apply --check "$HERE/android.patch"
git apply "$HERE/android.patch"
mkdir TMessagesProj/jni/client-core
cp -R "$HERE/client-core"/{.gitignore,Cargo.toml,Cargo.lock,src,core.h,media_ctr.h,bridge.cpp,client-core.cmake,test.sh,tests} TMessagesProj/jni/client-core/
git diff --check
printf 'Prepared %s at %s\n' "$(pwd -P)" "$BASE"
