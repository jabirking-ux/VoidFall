# VOIDFALL — System Architecture

## 1. Overview
VOIDFALL is a 2D top-down survival action roguelike built on **Godot 4.7.2** (GDScript) and **Rust** (`godot-rust` / `gdext` GDExtension).

- **Internal Resolution**: `480 × 270` (16:9), nearest-neighbor texture filtering (`default_texture_filter = 0`), `viewport` stretch mode with `keep` aspect ratio.
- **Separation of Concerns**:
  - **Godot / GDScript** handles scene lifecycle, rendering (`Sprite2D`, `AnimatedSprite2D`, `MultiMeshInstance2D` / pooled nodes), input, camera, audio, UI, menus, save persistence, and high-level run orchestration.
  - **Rust (`rust/game_core`)** handles performance-critical simulation: spatial hash grid (`SpatialGrid`), batched enemy steering & separation, batched projectile movement & hit detection, damage & status math, wave director evaluation, and deterministic procedural arena generation.

## 2. Autoload Singletons (`project.godot`)
1. `GameState` (`scripts/core/game_state.gd`) — Current run state, selected character, selected stage, difficulty, pause/game-over state, global signals.
2. `DataRegistry` (`scripts/core/data_registry.gd`) — Loads & indexes `data/**/*.json` (characters, weapons, upgrades, enemies, stages) into fast dictionaries.
3. `SaveManager` (`scripts/managers/save_manager.gd`) — Versioned JSON save/load (`user://voidfall_save.json`), backup recovery, permanent upgrades, unlocks, settings, stats, achievements.
4. `AudioManager` (`scripts/managers/audio_manager.gd`) — Procedural & sample-based SFX/music playback with polyphony limits and volume buses (`Master`, `Music`, `SFX`, `UI`).
5. `SceneRouter` (`scripts/core/scene_router.gd`) — Clean scene transitions with fade overlay.

## 3. Rust GDExtension Contract (`VoidfallSim`)
Crate: `rust/game_core` (`cdylib`), loaded via `rust/game_core/voidfall.gdextension`.
Exposed Godot class: `VoidfallSim` (extends `RefCounted` or `Node`).

### Methods on `VoidfallSim`:
- `reset(arena_width: float, arena_height: float, cell_size: float) -> void`
- `spawn_enemy(id: int, x: float, y: float, speed: float, radius: float, hp: float, armor: float, ai_type: int) -> void`
- `remove_enemy(id: int) -> void`
- `set_enemy_ai_state(id: int, ai_type: int, speed: float) -> void`
- `step_enemies(delta: float, player_x: float, player_y: float) -> PackedFloat32Array`
  - Returns flat stride-4 array `[id, x, y, facing_x, ...]` for all active enemies after separation steering and arena clamping.
- `query_nearest_enemy(x: float, y: float, max_radius: float) -> int`
  - Returns enemy `id` or `-1` if none in range.
- `query_enemies_in_radius(x: float, y: float, radius: float) -> PackedInt32Array`
- `spawn_projectile(id: int, x: float, y: float, vx: float, vy: float, radius: float, damage: float, pierce: int, lifetime: float, homing_strength: float) -> void`
- `step_projectiles(delta: float) -> Dictionary`
  - Returns `{ "positions": PackedFloat32Array [id, x, y, ...], "hits": PackedInt32Array [proj_id, enemy_id, ...], "expired": PackedInt32Array [proj_id, ...] }`.
- `compute_damage(base_damage: float, crit_chance: float, crit_mult: float, target_armor: float, is_shielded: bool, hit_from_front: bool) -> Dictionary`
  - Returns `{ "damage": float, "is_crit": bool }`.
- `generate_arena(seed: int, biome_id: String, width_tiles: int, height_tiles: int) -> Dictionary`
  - Returns `{ "tiles": PackedInt32Array, "obstacles": Array[Dictionary], "hazards": Array[Dictionary], "decorations": Array[Dictionary], "spawn_points": PackedVector2Array }`.
- `evaluate_wave(elapsed_sec: float, active_enemies: int, max_enemies: int) -> Dictionary`
  - Returns `{ "spawn_count": int, "elite_chance": float, "hp_mult": float, "speed_mult": float, "boss_trigger": String }`.

## 4. Directory Layout
- `scenes/main/` — `boot.tscn`, `main_menu.tscn`, `arena_run.tscn`
- `scenes/player/` — `player.tscn`
- `scenes/enemies/` — `enemy_base.tscn`, `boss_base.tscn`
- `scenes/weapons/` — `projectile_base.tscn`, `melee_slash.tscn`, `aoe_zone.tscn`
- `scenes/ui/` — `hud.tscn`, `upgrade_modal.tscn`, `pause_menu.tscn`, `character_select.tscn`, `settings_menu.tscn`, `progression_menu.tscn`, `results_screen.tscn`
- `scripts/` — Organized by domain (`core/`, `player/`, `combat/`, `enemies/`, `progression/`, `systems/`, `managers/`, `ui/`).
- `assets/svg/` — Authoritative handcrafted SVG sources.
- `tools/svg_validator/` — Rust CLI tool for SVG validation & `assets/asset_manifest.json` generation.
