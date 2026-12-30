#!/usr/bin/env bash
# Build the Linux packages in Docker, on any system that has it.
#
# Usage: tools/build-linux.sh [x64] [arm64] [jetson-r35] [jetson-r39] [--test]
#   Without a name: all four, as for a release.
#   x64         Intel/AMD PCs
#   arm64       64-bit ARM computers
#   jetson-r35  NVIDIA Jetson Xavier NX (L4T R35, JetPack 5, Ubuntu 20.04)
#   jetson-r39  NVIDIA Jetson Orin NX (L4T R39, JetPack 7, Ubuntu 24.04)
#   --test      also run the workspace tests in the container. It has no GPU
#               and no audio devices: such tests skip and prove nothing.
#
# Output: target/packages/Dracanto-<version>-linux-<variant>.tar.gz (+ .sha256)
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
variants=()
run_tests=0
for argument in "$@"; do
    case "$argument" in
        x64 | arm64 | jetson-r35 | jetson-r39) variants+=("$argument") ;;
        --test) run_tests=1 ;;
        *) sed -n '2,13p' "$0" >&2; exit 2 ;;
    esac
done
[ "${#variants[@]}" -gt 0 ] || variants=(x64 arm64 jetson-r35 jetson-r39)
command -v docker >/dev/null || { echo "Missing build tool: docker" >&2; exit 1; }

out="$root/target/packages"
mkdir -p "$out"
version="$(sed -n 's/^version = "\(.*\)"/\1/p' "$root/Cargo.toml" | head -1)"
# A build that stops must not leave the packages of an earlier one.
for variant in "${variants[@]}"; do
    package="Dracanto-$version-linux-$variant.tar.gz"
    rm -f "${out:?}/$package" "${out:?}/$package.sha256"
done

for variant in "${variants[@]}"; do
    platform=linux/arm64
    ubuntu=20.04
    cpu=
    case "$variant" in
        x64) platform=linux/amd64 ;;
        jetson-r35) cpu=carmel ;;
        jetson-r39) ubuntu=24.04; cpu=cortex-a78ae ;;
    esac
    image="dracanto-build:$variant"
    # Build tree and Cargo registry live in a named volume per variant, so the
    # checkout stays untouched and the next build is incremental.
    volume="dracanto-build-$variant"

    docker build --platform "$platform" \
        --build-arg UBUNTU_VERSION="$ubuntu" --build-arg CPU="$cpu" \
        -t "$image" "$root/packaging/linux"

    docker run --rm --platform "$platform" \
        -v "$root":/src:ro -v "$volume":/work -v "$out":/out \
        -e VARIANT="$variant" -e RUN_TESTS="$run_tests" -e VERSION="$version" \
        -e HOST_UID="$(id -u)" -e HOST_GID="$(id -g)" \
        "$image" bash /src/packaging/linux/build-in-container.sh
done
