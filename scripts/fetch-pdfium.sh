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
RELEASE="chromium/8165"
# (also runs with the old bash 3 of macOS: no associative arrays)
sha256_of_platform() {
  case "$1" in
    linux-x64) echo ba7865e16c0271daab75256790be06c26272190afe6e2a70eae0bb39bb99089c ;;
    linux-arm64) echo 338f5dcc907a20331812ae8ab01b16ff18966f4a247d790c8ad8fb49029d768b ;;
    win-x64) echo ca7338ae7779b8b1b82f4580305c4d762d214f8df1d54b47647fe3cc75989ded ;;
    win-arm64) echo d65e405c59cffe6fe36c0935b90d40ddf3ce75ef284f3168a28dcf00d0388131 ;;
    mac-arm64) echo 112e74d717f3e0310273b70f3c8780e8a61ff11b34834124465c8305c841d350 ;;
    mac-x64) echo 07285915b564e46a432a9909dbc1f15892885ca6489e3faeefc70dee77ed371a ;;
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
