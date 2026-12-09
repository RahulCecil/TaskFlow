param([switch]$Development)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:ProgramFiles\nodejs;$env:PATH"
foreach ($tool in @("node", "npm.cmd", "cargo")) {
    if (-not (Get-Command $tool -ErrorAction SilentlyContinue)) {
        throw "Missing $tool. Install Node.js, Rust, and Visual Studio C++ Build Tools on Windows."
    }
}

# Windows toolchains cannot reliably build from WSL's UNC paths.
$staged = $root.StartsWith("\\")
if ($staged) {
    $base = Join-Path $env:LOCALAPPDATA "TaskFlow-build"
    $work = Join-Path (Join-Path $base "sources") ([guid]::NewGuid().ToString())
    New-Item -ItemType Directory -Force $work | Out-Null
    robocopy $root $work /E /XD .git node_modules target dist /XF .DS_Store /NFL /NDL /NJH /NJS /NP | Out-Null
    if ($LASTEXITCODE -ge 8) { throw "Copy to Windows build directory failed: $LASTEXITCODE" }
    $env:CARGO_TARGET_DIR = Join-Path $base "src-tauri\target"
} else {
    $work = $root
}
Push-Location $work
try {
    & npm.cmd ci
    if ($LASTEXITCODE -ne 0) { throw "npm ci failed: $LASTEXITCODE" }
    & npm.cmd run build
    if ($LASTEXITCODE -ne 0) { throw "Frontend build failed: $LASTEXITCODE" }
    & npm.cmd test
    if ($LASTEXITCODE -ne 0) { throw "Frontend tests failed: $LASTEXITCODE" }
    Push-Location src-tauri
    try {
        & cargo test --release
        if ($LASTEXITCODE -ne 0) { throw "Rust tests failed: $LASTEXITCODE" }
    } finally { Pop-Location }
    if ($Development) {
        & npm.cmd run tauri dev
        if ($LASTEXITCODE -ne 0) { throw "Development run failed: $LASTEXITCODE" }
    }
    $bundle = Join-Path $root "src-tauri\target\release\bundle"
    $target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $work "src-tauri\target" }
    $builtBundle = Join-Path $target "release\bundle"
    # The staged target directory persists between builds, so clear old installers before copying.
    Remove-Item -LiteralPath $builtBundle -Recurse -Force -ErrorAction SilentlyContinue
    & npm.cmd run tauri build
    if ($LASTEXITCODE -ne 0) { throw "Windows installer build failed: $LASTEXITCODE" }
    if ($builtBundle -ne $bundle) {
        New-Item -ItemType Directory -Force $bundle | Out-Null
        robocopy $builtBundle $bundle /E /NFL /NDL /NJH /NJS /NP | Out-Null
        if ($LASTEXITCODE -ge 8) { throw "Copying installers failed: $LASTEXITCODE" }
    }
    Write-Host "Installers available in $bundle"
} finally {
    Pop-Location
    if ($staged) { Remove-Item -LiteralPath $work -Recurse -Force }
}
