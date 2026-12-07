# VOIDFALL — Build & Test Script
param(
    [switch]$SkipGodot
)

$ErrorActionPreference = "Stop"
$Root = Resolve-Path (Join-Path $PSScriptRoot "..\..")
Write-Host "=== VOIDFALL Build & Verification ($Root) ===" -ForegroundColor Cyan

Write-Host "[1/4] Testing & Building Rust game_core..." -ForegroundColor Yellow
cargo test --manifest-path (Join-Path $Root "rust\game_core\Cargo.toml")
cargo build --manifest-path (Join-Path $Root "rust\game_core\Cargo.toml") --release

Write-Host "[2/4] Testing & Running SVG Validator..." -ForegroundColor Yellow
cargo test --manifest-path (Join-Path $Root "tools\svg_validator\Cargo.toml")
cargo run --manifest-path (Join-Path $Root "tools\svg_validator\Cargo.toml") --release -- --strict-palette

if (-not $SkipGodot) {
    $godot = Get-Command godot -ErrorAction SilentlyContinue
    if ($godot) {
        Write-Host "[3/4] Importing Godot project..." -ForegroundColor Yellow
        & $godot.Source --headless --path $Root --import
        Write-Host "[4/4] Running Godot headless tests..." -ForegroundColor Yellow
        & $godot.Source --headless --path $Root --script "res://tests/godot/run_tests.gd" --quit
    } else {
        Write-Warning "Godot CLI not found on PATH; skipping Godot headless checks."
    }
}
Write-Host "=== VOIDFALL Build Complete ===" -ForegroundColor Green
