#!/bin/bash
# Makes the WebAssembly module that the page runs, with rustc, from the same sources as the program.
#
# Usage: tools/web_build.sh WORK_FOLDER
#
# The module is WORK_FOLDER/ferry.wasm. It must have no imports: a module without any can't reach the page, the
# network or anything else but its own memory.
set -eu
mkdir -p "$1"
work=$(realpath -e "$1")
cd "$(dirname "$0")/../ferry"
rustc --edition 2024 --crate-type cdylib --crate-name ferry --target wasm32-unknown-unknown \
  -C opt-level=s -C lto=fat -C codegen-units=1 -C panic=abort -C strip=symbols --remap-path-prefix "$HOME=/build" \
  -A dead_code -o "$work/ferry.wasm" src/web.rs
ls -l "$work/ferry.wasm"
