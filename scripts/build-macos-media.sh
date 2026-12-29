#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
src="$PWD/target/media-src"
out="$PWD/target/macos-media"
mkdir -p "$src" "$out/bin" "$out/source"
fetch() {
    if [[ ! -f $src/$1 ]]; then
        curl -fLsS --retry 3 "$2" -o "$src/$1.part"
        mv "$src/$1.part" "$src/$1"
    fi
    echo "$3  $src/$1" | shasum -a 256 -c -
}
fetch ffmpeg.tar.xz https://ffmpeg.org/releases/ffmpeg-8.1.2.tar.xz 464beb5e7bf0c311e68b45ae2f04e9cc2af88851abb4082231742a74d97b524c
fetch x264.tar.gz https://codeload.github.com/mirror/x264/tar.gz/b35605ace3ddf7c1a5d67a2eb553f034aef41d55 cd71a7515b0e9a012e1ac9b1f8415bebcaf6fc97d4db32286642ac4c0fbe24f9
build=$(mktemp -d /tmp/matchframe-media.XXXXXXXX)
trap 'rm -rf "$build"' EXIT
mkdir "$build/x264" "$build/ffmpeg"
tar -xf "$src/x264.tar.gz" --strip-components 1 -C "$build/x264"
tar -xf "$src/ffmpeg.tar.xz" --strip-components 1 -C "$build/ffmpeg"
cp "$src/ffmpeg.tar.xz" "$src/x264.tar.gz" scripts/build-macos-media.sh "$out/source/"
cp "$build/x264/COPYING" "$out/source/x264-COPYING"
cp "$build/ffmpeg/"COPYING* "$build/ffmpeg/LICENSE.md" "$out/source/"
cd "$build/x264"
./configure --prefix="$build/prefix" --enable-static --disable-cli --disable-opencl
make -j8 install
cd "$build/ffmpeg"
export PKG_CONFIG_LIBDIR="$build/prefix/lib/pkgconfig"
unset PKG_CONFIG_PATH
./configure --disable-autodetect --disable-shared --enable-static --disable-network \
    --disable-debug --disable-doc --disable-ffplay --enable-gpl --enable-libx264 \
    --enable-audiotoolbox --enable-videotoolbox --enable-zlib --pkg-config-flags=--static
make -j8 ffmpeg ffprobe
for tool in ffmpeg ffprobe; do
    otool -L "$tool" | awk 'NR > 1 && $1 !~ /^\/(usr\/lib|System\/Library)\// {print; exit 1}'
    cp "$tool" "$out/bin/"
done
shasum -a 256 "$out/source/build-macos-media.sh" | cut -d ' ' -f1 > "$out/build.sha256"
