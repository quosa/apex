#!/usr/bin/env bash
# Compiles crates/sim-wasm and writes the JavaScript bindings to web/pkg.
set -euo pipefail
cd "$(dirname "$0")/../.."

# The command line tool must match the library version in Cargo.lock exactly.
version=$(sed -n '/^name = "wasm-bindgen"$/{n;s/version = "\(.*\)"/\1/p;}' Cargo.lock)
tools="${APEX_TOOLS_DIR:-$PWD/target/tools}/wasm-bindgen-$version"
if [ ! -x "$tools/bin/wasm-bindgen" ]; then
  case "$(uname -s)-$(uname -m)" in
    Linux-x86_64) platform=x86_64-unknown-linux-musl ;;
    Linux-aarch64) platform=aarch64-unknown-linux-gnu ;;
    Darwin-arm64) platform=aarch64-apple-darwin ;;
    Darwin-x86_64) platform=x86_64-apple-darwin ;;
    *) platform=none ;;
  esac
  mkdir -p "$tools/bin"
  release="https://github.com/wasm-bindgen/wasm-bindgen/releases/download/$version"
  # The released binary takes seconds; compiling it takes minutes.
  curl -sfL "$release/wasm-bindgen-$version-$platform.tar.gz" |
    tar xz -C "$tools/bin" --strip-components 1 ||
    cargo install wasm-bindgen-cli --version "$version" --locked --root "$tools"
fi

target="${CARGO_TARGET_DIR:-$PWD/target}"
cargo build --release --locked -p apex-sim-wasm --target wasm32-unknown-unknown
"$tools/bin/wasm-bindgen" --target web --out-dir web/pkg \
  "$target/wasm32-unknown-unknown/release/apex_sim_wasm.wasm"
