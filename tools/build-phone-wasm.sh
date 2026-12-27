#!/usr/bin/env bash
# Builds the part of the phone microphone that runs in the browser and puts it where
# rsing-phone embeds it. Run it after a change of rsing-phone-web or rsing-pitch.
# Needs the target once: rustup target add wasm32-unknown-unknown
set -euo pipefail
cd "$(dirname "$0")/.."

RUSTFLAGS="-C strip=symbols --remap-path-prefix=$PWD=." \
    cargo build --locked --release -p rsing-phone-web --target wasm32-unknown-unknown
cp target/wasm32-unknown-unknown/release/rsing_phone_web.wasm crates/rsing-phone/web/phone.wasm
ls -l crates/rsing-phone/web/phone.wasm
