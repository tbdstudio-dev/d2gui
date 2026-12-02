#!/usr/bin/env bash
set -e
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
rustup target add wasm32-unknown-unknown
cargo install trunk
#curl -L https://github.com/trunk-rs/trunk/releases/download/v0.22.2/trunk-x86_64-unknown-linux-gnu.tar.gz | tar -xz
#curl -L https://github.com/trunk-rs/trunk/releases/download/v0.22.2/trunk-aarch64-apple-darwin.tar.gz | tar -xz
trunk build --release
