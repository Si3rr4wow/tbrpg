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
cp "$root/licenses/LICENSE-qwen2.5.txt" "$dist/"

rm -f "$root/dist/tbrpg-macos.zip"
(
  cd "$root/dist"
  zip -r tbrpg-macos.zip tbrpg
)

echo "wrote $root/dist/tbrpg-macos.zip"
