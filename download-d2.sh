#!/bin/bash
set -euo pipefail

VERSION="0.4.0-nightly.20261219.g1ade34301869"
URL="https://registry.npmjs.org/@d2lang/d2/-/d2-${VERSION}.tgz"

TMP_DIR=$(mktemp -d)
trap 'rm -rf "$TMP_DIR"' EXIT

curl -fL "$URL" -o "$TMP_DIR/d2.tgz"

mkdir -p assets/d2
tar -xzf "$TMP_DIR/d2.tgz" \
    -C "$TMP_DIR" \
    package/dist

rm -rf assets/d2/*
cp -R "$TMP_DIR/package/dist/." assets/d2/

echo "D2 ${VERSION} installed to assets/d2/"
