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
    package/dist package/LICENSE.txt package/THIRD_PARTY_NOTICES.txt

# Keep the notices in sync with the WASM package used by the web build.
notices=src/windows/about/licenses
cp "$TMP_DIR/package/LICENSE.txt" "$notices/D2-MPL-2.0.txt"
cp "$TMP_DIR/package/THIRD_PARTY_NOTICES.txt" "$notices/D2-THIRD-PARTY.txt"

rm -rf assets/d2/*
cp -R "$TMP_DIR/package/dist/." assets/d2/

echo "After changing D2 versions, update About and run python3 scripts/licenses.py."
echo "D2 ${VERSION} installed to assets/d2/"
