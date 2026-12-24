#!/usr/bin/env bash
# Cross-build the portable Windows packages on macOS or Linux.
#
# Usage: tools/build-windows.sh [x64|arm64]
#
# Zig is the C compiler and linker and brings the Windows headers and import
# libraries, so neither Visual Studio nor a Windows SDK is needed. LLVM and its
# libclang read the FFmpeg headers for Rust and write the resources.
#
# Output: target/packages/Dracanto-<version>-windows-<arch>.zip (+ .sha256)
# RSING_LLVM_BIN names the folder with llvm-nm, llvm-windres and llvm-dlltool.
set -euo pipefail
cd "$(dirname "$0")/.."
root="$PWD"
# shellcheck source=tools/packaging.sh
source tools/packaging.sh

arch="${1:-x64}"
case "$arch" in
    x64) cpu=x86_64; machine=i386:x86-64 ;;
    arm64) cpu=aarch64; machine=arm64 ;;
    *) sed -n '2,12p' tools/build-windows.sh >&2; exit 2 ;;
esac
target="$cpu-pc-windows-gnullvm"
build="$root/target/windows-build-$arch"
name="Dracanto-$version-windows-$arch"
# A build that stops must not leave the package of an earlier one.
rm -f "${packages:?}/$name.zip" "${packages:?}/$name.zip.sha256"
need cargo cargo-zigbuild zig curl tar make zip python3
rustc --print target-libdir --target "$target" | xargs test -d || {
    echo "Run: rustup target add $target" >&2
    exit 1
}

llvm="${RSING_LLVM_BIN:-}"
if [ -z "$llvm" ]; then
    if command -v brew >/dev/null; then llvm="$(brew --prefix llvm)/bin"; else llvm="$(llvm-config --bindir)"; fi
fi
for tool in llvm-nm llvm-strip llvm-windres llvm-dlltool; do
    test -x "$llvm/$tool" || { echo "Missing LLVM tool: $llvm/$tool" >&2; exit 1; }
done
zig_lib="$(zig env | sed -n 's/.*lib_dir"* *[=:] *"\([^"]*\)".*/\1/p')"
windows_headers="$zig_lib/libc/include/any-windows-any"
test -f "$windows_headers/windows.h" || { echo "No Windows headers in $zig_lib" >&2; exit 1; }

# Short names on PATH instead of full paths, because FFmpeg stores how it was
# configured. Zig does not know every option that FFmpeg gives to the linker.
tools="$build/tools"
mkdir -p "$tools"
cat > "$tools/win-cc" <<EOF
#!/usr/bin/env bash
arguments=()
for argument in "\$@"; do
    case "\$argument" in
        -Wl,--disable-auto-image-base | -Wl,--nxcompat | -Wl,--dynamicbase | -Wl,-Bsymbolic) ;;
        -Wl,--high-entropy-va | -Wl,--pic-executable* | -Wl,--image-base*) ;;
        *) arguments+=("\$argument") ;;
    esac
done
exec zig cc -target $cpu-windows-gnu "\${arguments[@]}"
EOF
printf '#!/usr/bin/env bash\nexec zig ar "$@"\n' > "$tools/win-ar"
printf '#!/usr/bin/env bash\nexec zig ranlib "$@"\n' > "$tools/win-ranlib"
printf '#!/usr/bin/env bash\nexec "%s/llvm-windres" --target=%s-w64-mingw32 -I"%s" "$@"\n' \
    "$llvm" "$cpu" "$windows_headers" > "$tools/win-windres"
for tool in nm strip dlltool; do
    printf '#!/usr/bin/env bash\nexec "%s/llvm-%s" "$@"\n' "$llvm" "$tool" > "$tools/win-$tool"
done
chmod +x "$tools"/win-*
export PATH="$tools:$tools/bin:$PATH"

