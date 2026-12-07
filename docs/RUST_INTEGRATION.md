# VOIDFALL — Rust & GDExtension Integration

## 1. Crate Layout
- `rust/game_core/` — Compiled as `cdylib` + `rlib`, integrated into Godot 4 via `godot-rust` (`gdext`).
- `rust/game_core/voidfall.gdextension` — Registers the compiled shared library (`game_core.dll` on Windows, `libgame_core.so` on Linux) with `entry_symbol = "gdext_rust_init"` and `compatibility_minimum = "4.2"`.

## 2. Pure-Rust Simulation Modules
All simulation math lives in pure-Rust modules without Godot runtime dependencies so `cargo test` runs standalone:
- `spatial.rs`: Uniform 2D `SpatialGrid` for fast radius & nearest-neighbor queries.
- `ai.rs`: Batched enemy seeking, ranged/flanker/boss steering, soft separation, and arena bounds.
- `projectiles.rs`: Batched projectile stepping, homing, lifetime expiry, pierce tracking, and spatial hit detection.
- `combat.rs`: Crit rolls, armor mitigation, and front-shielded damage reduction.
- `spawning.rs`: Wave director (`evaluate_wave`) with escalating spawn rates, elite chances, and boss triggers (`180s`, `360s`, `600s`).
- `procedural.rs`: Seeded deterministic arena generator for `forgotten_forest`, `ancient_ruins`, and `volcanic_wasteland`.

## 3. GDScript Bridge (`SimBridge`)
`scripts/systems/sim_bridge.gd` instantiates `VoidfallSim` via `ClassDB.instantiate("VoidfallSim")` when the GDExtension is loaded, and provides a deterministic GDScript fallback if the extension has not been compiled yet.
