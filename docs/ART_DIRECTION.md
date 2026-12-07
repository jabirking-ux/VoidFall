# VOIDFALL — Art Direction & SVG Standards

## 1. Visual Identity
VOIDFALL uses a **dark arcane pixel-art-inspired** aesthetic authored strictly as **handcrafted SVGs**.
Every SVG is built on an integer pixel grid (`shape-rendering="crispEdges"` or integer-aligned `<rect>`/`<path>` clusters) so that when rasterized or rendered in Godot at `480×270` with `Nearest` filtering, silhouettes read with crisp, unmistakable pixel-art clarity.

## 2. Grid & Proportions
- **Characters**: `24×24` viewBox (`24×24` px). Distinct headgear, cloak/armor silhouette, `1px` dark outline (`#0b0914`), top-left directional highlight, bottom-right shadow.
- **Small Enemies**: `16×16` viewBox.
- **Medium Enemies**: `24×24` viewBox.
- **Large / Elite Enemies**: `32×32` viewBox.
- **Bosses**: `48×48` viewBox.
- **Weapons & Icons**: `16×16` viewBox.
- **Projectiles**: `12×12` viewBox.
- **Tiles**: `16×16` viewBox (seamless edges).
- **Environment Props**: `32×32` viewBox (trees, pillars, crystals, hazards).

## 3. SVG Structural Rules
1. Valid XML with `xmlns="http://www.w3.org/2000/svg"`.
2. Explicit `viewBox="0 0 W H"`, `width="W"`, `height="H"`.
3. `shape-rendering="crispEdges"` on pixel-art sprites.
4. Logical `<g id="...">` groups: `shadow`, `body`, `armor`, `details`, `highlights`, `effects`.
5. No `<image>`, no `<foreignObject>`, no external `<use href="http...">`, no `<script>`.
6. Semantic colors from `assets/palettes/voidfall_palette.json`.
7. Animation frames named `<asset>_idle_0.svg`, `<asset>_idle_1.svg`, `<asset>_walk_0.svg`, `<asset>_walk_1.svg`, etc., or multi-state consistent anchors.
