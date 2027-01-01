#!/usr/bin/env bash
# Local ad-hoc builds. Use tools/release-macos.sh for GitHub releases.
#
# Usage: tools/build-macos.sh [arm64|x64]        (on a Mac with Apple Silicon)
#   arm64  Apple Silicon (default)
#   x64    Intel
#
# Needs Rust with the target <cpu>-apple-darwin and the Xcode command line
# tools. An FFmpeg that is installed on the computer is not used.
#
# Output: target/packages/Dracanto-<version>-macos-<arch>.zip (+ .sha256)
# The app itself stays in target/macos-build-<arch>/stage for a quick try.
set -euo pipefail
cd "$(dirname "$0")/.."
root="$PWD"
# shellcheck source=tools/packaging.sh
source tools/packaging.sh

if (( $# > 2 )) || [[ -n ${2:-} && $2 != --stage-only ]]; then
    echo "Usage: tools/build-macos.sh [arm64|x64] [--stage-only]" >&2
    exit 2
fi
arch="${1:-arm64}"
case "$arch" in
    arm64) cpu=aarch64; processor="Apple Silicon" ;;
    x64) cpu=x86_64; processor="Intel processor" ;;
    *) sed -n '2,12p' tools/build-macos.sh >&2; exit 2 ;;
esac
target="$cpu-apple-darwin"
[ "$(uname -sm)" = "Darwin arm64" ] || { echo "Needs a Mac with Apple Silicon" >&2; exit 1; }
need cargo curl tar make clang codesign otool ditto python3
rustc --print target-libdir --target "$target" | xargs test -d || {
    echo "Run: rustup target add $target" >&2
    exit 1
}
build="$root/target/macos-build-$arch"
name="Dracanto-$version-macos-$arch"
# A build that stops must not leave the package of an earlier one.
if [[ ${2:-} != --stage-only ]]; then
    rm -f "${packages:?}/$name.zip" "${packages:?}/$name.zip.sha256"
fi
export MACOSX_DEPLOYMENT_TARGET=11.0
mkdir -p "$build"

compiler=(--arch=arm64 --cc=clang)
if [ "$arch" = x64 ]; then
    compiler=(--arch=x86_64 --cc="clang -arch x86_64" --target-os=darwin --enable-cross-compile)
    export PATH="$build/tools/bin:$PATH"
    need_nasm "$build" "$build/tools"
fi

ffmpeg="$build/ffmpeg"
source="$build/ffmpeg-$ffmpeg_version"
if ! built_ffmpeg "$ffmpeg"; then
    unpack_ffmpeg "$build"
    (
        cd "$source"
        # VideoToolbox decodes on the GPU. The libraries are found through
        # @rpath, so they load from the app.
        ./configure --prefix=/ffmpeg "${compiler[@]}" --install-name-dir='@rpath' \
            "${ffmpeg_options[@]}" --enable-pthreads --enable-zlib --enable-videotoolbox \
            --extra-cflags="-mmacosx-version-min=$MACOSX_DEPLOYMENT_TARGET" \
            --extra-ldflags="-mmacosx-version-min=$MACOSX_DEPLOYMENT_TARGET"
        make -j"$jobs"
        rm -rf "${build:?}/install"
        make install DESTDIR="$build/install"
    )
    rm -rf "${build:?}/ffmpeg"
    mv "$build/install/ffmpeg" "$ffmpeg"
    remember_ffmpeg "$ffmpeg"
fi

# A target folder of its own: the everyday build links another FFmpeg.
export FFMPEG_DIR="$ffmpeg"
export CARGO_TARGET_DIR="$build/cargo"
export CARGO_PROFILE_RELEASE_STRIP=symbols
CARGO_ENCODED_RUSTFLAGS="$(remap_flags)"$'\x1f'"-Clink-arg=-Wl,-rpath,@executable_path/../Frameworks"
export CARGO_ENCODED_RUSTFLAGS
cargo build --locked --release -p rsing-bin --target "$target"

stage="$build/stage/$name"
app="$stage/Dracanto.app"
rm -rf "${build:?}/stage"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Frameworks" "$app/Contents/Resources" "$packages"
cp "$CARGO_TARGET_DIR/$target/release/rsing" "$app/Contents/MacOS/Dracanto"
sed "s/@VERSION@/$version/g" packaging/macos/Info.plist > "$app/Contents/Info.plist"
cp packaging/icons/Dracanto.icns "$app/Contents/Resources/"
# Copy each library under the name that its users ask for.
for library in avcodec avformat avutil swresample swscale; do
    file="$(basename "$(otool -D "$ffmpeg/lib/lib$library.dylib" | tail -1)")"
    cp -L "$ffmpeg/lib/$file" "$app/Contents/Frameworks/$file"
done
collect_licenses "$target" "$source" "$app/Contents/Resources/licenses"
collect_ffmpeg_source "$source" "$app/Contents/Resources/source" tools/build-macos.sh
warning=""
if [[ ${2:-} != --stage-only ]]; then
    warning="  This local build is ad-hoc signed and has not been notarized."
fi
sed -e "s/@LOCAL_WARNING@/$warning/g" -e "s/@VERSION@/$version/g" -e "s/@PROCESSOR@/$processor/g" packaging/macos/README.txt \
    > "$stage/README.txt"
reject_private_paths "$stage"

# Every library must belong to the system or to the app.
for binary in "$app/Contents/MacOS/Dracanto" "$app/Contents/Frameworks/"*.dylib; do
    if otool -L "$binary" | tail -n +2 | awk '{print $1}' \
        | grep -v -E '^(/System/Library/|/usr/lib/|@rpath/)'; then
        echo "Library outside the app in $binary" >&2
        exit 1
    fi
done
# The release driver signs this exact bundle before creating any archives.
if [[ ${2:-} == --stage-only ]]; then exit 0; fi

# Apple Silicon only runs signed programs. This signature names no developer,
# so macOS asks the player before the first start.
codesign --force --sign - "$app/Contents/Frameworks/"*.dylib
codesign --force --sign - "$app"
codesign --verify --strict "$app"

# Without the extended attributes of this computer: they would become files named ._*.
ditto -c -k --norsrc --noextattr --noacl --keepParent "$stage" "$packages/$name.zip"
(cd "$packages" && sha256 "$name.zip" > "$name.zip.sha256")
echo "Built $packages/$name.zip"
