#!/usr/bin/env bash
# Release gate: every check that must pass before a release.
#
#   1. Secret scan of the whole git history (gitleaks if installed,
#      otherwise a search for typical key and token patterns)
#   2. Vulnerability scan of the dependencies (cargo audit)
#   3. Dependencies at least 14 days old, licences allowed
#   4. Static analysis (rustfmt, clippy for Linux, Windows and macOS)
#   5. All tests, including hundreds of damaged and hostile PDFs
#      (tests/robustness.rs) and the restricted PDF engine (tests/engine.rs)
#
# Usage: scripts/check.sh [--quick]   (--quick skips the tests)
set -uo pipefail
cd "$(dirname "$0")/.."

failed=()
step() {
  local name="$1"; shift
  echo
  echo "=== $name"
  if "$@"; then echo "--- ok: $name"; else echo "--- FAILED: $name"; failed+=("$name"); fi
}

secret_scan() {
  if command -v gitleaks >/dev/null; then
    gitleaks git --no-banner --redact .
    return
  fi
  echo "(gitleaks not installed: searching for key and token patterns)"
  # The line with the patterns themselves is in the history, too: left out.
  local hits
  hits=$(git log -p --all | grep -nE \
    'BEGIN [A-Z ]*PRIVATE KEY|untrusted comment: minisign encrypted secret key|ghp_[A-Za-z0-9]{30}|github_pat_[A-Za-z0-9_]{20}|AKIA[0-9A-Z]{16}|xox[abp]-[A-Za-z0-9-]{10}|sk-[A-Za-z0-9]{32}' \
    | grep -vF 'ghp_[A-Za-z0-9]{30}|github_pat_[' || true)
  local files
  files=$(git ls-files | grep -iE '\.(key|pem|p12|pfx)$|(^|/)\.env$|id_rsa|id_ed25519' || true)
  if [ -n "$hits$files" ]; then
    echo "$hits"
    echo "$files"
    return 1
  fi
}

step "Secret scan" secret_scan
step "Vulnerability scan (cargo audit)" cargo audit --deny unsound
step "Dependencies at least 14 days old" python3 scripts/check-release-age.py --days 14
step "Licences" python3 scripts/check-licenses.py
step "Formatting" cargo fmt --check
step "Static analysis Linux" cargo clippy --locked --all-targets -- -D warnings
step "Static analysis Windows" cargo clippy --locked --all-targets --target x86_64-pc-windows-gnu -- -D warnings
step "Static analysis macOS" cargo clippy --locked --all-targets --target aarch64-apple-darwin -- -D warnings
if [ "${1:-}" != "--quick" ]; then
  step "Tests" cargo test --locked
fi

echo
if [ ${#failed[@]} -eq 0 ]; then
  echo "All checks passed."
else
  echo "FAILED: ${failed[*]}"
  exit 1
fi
