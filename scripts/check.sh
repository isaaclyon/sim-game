#!/usr/bin/env bash
# Every check, in one command. There is no CI: run this before pushing or merging.
#   scripts/check.sh        check only
#   scripts/check.sh --fix  apply formatter and safe lint fixes first
set -euo pipefail
cd "$(dirname "$0")/.."

if [[ -z ${SIM_QUEUE_CHECK:-} && -x scripts/queue ]]; then
  exec scripts/queue check scripts/check.sh "$@"
fi

if [[ "${1:-}" == "--fix" ]]; then
  cargo fmt --all
  (cd web && npx biome check --write .)
fi

echo "==> secrets: gitleaks (full history)"
command -v gitleaks >/dev/null || { echo "gitleaks not installed: brew install gitleaks" >&2; exit 1; }
gitleaks git --redact --no-banner --log-level warn .
echo "==> files: line limit"
node --test ${SIM_QUEUE_THREADS:+--test-concurrency=$SIM_QUEUE_THREADS} scripts/*.test.mjs
node scripts/line-limit.mjs
echo "==> changes: entries"; node scripts/release.mjs --check
echo "==> rust: fmt";      cargo fmt --all --check
echo "==> rust: clippy";   cargo clippy --workspace --all-targets --locked -- -D warnings
echo "==> rust: clippy (wasm32)"
cargo clippy -p sim-wasm --target wasm32-unknown-unknown --locked -- -D warnings
echo "==> rust: test";     cargo test -p sim --locked
echo "==> web: wasm";      (cd web && npm run --silent wasm)
echo "==> web: test";      (cd web && npm test)
echo "==> web: biome";     (cd web && npx biome ci .)
echo "==> web: typecheck"; (cd web && npm run --silent typecheck)
echo "==> web: build";     (cd web && npx vite build --logLevel warn)
echo "All checks passed."
