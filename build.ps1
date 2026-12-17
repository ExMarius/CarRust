$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    throw 'Rust/Cargo is required. Install the pinned Rust toolchain, then install cargo-horizon-mod for the f1bb66f build.'
}
python tools/validate_assets.py
if ($LASTEXITCODE -ne 0) { throw 'Committed assets failed validation.' }
cargo horizon-mod check
if ($LASTEXITCODE -ne 0) { throw 'Horizon source/SDK check failed.' }
cargo test
if ($LASTEXITCODE -ne 0) { throw 'Rust unit tests failed.' }
cargo horizon-mod build
if ($LASTEXITCODE -ne 0) { throw 'Native .hmod package build failed.' }
Write-Host 'Built target/horizon-mod/carrust.hmod against the pinned f1bb66f SDK.'
