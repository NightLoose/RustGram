#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-2.0-or-later
set -euo pipefail
cd "$(dirname "$0")/.."
: "${JAVA_HOME:=$(dirname "$(dirname "$(readlink -f "$(command -v javac)")")")}"
d=$(mktemp -d)
trap 'rm -rf "$d"' EXIT
m=../../src/main/java/org/telegram/messenger
base=4a0740dc2a41e53bbb563eee9dafdcf3999bb8d7
git show "$base:TMessagesProj/src/main/java/org/telegram/messenger/FileLoaderPriorityQueue.java" | sed 's/FileLoaderPriorityQueue/OriginalQueue/g' >"$d/OriginalQueue.java"
git show "$base:TMessagesProj/src/main/java/org/telegram/messenger/LocaleController.java" >"$d/LocaleController.java"
python3 - "$d" <<'PY'
import sys
from pathlib import Path
d=Path(sys.argv[1])
s=(d/'LocaleController.java').read_text()
i=s.index('    public String getTranslitString(String src, boolean ru, boolean onlyEnglish)')
j=s.index('    abstract public static class PluralRules',i)
(d/'OriginalSearch.java').write_text('''package org.telegram.messenger;
import java.util.HashMap;
class OriginalSearch {
    private HashMap<String,String> translitChars, ruTranslitChars;
'''+s[i:j]+'}\n')
PY
cargo build --release --lib --frozen --target-dir "$d/target"
"${CXX:-c++}" -O3 -std=c++17 -fPIC -shared -I"$JAVA_HOME/include" -I"$JAVA_HOME/include/linux" bridge.cpp "$d/target/release/libtelegram_client_core.a" -lpthread -ldl -lm -o "$d/libbridge.so"
"$JAVA_HOME/bin/javac" -encoding UTF-8 -d "$d" "$m"/{RustCore,DownloadRanges,FileLoaderPriorityQueue}.java "$d"/{OriginalQueue,OriginalSearch}.java tests/CompareJava.java
"$JAVA_HOME/bin/java" -Xms256m -Xmx512m -ea -cp "$d" org.telegram.messenger.CompareJava "$d/libbridge.so" "$@"
