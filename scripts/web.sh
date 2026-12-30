#!/usr/bin/env bash
# Builds the web page into dist/web. Try it with: python3 -m http.server -d dist/web
# Needs the Rust target wasm32-unknown-unknown, cargo-about, wasm-opt (from binaryen), and
# wasm-bindgen of the version in Cargo.lock.
set -euo pipefail
cd "$(dirname "$0")/.."

out=dist/web
rm -rf "$out"
mkdir -p "$out"

export RUSTFLAGS="--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo --remap-path-prefix=$PWD=/cabindesign"
cargo build --locked --profile web --target wasm32-unknown-unknown -p cabin-app
wasm-bindgen --target web --no-typescript --out-dir "$out" \
    "${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/web/cabindesign.wasm"
wasm-opt -Os "$out/cabindesign_bg.wasm" -o "$out/small.wasm"
mv "$out/small.wasm" "$out/cabindesign_bg.wasm"

# The version in the addresses keeps a browser from mixing an old file with a new one.
size=$(wc -c < "$out/cabindesign_bg.wasm" | tr -d ' ')
version=$(cat "$out/cabindesign_bg.wasm" "$out/cabindesign.js" | git hash-object --stdin | cut -c1-12)
sed -e "s/SIZE/$size/g" -e "s/VERSION/$version/g" web/index.html > "$out/index.html"
cargo about generate --locked --workspace --fail -c packaging/about.toml \
    packaging/about.hbs -o "$out/THIRD-PARTY-LICENSES.txt"
cp LICENSE "$out/"
ls -l "$out"
