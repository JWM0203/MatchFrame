#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
[[ $(uname -m) == arm64 ]] || { echo 'Apple Silicon required'; exit 1; }
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
fetch() {
    curl -fsSL --retry 3 --connect-timeout 30 -H 'Accept: application/octet-stream' "https://api.github.com/repos/$1/releases/assets/$2" -o "$3"
}
verify() {
    echo "$1  $2" | shasum -a 256 -c -
}
archive=${1:-$stage/models.zip}
runtime=${2:-$stage/runtime.tgz}
[[ -f $archive ]] || fetch JWM0203/MatchFrame 960514942 "$archive"
[[ -f $runtime ]] || fetch microsoft/onnxruntime 208183216 "$runtime"
verify 4b9faa0641a12c12700f958ebe88a8e698dadd1ea9ef43bf9bfb07f94f8a9478 "$archive"
verify b678fc3c2354c771fea4fba420edeccfba205140088334df801e7fc40e83a57a "$runtime"
for model in rf-detr-{nano,medium}.uint8.onnx spivak-resnet152.uint8.onnx spivak-heads.onnx; do
    unzip -p "$archive" "MatchFrame/models/$model" > "$stage/$model"
    digest=$(awk -F "'" -v name="$model" '$2 == name { print tolower($4) }' scripts/model-checksums.psd1)
    verify "$digest" "$stage/$model"
done
tar -xOzf "$runtime" onnxruntime-osx-arm64-1.20.1/lib/libonnxruntime.1.20.1.dylib > "$stage/libonnxruntime.dylib"
for file in "$stage"/*.onnx "$stage"/*.dylib; do
    dest="models/$(basename "$file")"
    if [[ -f $dest ]]; then cmp "$file" "$dest"; else cp "$file" "$dest"; fi
done
