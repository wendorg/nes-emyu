#!/bin/sh
set -eu
export RUSTFLAGS="-C link-arg=-Wl,-z,max-page-size=16384"
for target in aarch64-linux-android x86_64-linux-android; do
    case "$target" in
        aarch64*) abi=arm64-v8a ;;
        *) abi=x86_64 ;;
    esac
    linker="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/$HOST_TAG/bin/${target}26-clang"
    cargo --config "target.$target.linker='$linker'" build --release --target "$target"
    mkdir -p "src/main/jniLibs/$abi"
    cp "target/$target/release/libnes_android.so" "src/main/jniLibs/$abi/"
done
