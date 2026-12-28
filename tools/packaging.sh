# Shared by the package scripts; source it from the repository root.
# shellcheck shell=bash

ffmpeg_version=7.1.3
ffmpeg_sha256=f0bf043299db9e3caacb435a712fc541fbb07df613c4b893e8b77e67baf3adbe
version="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
jobs="${RSING_BUILD_JOBS:-$(getconf _NPROCESSORS_ONLN)}"
packages="$PWD/target/packages"

# LGPL. It only decodes, apart from the small copies of songs for phones (AAC in MP4).
# Nothing is picked up from the build computer.
ffmpeg_options=(
    --enable-shared --disable-static --disable-gpl --disable-nonfree
    --disable-doc --disable-programs --disable-avdevice --disable-avfilter
    --disable-postproc --disable-network --disable-encoders --disable-muxers
    --enable-encoder=aac --enable-muxer=mp4 --disable-autodetect
)

# built_ffmpeg FOLDER: whether an earlier build with the same version and options is there.
# remember_ffmpeg FOLDER: note what it was built with.
ffmpeg_stamp="$ffmpeg_version ${ffmpeg_options[*]}"
built_ffmpeg() {
    [ "$(cat "$1/built-with.txt" 2>/dev/null)" = "$ffmpeg_stamp" ]
}
remember_ffmpeg() {
    echo "$ffmpeg_stamp" > "$1/built-with.txt"
}

need() {
    local tool
    for tool in "$@"; do
        command -v "$tool" >/dev/null || { echo "Missing build tool: $tool" >&2; exit 1; }
    done
}

# GNU, BSD and Perl versions of this tool have only the short flags in common.
sha256() {
    if command -v sha256sum >/dev/null; then sha256sum "$@"; else shasum -a 256 "$@"; fi
}

# download URL FILE SHA256
download() {
    if [ ! -f "$2" ]; then
        curl --fail --location --retry 2 "$1" -o "$2.part"
        mv "$2.part" "$2"
    fi
    echo "$3  $2" | sha256 -c -
}

# unpack_ffmpeg FOLDER: the pinned sources in FOLDER/ffmpeg-<version>
unpack_ffmpeg() {
    mkdir -p "$1"
    download "https://ffmpeg.org/releases/ffmpeg-$ffmpeg_version.tar.xz" \
        "$1/ffmpeg-$ffmpeg_version.tar.xz" "$ffmpeg_sha256"
    rm -rf "${1:?}/ffmpeg-${ffmpeg_version:?}"
    tar -xf "$1/ffmpeg-$ffmpeg_version.tar.xz" -C "$1"
}

# need_nasm FOLDER PREFIX: the assembler for the x64 code of FFmpeg. Without one
# on the computer, build it in FOLDER and install it into PREFIX/bin.
need_nasm() {
    local nasm=nasm-2.16.03
    command -v nasm >/dev/null && return
    download "https://www.nasm.us/pub/nasm/releasebuilds/${nasm#nasm-}/$nasm.tar.xz" \
        "$1/$nasm.tar.xz" \
        1412a1c760bbd05db026b6c0d1657affd6631cd0a63cddb6f73cc6d4aa616148
    tar -xf "$1/$nasm.tar.xz" -C "$1"
    (cd "$1/$nasm" && ./configure --prefix="$2" && make -j"$jobs" && make install)
}

# Panic messages name source files. Keep the folders of the build computer out.
remap_flags() {
    printf '%s\x1f%s' "--remap-path-prefix=$PWD=dracanto" \
        "--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=cargo"
}

# collect_licenses RUST_TARGET FFMPEG_SOURCE LICENSES_FOLDER
collect_licenses() {
    local fonts=crates/rsing-render/assets/fonts
    mkdir -p "$3"
    cp LICENSE "$3/Dracanto-MIT.txt"
    cp THIRD-PARTY-NOTICES.md packaging/licenses/*.txt "$3/"
    cp "$fonts"/OFL-*.txt "$fonts"/noto/*OFL.txt "$fonts/noto/CJK-LICENSE.txt" "$3/"
    cp "$2/COPYING.LGPLv2.1" "$3/FFmpeg-LGPL-2.1.txt"
    cp "$2/LICENSE.md" "$3/FFmpeg-LICENSE.md"
    python3 tools/third-party-licenses.py "$1" "$3/Rust-crates.txt"
    cp "$(rustc --print sysroot)/share/doc/rust/COPYRIGHT-library.html" \
        "$3/Rust-standard-library.html"
}

# collect_ffmpeg_source FFMPEG_SOURCE FOLDER SCRIPT: what the LGPL asks for.
# Only the command from the log of configure: the rest of the log holds every
# environment variable of the person who builds.
collect_ffmpeg_source() {
    mkdir -p "$2"
    cp "$1.tar.xz" "$2/"
    grep -m 1 '^# .*configure ' "$1/ffbuild/config.log" \
        | sed -e 's/^# //' -e "s|$PWD|.|g" -e "s|$HOME|~|g" > "$2/ffmpeg-configure.txt"
    cp "$3" tools/packaging.sh "$2/"
}

# No file of a package may name a folder of the build computer, or hold the
# environment of the person who builds. The names of the variables are in two
# pieces, because this script is a part of the packages too.
reject_private_paths() {
    local file found=0
    while IFS= read -r -d '' file; do
        if LC_ALL=C grep -qaF -e "$HOME/" -e "$PWD/" -e "SSH_AUTH_SOCK""=" -e "LOGNAME""=" "$file"; then
            echo "Names a folder of this computer or its environment: $file" >&2
            found=1
        fi
    done < <(find "$1" -type f ! -name '*.tar.xz' -print0)
    return "$found"
}
