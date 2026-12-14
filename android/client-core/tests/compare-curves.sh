#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-2.0-or-later
set -euo pipefail
cd "$(dirname "$0")/.."
: "${JAVA_HOME:=$(dirname "$(dirname "$(readlink -f "$(command -v javac)")")")}"
d=$(mktemp -d)
trap 'rm -rf "$d"' EXIT
src=../../src/main/java/org/telegram
base=4a0740dc2a41e53bbb563eee9dafdcf3999bb8d7
git show "$base:TMessagesProj/src/main/java/org/telegram/ui/Components/CubicBezierInterpolator.java"|sed 's/CubicBezierInterpolator/Original/g' > "$d/Original.java"
# JVM stand-ins only for the unused Android views, never the measured paths.
echo 'package android.graphics; public final class PointF{public float x,y;public PointF(){}public PointF(float a,float b){x=a;y=b;}}' > "$d/PointF.java"
echo 'package android.view.animation; public interface Interpolator {float getInterpolation(float t);}' > "$d/Interpolator.java"
echo 'package android.view.animation; public final class PathInterpolator implements Interpolator {public PathInterpolator(Object... v){}public float getInterpolation(float t){throw new AssertionError();}}' > "$d/PathInterpolator.java"
echo 'package androidx.core.graphics;public final class PathParser {public static Object createPathFromPathData(String s){return s;}}' >"$d/PathParser.java"
echo 'package org.telegram.messenger;public final class NativeLoader { public static boolean loaded(){return true;} }' > "$d/NativeLoader.java"
cargo build --release --frozen --lib --target-dir "$d/target"
"${CXX:-c++}" -O3 -std=c++17 -fPIC -shared -I"$JAVA_HOME/include" -I"$JAVA_HOME/include/linux" bridge.cpp "$d/target/release/libtelegram_client_core.a" -lpthread -ldl -lm -o "$d/libbridge.so"
"$JAVA_HOME/bin/javac" -encoding UTF-8 -d "$d" "$src/messenger/RustCore.java" "$src/ui/Components/CubicBezierInterpolator.java" "$d"/*.java tests/CurveTest.java
"$JAVA_HOME/bin/java" -Xms96m -Xmx192m -ea -cp "$d" org.telegram.ui.Components.CurveTest "$d/libbridge.so"
