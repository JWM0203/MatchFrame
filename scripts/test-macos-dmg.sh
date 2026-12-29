#!/bin/bash
set -euo pipefail
image=${1:?Pass the DMG file to test}
stage=$(mktemp -d)
mount="$stage/volume"
trap 'if [[ -d "$mount/MatchFrame.app" ]]; then hdiutil detach "$mount" || exit 1; fi; rm -rf "$stage"' EXIT
hdiutil verify -quiet "$image"
hdiutil attach -readonly -nobrowse -mountpoint "$mount" "$image"
[[ $(readlink "$mount/Applications") == /Applications ]]
app="$stage/Installed App/MatchFrame.app"
ditto "$mount/MatchFrame.app" "$app"
hdiutil detach "$mount"
cd "$stage"
export PATH=/usr/bin:/bin:/usr/sbin:/sbin
codesign --verify --deep --strict "$app"
bin="$app/Contents/MacOS"
for binary in "$bin"/* "$app/Contents/Resources/models/libonnxruntime.dylib"; do
    lipo "$binary" -verify_arch arm64
    otool -L "$binary" | awk 'NR>1 && $1 !~ /^\/(usr\/lib|System\/Library)\// && $1 !~ /^@rpath\/libonnxruntime\./ {print; exit 1}'
done
video="$stage/测试 录像.mp4"
"$bin/ffmpeg" -nostdin -v error -f lavfi -i 'testsrc2=size=640x360:rate=25:duration=9' -f lavfi -i 'anullsrc=r=48000:cl=stereo' -t 9 -c:v libx264 -preset ultrafast -c:a aac "$video"
"$bin/ffprobe" -v error -show_entries stream=codec_name "$video"
mkdir checks screens coaching
MATCHFRAME_HOME="$stage/profile1" MATCHFRAME_VERIFY_SHIFT_LEFT=1 "$bin/MatchFrame" --verify-ui "$stage/checks" "$video"
cat checks/checks.txt
echo
[[ $(grep -c '^PASS ' checks/checks.txt) == 6 ]] && ! grep -q '^FAIL ' checks/checks.txt || exit 1
MATCHFRAME_HOME="$stage/profile-coaching" MATCHFRAME_VERIFY_COACHING=1 "$bin/MatchFrame" --verify-ui "$stage/coaching" "$video"
cat coaching/checks.txt
echo
[[ $(grep -c '^PASS ' coaching/checks.txt) == 12 ]] && ! grep -q '^FAIL ' coaching/checks.txt || exit 1
test -s coaching/coaching.png
MATCHFRAME_HOME="$stage/profile2" MATCHFRAME_SCREENSHOTS_ONLY=1 "$bin/MatchFrame" --verify-ui "$stage/screens" "$video"
for screen in review detection board playlist settings; do test -s "screens/$screen.png"; done
echo 'Installed app checks passed.'
