#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-2.0-or-later
# Verify the actual packaged manifest. Build settings alone are not sufficient.
set -euo pipefail
apk=${1:?Usage: check-apk.sh path/to/file.apk}
test -s "$apk" || { echo "Missing APK: $apk" >&2; exit 1; }
d=$(mktemp -d)
trap 'rm -rf "$d"' EXIT
aapt2 dump xmltree "$apk" --file AndroidManifest.xml > "$d/manifest"
grep -q -E '^ *E: application([ (]|$)' "$d/manifest" || { echo 'Cannot read application manifest' >&2; exit 1; }
for flag in testOnly debuggable; do
    if grep -F ":$flag(" "$d/manifest" > "$d/value"; then
        if grep -Evq '=false[[:space:]]*$' "$d/value"; then
            echo "Unsafe build for distribution: android:$flag must be false or absent." >&2
            exit 1
        fi
    fi
done
aapt2 dump badging "$apk" > "$d/badging"
grep -q "^package: name='org.telegram.messenger.beta'" "$d/badging" || { echo 'Unexpected app ID' >&2; exit 1; }
grep -q "^native-code: 'arm64-v8a'[[:space:]]*$" "$d/badging" || { echo 'Unexpected ABI' >&2; exit 1; }
apksigner verify --verbose "$apk"
apksigner verify --min-sdk-version 37 --max-sdk-version 37 "$apk"
zipalign -c -P 16 4 "$apk"
echo "Verified signed ARM64 package, Android 17 signature and 16 KiB ZIP alignment."
sha256sum "$apk"
