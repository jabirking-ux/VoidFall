# VOIDFALL

**VOIDFALL** is an original 2D top-down survival action roguelike built with **Godot 4.7.2** (GDScript) and **Rust** (`godot-rust` / `gdext` GDExtension), featuring **100% handcrafted pixel-art-inspired SVG artwork**.

## Features
- **3 Playable Characters**: Vael (Voidblade), Lyra (Starweaver), Kael (Ironclad) — each with unique stats, starting weapon, and active ability.
- **8 Base Weapons + 5 Weapon Evolutions**: Melee arcs, homing astral bolts, orbiting sigils, chain lightning, toxic plague flasks, crimson lances, frost novas, and autonomous void turrets.
- **10 Enemy Archetypes & 2 Boss Encounters**: Swarm mites, shadow stalkers, obsidian golems, ranged rift spitters, volatile husks, front-shielded aegis constructs, cult acolyte summoners, elite dread knights, the Void Harbinger mini-boss, and the multi-phase Archon of Ashes.
- **3 Procedural Biomes**: Forgotten Forest, Ancient Ruins, and Volcanic Wasteland (`1600×1600` arenas, `480×270` crisp pixel-art viewport).
- **Rust GDExtension Core (`VoidfallSim`)**: Spatial hash grid, batched enemy separation steering, batched projectile simulation & hit detection, wave director, and seeded procedural arena generation.
- **Handcrafted SVG Pipeline (`svg_validator`)**: Automated XML/SVG/palette/manifest validation for all assets under `assets/svg/`.
- **Meta-Progression & Persistence**: Versioned save system with backup recovery, permanent Void Shard upgrades, character/stage unlocks, achievements, and lifetime statistics.

## Prerequisites
- **Godot 4.4+** (developed & verified with Godot 4.7.2)
- **Rust & Cargo** (`rustc 1.97+`)
- **Git**

## Build & Run
```powershell
# 1. Build & test Rust GDExtension + SVG validator
cd rust/game_core
cargo test
cargo build --release

cd ../../tools/svg_validator
cargo test
cargo run --release -- --root ../..

# 2. Launch VOIDFALL in Godot
cd ../..
godot --path .
```
