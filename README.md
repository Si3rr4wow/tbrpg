# tbrpg

A Rust crate. Still brewing.

The engine owns the Void. A local GGUF (llama.cpp, in-process) maps free text to cardinals. No HTTP.

Load order: `TBRPG_MODEL` if it is a file, else `qwen2.5-0.5b.gguf` next to the binary.

```sh
# dev, any GGUF
TBRPG_MODEL="$HOME/models/qwen2.5-0.5b.gguf" cargo run --release

# zip for a friend (copies ~/models/qwen2.5-0.5b.gguf, or TBRPG_BUNDLE_MODEL)
./scripts/bundle.sh
unzip dist/tbrpg-macos.zip
cd tbrpg && ./tbrpg
```

`n` / `north` skip the model. `cargo test` does not load weights.

```sh
cargo test
```
