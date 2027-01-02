#!/usr/bin/env bash
# Builds a release for Windows (x86_64) on Linux with MinGW and packs it into
# dist/VersoloPDF-<version>-windows-x64-portable.zip (for use without
# installing). The installer is made from it by the Windows workflow on GitHub
# (scripts/make-installer.ps1). The name must not end in "-windows-x64.zip":
# versions up to 1.5.4 would install such a package by themselves.
set -euo pipefail
cd "$(dirname "$0")/.."

VERSION=$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)
TARGET=x86_64-pc-windows-gnu
NAME="VersoloPDF-$VERSION-windows-x64"
OUT="dist/$NAME"
ZIP="$NAME-portable"

[ -f vendor/pdfium/win-x64/bin/pdfium.dll ] || scripts/fetch-pdfium.sh win-x64
cargo build --release --target $TARGET

rm -rf "$OUT" "dist/$ZIP.zip"
mkdir -p "$OUT/licenses/pdfium"
cp "target/$TARGET/release/versolopdf.exe" "$OUT/VersoloPDF.exe"
cp "target/$TARGET/release/versolopdf-engine.exe" "$OUT/versolopdf-engine.exe"
cp vendor/pdfium/win-x64/bin/pdfium.dll "$OUT/"
cp README.md LICENSE-MIT LICENSE-APACHE THIRD_PARTY_NOTICES.md SECURITY.md "$OUT/"
cp vendor/pdfium/win-x64/LICENSE "$OUT/licenses/pdfium/LICENSE"
cp vendor/pdfium/win-x64/licenses/* "$OUT/licenses/pdfium/"
(cd dist && python3 -c "import shutil; shutil.make_archive('$ZIP', 'zip', '.', '$NAME')")
sha256sum "dist/$ZIP.zip" | sed "s|dist/||" | tee "dist/$ZIP.zip.sha256"
