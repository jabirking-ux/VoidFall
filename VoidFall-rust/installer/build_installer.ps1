# Build VoidFall-rust release binaries and package with rsis (https://github.com/vanything/rsis)
cargo build --release --bin voidfall --bin voidfall-noc --bin majin-service
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
if (Get-Command rsis -ErrorAction SilentlyContinue) {
    rsis build "$PSScriptRoot\voidfall.rsis"
} else {
    Write-Host "rsis CLI not found. Install from https://github.com/vanything/rsis and run: rsis build installer\voidfall.rsis"
}
