#!/usr/bin/env bash
# Download the pinned sidecar GGUF and check its sha256. Usage: download-gguf.sh DEST_PATH
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
# shellcheck source=gguf.env
source "$root/scripts/gguf.env"

dest="${1:?usage: download-gguf.sh DEST_PATH}"
mkdir -p "$(dirname "$dest")"
curl -L --fail -o "$dest" "$GGUF_URL"
got="$(
  if command -v shasum >/dev/null 2>&1; then
    shasum -a 256 "$dest" | awk '{print $1}'
  elif command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$dest" | awk '{print $1}'
  else
    python3 -c "import hashlib,sys; h=hashlib.sha256();
f=open(sys.argv[1],'rb');
[h.update(c) for c in iter(lambda: f.read(1<<20), b'')];
print(h.hexdigest())" "$dest"
  fi
)"
if [[ "$got" != "$GGUF_SHA256" ]]; then
  echo "sha256 mismatch: got $got want $GGUF_SHA256" >&2
  exit 1
fi
echo "ok $dest"
