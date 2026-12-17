# Builds the browser demo of the SA components and serves it.
#
#   powershell -ExecutionPolicy Bypass -File web-serve.ps1 [-Port 8000] [-NoBuild]
#
# Needs: Rust with the wasm32-unknown-unknown target, wasm-bindgen matching the
# wasm-bindgen version in Cargo.lock, and Python for the static server.
param(
    [int]$Port = 8000,
    [switch]$NoBuild
)
$ErrorActionPreference = "Stop"
Push-Location $PSScriptRoot
try {
    $out = Join-Path $PSScriptRoot "target\web"
    New-Item -ItemType Directory -Force -Path $out | Out-Null
    if (-not $NoBuild) {
        # gpui_web's wasm_thread needs an unstable feature on stable, as in Zed.
        $env:RUSTC_BOOTSTRAP = "1"
        cargo build -p winrust-ui-web --target wasm32-unknown-unknown --release
    }
    $wasm = Join-Path $PSScriptRoot "target\wasm32-unknown-unknown\release\winrust_ui_web.wasm"
    if (-not (Test-Path $wasm)) {
        throw "no wasm at $wasm; run without -NoBuild first"
    }
    wasm-bindgen $wasm --out-dir $out --out-name winrust-ui-web --target web --no-typescript
    Copy-Item (Join-Path $PSScriptRoot "crates\winrust-ui-web\index.html") $out -Force
    Write-Output "serving http://localhost:$Port/"
    python -m http.server $Port --directory $out
}
finally {
    Pop-Location
}
