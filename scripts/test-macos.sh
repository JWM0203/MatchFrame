#!/bin/bash
set -euo pipefail
if [[ ${1:-} == --fixture-runner ]]; then
    shift
    cd "$MATCHFRAME_TEST_ROOT"
    exec "$@"
fi
cd "$(dirname "$0")/.."
[[ $(uname -m) == arm64 && $(uname -s) == Darwin ]]
for tool in cargo ffmpeg ffprobe; do command -v "$tool" >/dev/null; done
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
export MATCHFRAME_TEST_ROOT="$stage" MATCHFRAME_HOME="$stage/home"
export MATCHFRAME_SYNC_FIXTURE="$stage/sync.mp4" MATCHFRAME_VFR_FIXTURE="$stage/vfr.mp4"
export MATCHFRAME_TEST_FFMPEG="$(command -v ffmpeg)"
mkdir -p "$stage/fixtures" "$stage/home"
ln -s "$PWD/models" "$stage/models"
cargo test --release --locked --lib --tests
cargo test --release --locked --offline --lib media::mac::tests:: -- --ignored
video="$stage/fixtures/match1.mp4"
ffmpeg -nostdin -v error -f lavfi -i 'testsrc2=size=640x360:rate=25:duration=16' -c:v libx264 -preset ultrafast -g 25 "$video"
ffmpeg -nostdin -v error -i "$video" -f lavfi -i 'aevalsrc=if(lt(mod(t\,1)\,0.04)\,0.2*sin(440*2*PI*t)\,0):s=48000:d=4' -t 4 -c:v copy -c:a aac "$MATCHFRAME_SYNC_FIXTURE"
ffmpeg -nostdin -v error -i "$video" -t 4 -vf "select='if(lt(mod(t,1),0.5),1,not(mod(n,3)))'" -fps_mode vfr -c:v libx264 "$MATCHFRAME_VFR_FIXTURE"
tests=(--test media_overlay --test coach --test spotting)
if [[ ${1:-} == --models ]]; then tests+=(--test macos); fi
CARGO_TARGET_AARCH64_APPLE_DARWIN_RUNNER='bash scripts/test-macos.sh --fixture-runner' \
    cargo test --locked --release "${tests[@]}" -- --ignored
if [[ ${1:-} == --ui ]]; then
    cargo build --locked --release --bin MatchFrame
    MATCHFRAME_VERIFY_SHIFT_LEFT=1 target/release/MatchFrame --verify-ui "$stage" "$video"
    cat "$stage/checks.txt"
    echo
    [[ $(grep -c '^PASS ' "$stage/checks.txt") == 6 ]] && ! grep -q '^FAIL ' "$stage/checks.txt" || exit 1
    mkdir "$stage/coaching"
    MATCHFRAME_HOME="$stage/coach-home" MATCHFRAME_VERIFY_COACHING=1 target/release/MatchFrame --verify-ui "$stage/coaching" "$video"
    cat "$stage/coaching/checks.txt"
    echo
    [[ $(grep -c '^PASS ' "$stage/coaching/checks.txt") == 12 ]] && ! grep -q '^FAIL ' "$stage/coaching/checks.txt" || exit 1
fi
