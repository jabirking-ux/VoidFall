# VOIDFALL — Testing & Verification Guide

## 1. Rust Unit & Stress Tests
```powershell
cargo test --manifest-path rust/game_core/Cargo.toml
cargo test --manifest-path tools/svg_validator/Cargo.toml
```

## 2. SVG Asset Pipeline Validation
```powershell
cargo run --manifest-path tools/svg_validator/Cargo.toml --release -- --root .
```

## 3. Godot Headless Verification
```powershell
godot --headless --path . --import
godot --headless --path . --script tests/godot/run_tests.gd --quit
```
