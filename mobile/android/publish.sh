#!/usr/bin/env bash
# Builds the Android app with a new version number and publishes it as the latest GitHub release.
# Installed apps read version.json from that release at launch and offer to install the update.
#
#   mobile/android/publish.sh "What changed, in one line"
set -euo pipefail
cd "$(dirname "$0")"
root=../..
notes=${1:-}

# Minutes since 1970: always higher than the last build, and fits Android's versionCode.
code=$(( $(date +%s) / 60 ))
name="$(date -u +%Y-%m-%d) $(git -C "$root" rev-parse --short HEAD)"

export ANDROID_HOME=${ANDROID_HOME:-$HOME/android-sdk}
export ANDROID_NDK_HOME=${ANDROID_NDK_HOME:-$ANDROID_HOME/ndk/27.2.12479018}
(cd "$root" && cargo ndk -t arm64-v8a -P 31 -o mobile/android/app/src/main/jniLibs build --release)
./gradlew assembleDebug --no-daemon -q -PversionCode="$code" -PversionName="$name"

tmp=$(mktemp -d)
cp app/build/outputs/apk/debug/app-debug.apk "$tmp/zoggers.apk"
python3 -c 'import json,sys; print(json.dumps({"versionCode": int(sys.argv[1]), "versionName": sys.argv[2], "notes": sys.argv[3]}))' \
  "$code" "$name" "$notes" > "$tmp/version.json"
gh release create "build-$code" "$tmp/zoggers.apk" "$tmp/version.json" \
  --target "$(git -C "$root" rev-parse HEAD)" --title "Zoggers $name" --notes "${notes:-New build}" --latest
rm -rf "$tmp"
echo "Published $name (versionCode $code)"
