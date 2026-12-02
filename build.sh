#!/usr/bin/env bash
set -euo pipefail

# Install Rust
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \
    | sh -s -- -y --profile minimal

source "$HOME/.cargo/env"

# Install WASM target
rustup target add wasm32-unknown-unknown

# Install Trunk
cargo install trunk --locked

# Build
trunk build --release

