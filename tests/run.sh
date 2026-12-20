#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
export CARGO_TARGET_DIR="$PWD/target"
cargo test --release -p nes-core
cargo build --release -p nes-core
rustc --edition=2021 -O tests/reference.rs \
    --extern nes_core=target/release/libnes_core.rlib -o target/reference
python3 tests/qa.py "$@"
