#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"

cargo build --release

dist="$root/dist/tbrpg"
rm -rf "$dist"
mkdir -p "$dist"

cp "$root/target/release/tbrpg" "$dist/"

model="${TBRPG_BUNDLE_MODEL:-$HOME/models/qwen2.5-0.5b.gguf}"
if [[ ! -f "$model" ]]; then
  echo "missing GGUF at $model" >&2
  echo "set TBRPG_BUNDLE_MODEL or symlink ~/models/qwen2.5-0.5b.gguf" >&2
  exit 1
fi
cp "$model" "$dist/qwen2.5-0.5b.gguf"

cp "$root/LICENSE" "$dist/"

qwen_lic="$HOME/.ollama/models/blobs/sha256-832dd9e00a68dd83b3c3fb9f5588dad7dcf337a0db50f7d9483f310cd292e92e"
if [[ -f "$qwen_lic" ]]; then
  cp "$qwen_lic" "$dist/LICENSE-qwen2.5.txt"
fi

rm -f "$root/dist/tbrpg-macos.zip"
(
  cd "$root/dist"
  zip -r tbrpg-macos.zip tbrpg
)

echo "wrote $root/dist/tbrpg-macos.zip"
