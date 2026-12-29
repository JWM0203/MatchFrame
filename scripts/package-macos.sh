#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
[[ $(uname -m) == arm64 ]] || { echo 'Apple Silicon required'; exit 1; }
for tool in cargo python3 pkg-config; do command -v "$tool" >/dev/null || { echo "Missing: $tool"; exit 1; }; done
media="$PWD/target/macos-media"
if [[ ! -x $media/bin/ffmpeg || ! -x $media/bin/ffprobe || ! -f $media/build.sha256 ]] ||
    [[ $(cat "$media/build.sha256") != $(shasum -a 256 scripts/build-macos-media.sh | cut -d ' ' -f1) ]]; then
    bash scripts/build-macos-media.sh
fi
export PATH="$media/bin:$PATH"
# Keep local checkout and registry paths out of the published executable.
export CARGO_ENCODED_RUSTFLAGS="${CARGO_ENCODED_RUSTFLAGS:+${CARGO_ENCODED_RUSTFLAGS}$'\x1f'}--remap-path-prefix=$HOME=home"$'\x1f'"--remap-path-prefix=$PWD=matchframe"
[[ -f models/libonnxruntime.dylib ]] || bash scripts/macos-models.sh
echo '530cdb5a0de774677d369a83ec8912b0242e9769acd12d34b61412ee6ae368ae  models/libonnxruntime.dylib' | shasum -a 256 -c -
bash scripts/test-macos.sh --models
cargo build --locked --release --bin MatchFrame
mkdir -p dist
stage=$(mktemp -d dist/build.XXXXXXXX)
trap 'rm -rf "$stage"' EXIT
app="$stage/MatchFrame.app/Contents"
resources="$app/Resources"
mkdir -p "$app/MacOS" "$resources/models" "$stage/MatchFrame.iconset"
cp target/release/MatchFrame "$media/bin/ffmpeg" "$media/bin/ffprobe" "$app/MacOS/"
cp -R "$media/source" "$resources/MediaSource"
python3 scripts/notices.py "$resources/THIRD-PARTY-NOTICES.txt" aarch64-apple-darwin
cp models/{rf-detr-nano.uint8.onnx,rf-detr-medium.uint8.onnx,spivak-resnet152.uint8.onnx,spivak-heads.onnx,libonnxruntime.dylib,*.txt} "$resources/models/"
cp LICENSE NOTICE THIRD-PARTY.md "$resources/"
for size in 16 32 128 256 512; do
    sips -z "$size" "$size" assets/icon.png --out "$stage/MatchFrame.iconset/icon_${size}x${size}.png" >/dev/null
    sips -z "$((size*2))" "$((size*2))" assets/icon.png --out "$stage/MatchFrame.iconset/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$stage/MatchFrame.iconset" -o "$resources/MatchFrame.icns"
version=$(awk -F '"' '/^version = / {print $2;exit}' Cargo.toml)
cat > "$app/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleName</key><string>MatchFrame</string>
<key>CFBundleIdentifier</key><string>local.matchframe.desktop</string>
<key>CFBundleExecutable</key><string>MatchFrame</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleVersion</key><string>${version%%-*}</string>
<key>CFBundleShortVersionString</key><string>$version</string>
<key>CFBundleIconFile</key><string>MatchFrame</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
plutil -lint "$app/Info.plist"
codesign --force --sign - "$resources/models/libonnxruntime.dylib"
for tool in ffmpeg ffprobe; do codesign --force --sign - "$app/MacOS/$tool"; done
codesign --force --sign - "$stage/MatchFrame.app"
codesign --verify --strict --deep "$stage/MatchFrame.app"
image="MatchFrame-$version-macos-arm64.dmg"
mkdir "$stage/install"
ln -s /Applications "$stage/install/Applications"
ditto "$stage/MatchFrame.app" "$stage/install/MatchFrame.app"
hdiutil create -quiet -volname "MatchFrame $version" -srcfolder "$stage/install" -fs HFS+ -format UDZO "$stage/$image"
hdiutil verify -quiet "$stage/$image"
mv "$stage/$image" dist/
(cd dist && shasum -a 256 "$image" > "$image.sha256")
if [[ -e dist/MatchFrame.app ]]; then mv dist/MatchFrame.app "$stage/previous.app"; fi
mv "$stage/MatchFrame.app" dist/
echo "$PWD/dist/$image"
