#!/usr/bin/env bash
# Downloads prebuilt PDFium libraries (https://github.com/bblanchon/pdfium-binaries)
# into vendor/pdfium/<platform>/ and verifies their SHA-256 checksums.
#
# Usage: scripts/fetch-pdfium.sh [platform...]
#        platforms: linux-x64 linux-arm64 win-x64 win-arm64 mac-x64 mac-arm64
#        (default: linux-x64 win-x64 mac-x64 mac-arm64)
set -euo pipefail

# Keep this current (security fixes in the PDF parser): the newest release
# that is at least 14 days old. Checksums from the GitHub release digests.
RELEASE="chromium/8193"
# (also runs with the old bash 3 of macOS: no associative arrays)
sha256_of_platform() {
  case "$1" in
    linux-x64) echo 36c4e0662cd8189e43a67632dc39ed895ff80d68d51213058f17cc2d186845d3 ;;
    linux-arm64) echo b1277515589da87eff56325f56cbd2cf1c7e5a0cf9ab5ef82af46f3690d36792 ;;
    win-x64) echo 7af887b8d1644395b5b2f536c67e58c8901e6cd5d3ae78b6d1aa94e6cb92017f ;;
    win-arm64) echo dc7a249524db527c22bf31158e9ff02374396ed2da6783d85dae7073e92d198e ;;
    mac-arm64) echo c300f2e27aa33b08d68ca0170491a0d99197eea932f63b817d57745d0ab22ca0 ;;
    mac-x64) echo 01d8ffa1fb48a26ce0a397a10f2e2190be2dafeac66342521e57c9752a4e7cf0 ;;
  esac
}
sha256_of_file() {
  if command -v sha256sum >/dev/null; then sha256sum "$1"; else shasum -a 256 "$1"; fi | cut -d' ' -f1
}

cd "$(dirname "$0")/.."
platforms=("$@")
if [ ${#platforms[@]} -eq 0 ]; then
  platforms=(linux-x64 win-x64 mac-x64 mac-arm64)
fi

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

for p in "${platforms[@]}"; do
  expected=$(sha256_of_platform "$p")
  if [ -z "$expected" ]; then
    echo "unknown platform: $p" >&2
    exit 1
  fi
  archive="$tmp/pdfium-$p.tgz"
  echo "downloading PDFium $RELEASE for $p"
  curl --fail --location --silent --show-error --proto '=https' --tlsv1.2 \
    -o "$archive" "https://github.com/bblanchon/pdfium-binaries/releases/download/$RELEASE/pdfium-$p.tgz"
  actual=$(sha256_of_file "$archive")
  if [ "$actual" != "$expected" ]; then
    echo "checksum mismatch for $p: expected $expected, got $actual" >&2
    exit 1
  fi
  rm -rf "vendor/pdfium/$p"
  mkdir -p "vendor/pdfium/$p"
  tar -xzf "$archive" -C "vendor/pdfium/$p" --no-same-owner
  echo "ok: vendor/pdfium/$p"
done
