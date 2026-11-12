#!/usr/bin/env bash
# 读取 smoke.env，对真实环境跑一遍冒烟测试。用法：scripts/smoke.sh [env 文件]
set -euo pipefail
cd "$(dirname "$0")/.."
env_file="${1:-smoke.env}"
if [[ ! -f "$env_file" ]]; then
  echo "缺少 $env_file，先执行：cp smoke.env.example $env_file 并填写" >&2
  exit 1
fi
set -a
# shellcheck disable=SC1090
source "$env_file"
set +a
RUST_LOG="${RUST_LOG:-warn}" exec cargo run --quiet --example smoke
