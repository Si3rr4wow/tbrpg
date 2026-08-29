# tbrpg

A Rust crate. Still brewing.

The engine owns the Void. A local GGUF (llama.cpp, in-process) maps free text to cardinals. No HTTP.

Load order: `TBRPG_MODEL` if it is a file, else `qwen2.5-0.5b.gguf` next to the binary.

## macOS

Needs a C toolchain (Xcode / CLT). llama.cpp uses **Metal**.

```sh
TBRPG_MODEL="$HOME/models/qwen2.5-0.5b.gguf" cargo run --release
./scripts/bundle.sh
unzip dist/tbrpg-macos.zip
cd tbrpg && ./tbrpg
```

## Windows

Needs Visual Studio Build Tools (C++ **and** the Clang/LLVM component for bindgen), CMake, Ninja, and the [Vulkan SDK](https://vulkan.lunarg.com/) with `VULKAN_SDK` set. llama.cpp uses **Vulkan**. Use Ninja (`CMAKE_GENERATOR=Ninja`) and compile llama.cpp with **MSVC** (`CMAKE_C_COMPILER` / `CMAKE_CXX_COMPILER` = `cl`); do not put an older standalone Clang on `PATH` or MSVC’s STL will reject it (`STL1000`). Visual Studio’s parallel ExternalProject step races `vulkan-shaders-gen`.

```powershell
$env:TBRPG_MODEL = "$HOME\models\qwen2.5-0.5b.gguf"
cargo run --release
.\scripts\bundle.ps1
# dist\tbrpg-windows.zip — unzip and run tbrpg.exe from that folder
```

`TBRPG_BUNDLE_MODEL` overrides which GGUF the bundle scripts copy. GitHub Releases (tag `v*`) attach both zips. Before zipping, `bundle.ps1` runs `scripts/sync-windows-deps.ps1`, which reads `dumpbin /dependents` for `tbrpg.exe` and auto-copies every non-system DLL it imports (the MSVC runtime, OpenMP, etc.) from `VCToolsRedistDir` into the bundle, so the zip runs on machines without a matching Visual C++ Redistributable. Any dependency that is neither OS-provided nor found in the redist fails the build.

`n` / `north` skip the model. `cargo test` does not load weights.

```sh
cargo test
```
