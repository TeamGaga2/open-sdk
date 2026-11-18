#!/usr/bin/env bash
# Load smoke.env and run the smoke test against a real environment.
# Usage: scripts/smoke.sh [env file]
set -euo pipefail
cd "$(dirname "$0")/.."
env_file="${1:-smoke.env}"
if [[ ! -f "$env_file" ]]; then
  echo "missing $env_file; run: cp smoke.env.example $env_file and fill it in" >&2
  exit 1
fi
set -a
# shellcheck disable=SC1090
source "$env_file"
set +a
RUST_LOG="${RUST_LOG:-warn}" exec cargo run --quiet --example smoke
