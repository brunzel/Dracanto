# Build environment for the Linux packages (tools/build-linux.sh).
#
# The userland decides which systems can run the result: a binary needs at
# least the glibc of its build image. Ubuntu 20.04 (glibc 2.31) covers all
# current desktop distributions. The Jetson lines use the userland of their
# L4T release. The container has no GPU, so the game itself and the tests for
# GPU and audio devices cannot run here.
ARG UBUNTU_VERSION=20.04
FROM ubuntu:${UBUNTU_VERSION}

ARG DEBIAN_FRONTEND=noninteractive
# Name for -mcpu, for example carmel or cortex-a78ae; empty for any CPU.
ARG CPU=
ARG RUST_TOOLCHAIN=1.91.1
ARG FFMPEG_VERSION=7.1.3
ARG FFMPEG_SHA256=f0bf043299db9e3caacb435a712fc541fbb07df613c4b893e8b77e67baf3adbe

# libclang: bindgen for ffmpeg-sys-next. libasound2: cpal (ALSA). libudev:
# finds game controllers; the game uses the one of the system. nasm: the x64
# decoders. python3: the list of licenses. binutils/patchelf/file: checks.
# libxkbcommon-x11-0: winit loads it at run time and some images lack it, so
# the package bundles it with libxkbcommon0 and libxcb-xkb1 of this userland.
RUN apt-get update && apt-get install -y --no-install-recommends \
        ca-certificates curl xz-utils build-essential pkg-config nasm python3 \
        clang libclang-dev libasound2-dev libudev-dev zlib1g-dev \
        patchelf file binutils libxkbcommon-x11-0 \
    && rm -rf /var/lib/apt/lists/*

# The same checksum-pinned FFmpeg as in the macOS and Windows packages, LGPL,
# with AAC and MP4 as the only encoder and muxer. Every library gets the run path $ORIGIN, so the copies in
# the package's lib/ find each other. VAAPI is left out: it would make libva a
# hard requirement of every system.
RUN set -eux; \
    cd /tmp; \
    curl --fail --location --retry 2 -o ffmpeg.tar.xz \
        "https://ffmpeg.org/releases/ffmpeg-${FFMPEG_VERSION}.tar.xz"; \
    echo "${FFMPEG_SHA256}  ffmpeg.tar.xz" | sha256sum --check; \
    tar -xf ffmpeg.tar.xz; \
    cd "ffmpeg-${FFMPEG_VERSION}"; \
    extra=""; \
    if [ "$(uname -m)" = aarch64 ]; then extra="--enable-v4l2-m2m"; fi; \
    if [ -n "${CPU}" ]; then \
        if echo 'int main(void){return 0;}' | gcc -mcpu="${CPU}" -x c -o /dev/null - 2>/dev/null; then \
            extra="$extra --cpu=${CPU}"; \
        else \
            echo "gcc does not know -mcpu=${CPU}; building FFmpeg for any CPU"; \
        fi; \
    fi; \
    ./configure --prefix=/opt/ffmpeg ${extra} \
        --enable-shared --disable-static \
        --disable-gpl --disable-nonfree --disable-doc --disable-programs \
        --disable-avdevice --disable-avfilter --disable-postproc \
        --disable-network --disable-encoders --disable-muxers \
        --enable-encoder=aac --enable-muxer=mp4 \
        --disable-autodetect --enable-pthreads --enable-zlib; \
    make -j"$(nproc)"; \
    make install; \
    for so in /opt/ffmpeg/lib/lib*.so.*.*.*; do patchelf --set-rpath '$ORIGIN' "$so"; done; \
    mkdir -p /opt/ffmpeg/share/dracanto; \
    cp COPYING.LGPLv2.1 /opt/ffmpeg/share/dracanto/FFmpeg-LGPL-2.1.txt; \
    cp LICENSE.md /opt/ffmpeg/share/dracanto/FFmpeg-LICENSE.md; \
    grep -m 1 '^# .*configure ' ffbuild/config.log | sed 's/^# //' \
        > /opt/ffmpeg/share/dracanto/ffmpeg-configure.txt; \
    mv /tmp/ffmpeg.tar.xz "/opt/ffmpeg/share/dracanto/ffmpeg-${FFMPEG_VERSION}.tar.xz"; \
    cd /; rm -rf "/tmp/ffmpeg-${FFMPEG_VERSION}"

ENV RUSTUP_HOME=/usr/local/rustup \
    PATH=/usr/local/cargo/bin:${PATH} \
    FFMPEG_DIR=/opt/ffmpeg \
    PKG_CONFIG_PATH=/opt/ffmpeg/lib/pkgconfig \
    RSING_TARGET_CPU=${CPU}
RUN curl --fail --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \
        | CARGO_HOME=/usr/local/cargo sh -s -- -y --no-modify-path \
            --profile minimal --default-toolchain "${RUST_TOOLCHAIN}" \
    && rustc --version

WORKDIR /src
