$ErrorActionPreference = "Stop"

Push-Location $PSScriptRoot
try {
    cargo build --target wasm32-unknown-unknown --release
    if ($LASTEXITCODE -ne 0) {
        throw "WASM build failed with exit code $LASTEXITCODE"
    }
    Copy-Item "target/wasm32-unknown-unknown/release/silk_wasm.wasm" "web/silk_wasm.wasm" -Force
    $size = (Get-Item "web/silk_wasm.wasm").Length
    Write-Host ("Built web/silk_wasm.wasm ({0:N0} bytes / {1:N2} MB)" -f $size, ($size / 1MB))
} finally {
    Pop-Location
}
