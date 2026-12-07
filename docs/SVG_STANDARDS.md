# VOIDFALL — SVG Standards & Asset Pipeline

## 1. Authoritative Source Policy
All visual assets in VOIDFALL live under `assets/svg/` and are handcrafted pixel-art-inspired SVGs.

## 2. Validation (`tools/svg_validator`)
Run the Rust SVG validator from the repository root:
```powershell
cargo run --manifest-path tools/svg_validator/Cargo.toml --release -- --strict-palette
```
Checks performed:
- Valid XML with `<svg xmlns="http://www.w3.org/2000/svg">` root.
- Explicit integer `viewBox`, `width`, and `height`.
- Forbidden elements (`<image>`, `<foreignObject>`, `<script>`, external `http://`/`https://` references).
- Semantic palette compliance against `assets/palettes/voidfall_palette.json`.
- Outputs `assets/asset_manifest.json` indexing all validated SVGs, dimensions, and SVG groups.
