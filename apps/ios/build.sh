#!/bin/bash
set -eu
cd "$(dirname "$0")"
mkdir -p target/include
cp ../../contracts/nes.h module.modulemap target/include/
if [[ ${1:-} == host ]]; then
  cargo build --release --locked
  clang -I target/include Host/check.c target/release/libnes_ios.a -o target/check
  swiftc -O -I target/include App/Core.swift Host/main.swift target/release/libnes_ios.a -o target/replay
  exit
fi
export IPHONEOS_DEPLOYMENT_TARGET=16.0
args=()
for arch in aarch64-apple-ios aarch64-apple-ios-sim; do
  cargo build --locked --release --target "$arch"
  args+=(-library "$PWD/target/$arch/release/libnes_ios.a" -headers "$PWD/target/include")
done
tmp=$(mktemp -d target/build.XXXXXX)
xcodebuild -create-xcframework "${args[@]}" -output "$tmp/NesCore.xcframework"
rm -rf target/NesCore.xcframework
mv "$tmp/NesCore.xcframework" target/
rmdir "$tmp"
xcodegen generate
