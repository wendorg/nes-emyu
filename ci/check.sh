#!/bin/sh
set -eu
cargo fmt --all -- --check
cargo test --workspace --locked
cc -std=c11 -Wall -Werror -x c -fsyntax-only contracts/nes.h
c++ -std=c++17 -Wall -Werror -x c++ -fsyntax-only contracts/nes.h
