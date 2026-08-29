$ErrorActionPreference = "Stop"

$root = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
Set-Location $root

# VS generator + cmake --parallel races ExternalProject vulkan-shaders-gen (missing cmake_install.cmake).
if (-not $env:CMAKE_GENERATOR) {
    if (Get-Command ninja -ErrorAction SilentlyContinue) {
        $env:CMAKE_GENERATOR = "Ninja"
    } else {
        $env:CMAKE_BUILD_PARALLEL_LEVEL = "1"
    }
}

# Clang on PATH + new MSVC headers → STL1000. Keep llama.cpp on cl.exe.
if (-not $env:CMAKE_C_COMPILER) {
    $env:CMAKE_C_COMPILER = "cl"
}
if (-not $env:CMAKE_CXX_COMPILER) {
    $env:CMAKE_CXX_COMPILER = "cl"
}

cargo build --release
if ($LASTEXITCODE -ne 0) {
    throw "cargo build --release failed with exit code $LASTEXITCODE"
}

$dist = Join-Path $root "dist\tbrpg"
if (Test-Path $dist) {
    Remove-Item -Recurse -Force $dist
}
New-Item -ItemType Directory -Path $dist | Out-Null

Copy-Item (Join-Path $root "target\release\tbrpg.exe") $dist

$model = if ($env:TBRPG_BUNDLE_MODEL) {
    $env:TBRPG_BUNDLE_MODEL
} else {
    Join-Path $HOME "models\qwen2.5-0.5b.gguf"
}
if (-not (Test-Path -Path $model -PathType Leaf)) {
    throw "missing GGUF at $model (set TBRPG_BUNDLE_MODEL or place qwen2.5-0.5b.gguf in ~/models)"
}
Copy-Item $model (Join-Path $dist "qwen2.5-0.5b.gguf")

Copy-Item (Join-Path $root "LICENSE") $dist
Copy-Item (Join-Path $root "licenses\LICENSE-qwen2.5.txt") $dist

$vulkanDll = $null
if ($env:VULKAN_SDK) {
    foreach ($candidate in @(
            (Join-Path $env:VULKAN_SDK "Bin\vulkan-1.dll"),
            (Join-Path $env:VULKAN_SDK "runtime\x64\vulkan-1.dll")
        )) {
        if (Test-Path $candidate) {
            $vulkanDll = $candidate
            break
        }
    }
}
if ($vulkanDll) {
    Copy-Item $vulkanDll $dist
}

# Copy every non-system DLL the exe imports (MSVC runtime, OpenMP, ...) straight
# from the build toolset's redist, and fail if any dependency has no known source.
# Runs before zipping so a broken archive is never written.
& (Join-Path $PSScriptRoot "sync-windows-deps.ps1") `
    -Exe (Join-Path $root "target\release\tbrpg.exe") `
    -DistDir $dist

$zip = Join-Path $root "dist\tbrpg-windows.zip"
if (Test-Path $zip) {
    Remove-Item -Force $zip
}
Compress-Archive -Path $dist -DestinationPath $zip

Write-Host "wrote $zip"
