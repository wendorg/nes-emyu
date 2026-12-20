#!/bin/sh
set -eu
cd "$(dirname "$0")"
cargo build --locked --release --target wasm32-unknown-unknown
wasm-bindgen --target web --out-dir dist target/wasm32-unknown-unknown/release/nes_web.wasm
compile() {
  tsc --strict --target ES2022 --module ES2022 --lib "ES2022,ESNext.Disposable,$1" --outDir dist "$2"
}
cp worker.ts dist/worker.ts
compile WebWorker dist/worker.ts
rm dist/worker.ts
compile DOM main.ts
cp index.html sound.js dist/
