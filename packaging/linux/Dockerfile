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
ARG NV_HEADERS_VERSION=12.1.14.0
ARG NV_HEADERS_SHA256=62b30ab37e4e9be0d0c5b37b8fee4b094e38e570984d56e1135a6b6c2c164c9f
ARG VULKAN_HEADERS_VERSION=1.3.283
ARG VULKAN_HEADERS_SHA256=a76ff77815012c76abc9811215c2167128a73a697bcc23948e858d1f7dd54a85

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

# Headers for hardware decoding. FFmpeg opens the drivers of NVIDIA and Vulkan
# at run time, so the package also starts without them. Jetson (CPU is set) has
# neither, the game reaches its video chip through GStreamer.
RUN set -eux; \
    mkdir -p /opt/ffmpeg/share/dracanto; \
    if [ -n "${CPU}" ]; then exit 0; fi; \
    cd /tmp; \
    nv="nv-codec-headers-${NV_HEADERS_VERSION}"; \
    curl --fail --location --retry 2 -o "$nv.tar.gz" \
        "https://github.com/FFmpeg/nv-codec-headers/releases/download/n${NV_HEADERS_VERSION}/$nv.tar.gz"; \
    echo "${NV_HEADERS_SHA256}  $nv.tar.gz" | sha256sum --check; \
    tar -xf "$nv.tar.gz"; \
    make -C "$nv" PREFIX=/usr/local install; \
    sed '/\*\//q' "$nv/include/ffnvcodec/dynlink_loader.h" \
        > /opt/ffmpeg/share/dracanto/FFmpeg-nv-codec-headers-MIT.txt; \
    vulkan="Vulkan-Headers-${VULKAN_HEADERS_VERSION}"; \
    curl --fail --location --retry 2 -o "$vulkan.tar.gz" \
        "https://github.com/KhronosGroup/Vulkan-Headers/archive/refs/tags/v${VULKAN_HEADERS_VERSION}.tar.gz"; \
    echo "${VULKAN_HEADERS_SHA256}  $vulkan.tar.gz" | sha256sum --check; \
    tar -xf "$vulkan.tar.gz"; \
    cp -R "$vulkan/include/." /usr/local/include/; \
    rm -rf /tmp/*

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
    if [ -z "${CPU}" ]; then \
        extra="$extra --enable-ffnvcodec --enable-cuda --enable-nvdec --enable-vulkan"; \
    else \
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
