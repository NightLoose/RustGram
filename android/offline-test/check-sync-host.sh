#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-2.0-or-later
# Additional host-side tests. Use the actual R8 implementation with a deterministic
# account registry and RPC fixture. No Android permissions or accounts required.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
tg=$(cd "$1/TMessagesProj" && pwd)
m=$tg/src/main/java/org/telegram/messenger
core=$tg/jni/client-core
: "${JAVA_HOME:=$(dirname "$(dirname "$(readlink -f "$(command -v javac)")")")}"
d=$(mktemp -d)
trap 'rm -rf "$d"' EXIT
echo 'package android.os;public class SystemClock {public static long uptimeMillis(){return 1000000;}public static long elapsedRealtime(){return 999999;}}' > "$d/SystemClock.java"
echo "package android.text;public class TextPaint{}" >"$d/TextPaint.java"
echo "package android.view;public class View{}" >"$d/View.java"
echo 'package android.util;public class LruCache<K,V> extends java.util.HashMap<K,V>{public LruCache(int n){super(n);}}' > "$d/LruCache.java"
cat >"$d/SharedPreferences.java" <<'EOF'
package android.content;
import java.util.HashMap;
public class SharedPreferences {
    private final HashMap<String,Object> map=new HashMap<>();
    public int getInt(String k,int v){return (int)map.getOrDefault(k,v);}
    public long getLong(String k,long v){return (long)map.getOrDefault(k,v);}
    public String getString(String k,String v){return (String)map.getOrDefault(k,v);}
    public boolean getBoolean(String k,boolean v){return (boolean)map.getOrDefault(k,v);}
    public Editor edit(){return new Editor();}
    public class Editor {
        private final HashMap<String,Object> pending=new HashMap<>();
        public Editor putInt(String k,int v){pending.put(k,v);return this;}
        public Editor putLong(String k,long v){pending.put(k,v);return this;}
        public Editor putString(String k,String v){pending.put(k,v);return this;}
        public Editor putBoolean(String k,boolean v){pending.put(k,v);return this;}
        public Editor remove(String k){map.remove(k);return this;}
        public Editor clear(){map.clear();return this;}
        public void apply(){map.putAll(pending);}
        public boolean commit(){apply();return true;}
    }
}
EOF
cat > "$d/RustGramArt.java" <<'EOF'
package org.telegram.ui.Components;
public class RustGramArt {
    public static CharSequence tag(CharSequence name,String code,int style,android.view.View v,long b,android.text.TextPaint p,int w){return tag(name,code);}
    public static CharSequence tag(CharSequence name,String code){
        return code==null||code.equals("00")?name:name+" #"+code.substring(2);
    }
}
EOF
python3 - "$d" "$here" <<'PY'
from pathlib import Path
import sys
d,here=map(Path,sys.argv[1:])
s=(here/'Probe.java').read_text()
s=s[:s.index('        TextPaint p=')]
s='\n'.join(l for l in s.splitlines() if not l.startswith(('import android.','import org.telegram.ui.')) or l=='import android.content.SharedPreferences;')
s=s.replace('public class Probe extends Activity {','''class Activity {
    final java.util.HashMap<String,SharedPreferences> slots=new java.util.HashMap<>();
    SharedPreferences getSharedPreferences(String key,int mode){
        return slots.computeIfAbsent(key,k->new SharedPreferences());
    }
}
public class Probe {''')
(d/'Probe.java').write_text(s+'\n    }\n'+(here/'SyncCases.java.inc').read_text())
PY
cargo build --manifest-path "$core/Cargo.toml" --release --frozen --target-dir "$d/target" --lib
c++ -std=c++17 -O2 -fPIC -shared -I"$JAVA_HOME/include" -I"$JAVA_HOME/include/linux" "$core/bridge.cpp" "$d/target/release/libtelegram_client_core.a" -ldl -lpthread -lm -o "$d/libbridge.so"
"$JAVA_HOME/bin/javac" -encoding UTF-8 -d "$d" "$d"/*.java "$here"/{TLRPC,Utilities,ConnectionsManager}.java "$m"/{RustCore,RustGramGrant,RustGramTags,RustGramSync}.java
"$JAVA_HOME/bin/java" -Xcheck:jni -ea -cp "$d" org.telegram.messenger.Probe "$d/libbridge.so"