if [ "$arch" = x64 ] && ! command -v nasm >/dev/null; then
    nasm_version=2.16.03
    download "https://www.nasm.us/pub/nasm/releasebuilds/$nasm_version/nasm-$nasm_version.tar.xz" \
        "$build/nasm-$nasm_version.tar.xz" \
        1412a1c760bbd05db026b6c0d1657affd6631cd0a63cddb6f73cc6d4aa616148
    tar -xf "$build/nasm-$nasm_version.tar.xz" -C "$build"
    (cd "$build/nasm-$nasm_version" && ./configure --prefix="$tools" && make -j"$jobs" && make install)
fi

ffmpeg="$build/ffmpeg"
source="$build/ffmpeg-$ffmpeg_version"
if [ ! -f "$ffmpeg/bin/avcodec-61.dll" ]; then
    unpack_ffmpeg "$build"
    (
        cd "$source"
        ./configure --prefix=/ffmpeg --target-os=mingw32 --arch="$cpu" --enable-cross-compile \
            --cc=win-cc --ar=win-ar --ranlib=win-ranlib --nm=win-nm --strip=win-strip \
            --windres=win-windres "${ffmpeg_options[@]}" --enable-d3d11va --enable-dxva2
        make -j"$jobs" DLLTOOL=win-dlltool LIBTARGET="$machine"
        rm -rf "${build:?}/install"
        make install DESTDIR="$build/install" DLLTOOL=win-dlltool LIBTARGET="$machine"
    )
    rm -rf "${build:?}/ffmpeg"
    mv "$build/install/ffmpeg" "$ffmpeg"
    # Zig looks for import libraries under these names.
    for library in avcodec avformat avutil swresample swscale; do
        cp "$ffmpeg/lib/lib$library.dll.a" "$ffmpeg/lib/$library.lib"
    done
fi

# The icon and the version, linked into the executable as a resource.
sed "s/@VERSION@/$version/g; s/@COMMAS@/${version//./,},0/g" packaging/windows/Dracanto.rc \
    > "$build/Dracanto.rc"
cp packaging/icons/Dracanto.ico "$build/"
(cd "$build" && win-windres Dracanto.rc Dracanto.res.o)

export FFMPEG_DIR="$ffmpeg"
export LIBCLANG_PATH="${LIBCLANG_PATH:-$llvm/../lib}"
export CARGO_TARGET_DIR="$build/cargo"
export CARGO_PROFILE_RELEASE_STRIP=symbols
CARGO_ENCODED_RUSTFLAGS="$(remap_flags)"$'\x1f'"-Clink-arg=$build/Dracanto.res.o"
export CARGO_ENCODED_RUSTFLAGS
# Clang knows this target under another name than Rust, and its own headers fit
# libclang better than those of Zig.
clang_headers="$("$llvm/clang" -print-resource-dir)/include"
env "BINDGEN_EXTRA_CLANG_ARGS_$target=--target=$cpu-w64-mingw32 -isystem $windows_headers -isystem $clang_headers" \
    cargo zigbuild --locked --release --target "$target" -p rsing-bin

stage="$build/stage/$name"
rm -rf "${build:?}/stage"
mkdir -p "$stage/Songs" "$packages"
cp "$CARGO_TARGET_DIR/$target/release/rsing.exe" "$stage/Dracanto.exe"
cp "$ffmpeg/bin/"*.dll "$stage/"
collect_licenses "$target" "$source" "$stage/licenses"
# Zig links small parts of its own runtime and of mingw-w64 into every binary.
cp packaging/licenses/windows/*.txt "$stage/licenses/"
collect_ffmpeg_source "$source" "$stage/source" tools/build-windows.sh
sed "s/@VERSION@/$version/g; s/@ARCH@/$arch/g" packaging/windows/README.txt > "$stage/README.txt"
reject_private_paths "$stage"

(cd "$build/stage" && zip -qr -9 "$packages/$name.zip" "$name")
(cd "$packages" && sha256 "$name.zip" > "$name.zip.sha256")
echo "Built $packages/$name.zip"
