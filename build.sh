#!/usr/bin/env bash
set -e
rustup target add wasm32-unknown-unknown
curl -L https://github.com/trunk-rs/trunk/releases/download/v0.22.2/trunk-x86_64-unknown-linux-gnu.tar.gz | tar -xz
./trunk build --release
