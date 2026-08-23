# tbrpg

A Rust crate. Still brewing.

The engine owns the Void. A local GGUF (llama.cpp, in-process) maps free text to cardinals. No HTTP.

```sh
TBRPG_MODEL=/path/to/llama-3.2-3b-instruct.Q4_K_M.gguf cargo run --release
```

`n` / `north` (and the other cardinals) skip the model. `cargo test` does not load weights.

```sh
cargo test
```
