param(
    [string]$Exe,
    [string]$DistDir
)

$ErrorActionPreference = "Stop"

$root = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
if (-not $Exe) {
    $Exe = Join-Path $root "target\release\tbrpg.exe"
}
if (-not $DistDir) {
    $DistDir = Join-Path $root "dist\tbrpg"
}

if (-not (Test-Path $Exe)) {
    throw "exe not found at $Exe"
}
if (-not (Test-Path $DistDir)) {
    throw "dist dir not found at $DistDir"
}

# dumpbin ships with MSVC and lands on PATH inside a VS developer environment
# (the CI job uses ilammy/msvc-dev-cmd). Without it we can only warn, not verify.
$dumpbinCmd = Get-Command dumpbin -ErrorAction SilentlyContinue
if (-not $dumpbinCmd) {
    Write-Warning "dumpbin not on PATH; skipping DLL dependency sync (run inside a VS developer shell to enable it)"
    return
}

$output = & $dumpbinCmd.Source /dependents $Exe
$deps = $output |
    ForEach-Object {
        if ($_ -match '^\s+([A-Za-z0-9_.+-]+\.dll)\s*$') { $Matches[1] }
    } |
    Sort-Object -Unique

# DLLs present on a clean Windows 10/11 machine. Not ours to ship. The api-ms-win-*
# and ext-ms-win-* API sets (which front the UCRT) are handled by the wildcards below.
$systemDlls = @(
    "kernel32.dll", "kernelbase.dll", "ntdll.dll", "msvcrt.dll",
    "advapi32.dll", "user32.dll", "gdi32.dll", "gdi32full.dll",
    "ole32.dll", "oleaut32.dll", "combase.dll", "sechost.dll",
    "shell32.dll", "shlwapi.dll",
    "ws2_32.dll", "mswsock.dll", "rpcrt4.dll",
    "bcrypt.dll", "bcryptprimitives.dll", "ncrypt.dll", "crypt32.dll",
    "secur32.dll", "sspicli.dll",
    "userenv.dll", "profapi.dll",
    "powrprof.dll", "winmm.dll", "version.dll",
    "setupapi.dll", "cfgmgr32.dll", "dbghelp.dll",
    "ucrtbase.dll"
)

# Index the build toolset's x64 redistributable DLLs by name. These are the ones
# Microsoft ships for redistribution, so we may copy them automatically.
$redistIndex = @{}
if ($env:VCToolsRedistDir -and (Test-Path $env:VCToolsRedistDir)) {
    Get-ChildItem -Path $env:VCToolsRedistDir -Recurse -Filter *.dll -ErrorAction SilentlyContinue |
        Where-Object { $_.FullName -match '\\x64\\' } |
        ForEach-Object {
            $key = $_.Name.ToLowerInvariant()
            if (-not $redistIndex.ContainsKey($key)) {
                $redistIndex[$key] = $_.FullName
            }
        }
}

$copied = @()
$missing = @()
foreach ($dep in $deps) {
    $lower = $dep.ToLowerInvariant()
    if ($lower -like "api-ms-win-*" -or $lower -like "ext-ms-win-*") {
        continue
    }
    if ($systemDlls -contains $lower) {
        continue
    }
    if (Test-Path (Join-Path $DistDir $dep)) {
        continue
    }
    if ($redistIndex.ContainsKey($lower)) {
        Copy-Item $redistIndex[$lower] $DistDir
        $copied += $dep
        continue
    }
    $missing += $dep
}

Write-Host "Direct DLL dependencies of $(Split-Path -Leaf $Exe):"
$deps | ForEach-Object { Write-Host "  $_" }
if ($copied.Count -gt 0) {
    Write-Host "Auto-copied from VCToolsRedistDir:"
    $copied | ForEach-Object { Write-Host "  $_" }
}

if ($missing.Count -gt 0) {
    throw "unbundled non-system DLLs with no redist source: $($missing -join ', '). Bundle them manually, or add to the system allowlist in this script if they are OS-provided."
}

Write-Host "OK: every non-system dependency is bundled."
