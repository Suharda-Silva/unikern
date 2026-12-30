#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
rustup target add wasm32-unknown-unknown
cargo build -p unikern --target wasm32-unknown-unknown --release
mkdir -p web
cp target/wasm32-unknown-unknown/release/unikern.wasm web/unikern.wasm
printf 'Built web/unikern.wasm (%s bytes)\n' "$(wc -c < web/unikern.wasm)"
