#!/usr/bin/env bash
# Load smoke.env and run one SDK's smoke test against a real environment.
# Usage: scripts/smoke.sh <rust|python|typescript|go> [env file]
set -euo pipefail
cd "$(dirname "$0")/.."
lang="${1:-}"
env_file="${2:-smoke.env}"
[[ "$env_file" = /* ]] || env_file="$(pwd)/$env_file"
if [[ "$lang" != "rust" && "$lang" != "python" && "$lang" != "typescript" && "$lang" != "go" ]]; then
  echo "usage: scripts/smoke.sh <rust|python|typescript|go> [env file]" >&2
  exit 2
fi
if [[ ! -f "$env_file" ]]; then
  echo "missing $env_file; run: cp smoke.env.example smoke.env and fill it in" >&2
  exit 1
fi
set -a
# shellcheck disable=SC1090
source "$env_file"
set +a
case "$lang" in
  rust)
    cd rust
    RUST_LOG="${RUST_LOG:-warn}" exec cargo run --quiet --example smoke
    ;;
  python)
    cd python
    exec uv run --quiet python examples/smoke.py
    ;;
  typescript)
    cd typescript
    [[ -d node_modules ]] || npm install --silent
    exec npx --no-install tsx examples/smoke.ts
    ;;
  go)
    cd go
    exec go run ./examples/smoke
    ;;
esac
