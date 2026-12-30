#!/bin/sh
# Everything a change must pass.
set -e
cd "$(dirname "$0")"
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
