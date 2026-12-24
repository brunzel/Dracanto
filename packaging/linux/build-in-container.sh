#!/usr/bin/env bash
# Runs inside the build image (started by tools/build-linux.sh).
# /src: repository (read-only), /work: build volume, /out: finished packages.
# Environment: VARIANT, RUN_TESTS (0|1), VERSION, HOST_UID, HOST_GID.
set -euo pipefail

export CARGO_HOME=/work/cargo
export CARGO_TARGET_DIR=/work/target
export CARGO_PROFILE_RELEASE_STRIP=symbols
# $ORIGIN stays literal: cargo hands the flag to the linker without a shell.
# The source and crate paths in panic messages must not show this container.
export RUSTFLAGS="-C link-arg=-Wl,-rpath,\$ORIGIN/lib --remap-path-prefix=/src=dracanto --remap-path-prefix=/work/cargo=cargo"
if [ -n "${RSING_TARGET_CPU}" ]; then
    RUSTFLAGS="$RUSTFLAGS -C target-cpu=${RSING_TARGET_CPU}"
fi
cd /src

echo "== Dracanto ${VERSION} for Linux ${VARIANT}"
rustc --version
cargo build --locked --release -p rsing-bin

if [ "${RUN_TESTS}" = 1 ]; then
    # Test binaries do not sit next to lib/, so point the loader at FFmpeg.
    LD_LIBRARY_PATH=/opt/ffmpeg/lib cargo test --locked --release --workspace
fi

name="Dracanto-${VERSION}-linux-${VARIANT}"
stage="/work/stage/$name"
rm -rf /work/stage
mkdir -p "$stage/lib" "$stage/licenses" "$stage/source" "$stage/Songs"
cp "$CARGO_TARGET_DIR/release/rsing" "$stage/dracanto"
cp packaging/icons/Dracanto.png "$stage/dracanto.png"
# Copy each FFmpeg library under the soname its dependents reference.
for lib in avcodec avformat avutil swresample swscale; do
    soname="$(objdump -p "/opt/ffmpeg/lib/lib$lib.so" | awk '/SONAME/ {print $2}')"
    cp -L "/opt/ffmpeg/lib/$soname" "$stage/lib/$soname"
done
# winit loads libxkbcommon-x11 with dlopen, so ldd cannot see it, and not
# every system has it. It shares private structures with libxkbcommon: with the
# one of a newer system it crashes, so both come from here. $ORIGIN lets it find
# its dependencies beside it: the run path of the executable does not apply to
# them.
system_libs="/usr/lib/$(uname -m)-linux-gnu"
for soname in libxkbcommon.so.0 libxkbcommon-x11.so.0 libxcb-xkb.so.1; do
    cp -L "$system_libs/$soname" "$stage/lib/$soname"
    patchelf --set-rpath '$ORIGIN' "$stage/lib/$soname"
done

cp LICENSE "$stage/licenses/Dracanto-MIT.txt"
cp THIRD-PARTY-NOTICES.md packaging/licenses/*.txt "$stage/licenses/"
python3 tools/third-party-licenses.py "$(uname -m)-unknown-linux-gnu" \
    "$stage/licenses/Rust-crates.txt"
cp "$(rustc --print sysroot)/share/doc/rust/COPYRIGHT-library.html" \
    "$stage/licenses/Rust-standard-library.html"
cp /usr/share/doc/libxkbcommon-x11-0/copyright "$stage/licenses/libxkbcommon-copyright.txt"
cp /usr/share/doc/libxcb-xkb1/copyright "$stage/licenses/libxcb-copyright.txt"
cp crates/rsing-render/assets/fonts/OFL-*.txt "$stage/licenses/"
cp crates/rsing-render/assets/fonts/noto/*OFL.txt crates/rsing-render/assets/fonts/noto/CJK-LICENSE.txt \
    "$stage/licenses/"
cp /opt/ffmpeg/share/dracanto/FFmpeg-*.txt /opt/ffmpeg/share/dracanto/FFmpeg-*.md "$stage/licenses/"
cp /opt/ffmpeg/share/dracanto/ffmpeg-*.tar.xz /opt/ffmpeg/share/dracanto/ffmpeg-configure.txt \
    "$stage/source/"
cp packaging/linux/Dockerfile "$stage/source/"
readme=README.txt
case "$VARIANT" in jetson-*) readme=README-jetson.txt ;; esac
sed -e "s/@VERSION@/${VERSION}/g" -e "s/@VARIANT@/${VARIANT}/g" \
    "packaging/linux/$readme" > "$stage/README.txt"

# Checks: architecture, glibc requirement, and that every dependency resolves
# either to the bundled lib/ or to a system library of this userland.
echo "== checks"
file "$stage/dracanto"
readelf -d "$stage/dracanto" | grep -E 'RUNPATH|RPATH'
glibc="$(objdump -T "$stage/dracanto" "$stage"/lib/*.so.* | grep -o 'GLIBC_[0-9.]*' | sort -uV | tail -1)"
echo "highest glibc symbol version: $glibc (userland: $(ldd --version | head -1))"
deps="$(ldd "$stage/dracanto")"
echo "$deps"
if echo "$deps" | grep -q 'not found'; then
    echo "unresolved dependency" >&2
    exit 1
fi
if echo "$deps" | grep -E 'lib(av|sw)' | grep -vq "$stage/lib/"; then
    echo "FFmpeg resolved outside the bundle" >&2
    exit 1
fi
keyboard="$(ldd "$stage/lib/libxkbcommon-x11.so.0")"
if echo "$keyboard" | grep -q 'not found'; then
    echo "bundled libxkbcommon-x11 has unresolved dependencies" >&2
    exit 1
fi
if ! echo "$keyboard" | grep -q "$stage/lib/libxkbcommon.so.0"; then
    echo "libxkbcommon-x11 does not use the libxkbcommon beside it" >&2
    exit 1
fi

tar -C /work/stage --owner=0 --group=0 -czf "/out/$name.tar.gz" "$name"
(cd /out && sha256sum "$name.tar.gz" > "$name.tar.gz.sha256")
chown "${HOST_UID}:${HOST_GID}" "/out/$name.tar.gz" "/out/$name.tar.gz.sha256"
echo "== wrote $name.tar.gz"
