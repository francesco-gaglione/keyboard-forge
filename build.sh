#!/bin/sh
# Builds Keyboard Forge. Uses `cargo` from PATH when there is one, otherwise the
# Rust toolchain installed by rustup. Every argument goes to `cargo build`:
#
#   sh build.sh             debug build   -> target/debug/keyboard-forge
#   sh build.sh --release   release build -> target/release/keyboard-forge (LTO, stripped)
set -e
cd "$(dirname "$0")"

CARGO=$(command -v cargo || true)
if [ -z "$CARGO" ]; then
    for dir in "${CARGO_HOME:-$HOME/.cargo}/bin" "${RUSTUP_HOME:-$HOME/.rustup}"/toolchains/*/bin; do
        if [ -x "$dir/cargo" ]; then
            CARGO="$dir/cargo"
            PATH="$dir:$PATH"
            export PATH
            break
        fi
    done
fi
if [ -z "$CARGO" ]; then
    echo "Rust isn't installed: get it from https://rustup.rs" >&2
    exit 1
fi

"$CARGO" build "$@"
