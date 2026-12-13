pub mod ai;
pub mod combat;
pub mod procedural;
pub mod projectiles;
pub mod spatial;
pub mod spawning;

use std::collections::HashMap;

use godot::classes::{IRefCounted, RefCounted};
use godot::prelude::*;

use ai::EnemyState;
use procedural::ArenaProp;
use projectiles::{ProjectileState, ProjectileStepResult};
use spatial::SpatialGrid;

struct VoidfallExtension;

#[gdextension]
unsafe impl ExtensionLibrary for VoidfallExtension {}

/// High-performance simulation core exposed to Godot 4 via GDExtension.
#[derive(GodotClass)]
#[class(base=RefCounted)]
pub struct VoidfallSim {
    base: Base<RefCounted>,
    arena_width: f32,
    arena_height: f32,
    grid: SpatialGrid,
    enemies: Vec<EnemyState>,
    enemy_index: HashMap<i32, usize>,
    max_enemy_radius: f32,
    projectiles: Vec<ProjectileState>,
    enemy_out_scratch: Vec<f32>,
    enemy_next_pos_scratch: Vec<(f32, f32, f32)>,
    proj_result_scratch: ProjectileStepResult,
    proj_expired_scratch: Vec<usize>,
    triggered_bosses: [bool; 3],
    rng_state: u64,
}

#[godot_api]
impl IRefCounted for VoidfallSim {
    fn init(base: Base<RefCounted>) -> Self {
        Self {
            base,
            arena_width: 1920.0,
            arena_height: 1080.0,
            grid: SpatialGrid::new(32.0),
            enemies: Vec::with_capacity(512),
            enemy_index: HashMap::with_capacity(512),
            max_enemy_radius: 24.0,
            projectiles: Vec::with_capacity(1024),
            enemy_out_scratch: Vec::with_capacity(512 * 4),
            enemy_next_pos_scratch: Vec::with_capacity(512),
            proj_result_scratch: ProjectileStepResult::default(),
            proj_expired_scratch: Vec::with_capacity(128),
            triggered_bosses: [false; 3],
            rng_state: 0x564f_4944_4641_4c4c,
        }
    }
}

#[godot_api]
impl VoidfallSim {
    /// Resets the simulation state for a new run.
    #[func]
    pub fn reset(&mut self, arena_width: f32, arena_height: f32, cell_size: f32) {
        self.arena_width = arena_width.max(64.0);
        self.arena_height = arena_height.max(64.0);
        self.grid = SpatialGrid::new(cell_size);
        self.enemies.clear();
        self.enemy_index.clear();
        self.max_enemy_radius = 24.0;
        self.projectiles.clear();
        self.triggered_bosses = [false; 3];
    }

    /// Spawns or updates an enemy in the simulation.
    #[func]
    #[allow(clippy::too_many_arguments)]
    pub fn spawn_enemy(
        &mut self,
        id: i32,
        x: f32,
        y: f32,
        speed: f32,
        radius: f32,
        hp: f32,
        armor: f32,
        ai_type: i32,
    ) {
        let clamped_r = radius.max(1.0);
        if clamped_r > self.max_enemy_radius {
            self.max_enemy_radius = clamped_r;
        }
        let state = EnemyState::new(id, x, y, speed, clamped_r, hp, armor, ai_type);
        if let Some(&idx) = self.enemy_index.get(&id) {
            self.enemies[idx] = state;
        } else {
            let idx = self.enemies.len();
            self.enemies.push(state);
            self.enemy_index.insert(id, idx);
        }
        self.grid.insert(id, x, y, clamped_r);
    }

    /// Removes an enemy by ID using swap-remove.
    #[func]
    pub fn remove_enemy(&mut self, id: i32) {
        if let Some(idx) = self.enemy_index.remove(&id) {
            let last_idx = self.enemies.len() - 1;
            self.enemies.swap_remove(idx);
            if idx != last_idx {
                let moved_id = self.enemies[idx].id;
                self.enemy_index.insert(moved_id, idx);
            }
        }
    }

    /// Updates an active enemy's AI type and movement speed.
    #[func]
    pub fn set_enemy_ai_state(&mut self, id: i32, ai_type: i32, speed: f32) {
        if let Some(&idx) = self.enemy_index.get(&id) {
            self.enemies[idx].ai_type = ai_type;
            self.enemies[idx].speed = speed;
        }
    }

    /// Steps all active enemies and returns flat stride-4 `[id, x, y, facing_x, ...]`.
    #[func]
    pub fn step_enemies(&mut self, delta: f32, player_x: f32, player_y: f32) -> PackedFloat32Array {
        ai::step_enemies_into(
            &mut self.enemies,
            &mut self.grid,
            delta,
            player_x,
            player_y,
            self.arena_width,
            self.arena_height,
            &mut self.enemy_out_scratch,
            &mut self.enemy_next_pos_scratch,
        );
        PackedFloat32Array::from(self.enemy_out_scratch.as_slice())
    }

    /// Returns the nearest enemy ID within `max_radius` of `(x, y)`, or `-1`.
    #[func]
    pub fn query_nearest_enemy(&self, x: f32, y: f32, max_radius: f32) -> i32 {
        self.grid.query_nearest(x, y, max_radius).unwrap_or(-1)
    }

    /// Returns all enemy IDs within `radius` of `(x, y)`.
    #[func]
    pub fn query_enemies_in_radius(&self, x: f32, y: f32, radius: f32) -> PackedInt32Array {
        let ids = self.grid.query_radius(x, y, radius);
        PackedInt32Array::from(ids.as_slice())
    }

    /// Spawns a projectile into the batched projectile simulation.
    #[func]
    #[allow(clippy::too_many_arguments)]
    pub fn spawn_projectile(
        &mut self,
        id: i32,
        x: f32,
        y: f32,
        vx: f32,
        vy: f32,
        radius: f32,
        damage: f32,
        pierce: i32,
        lifetime: f32,
        homing_strength: f32,
    ) {
        self.projectiles.push(ProjectileState::new(
            id,
            x,
            y,
            vx,
            vy,
            radius,
            damage,
            pierce,
            lifetime,
            homing_strength,
        ));
    }

    /// Steps all projectiles and returns `{ "positions": PackedFloat32Array, "hits": PackedInt32Array, "expired": PackedInt32Array }`.
    #[func]
    pub fn step_projectiles(&mut self, delta: f32) -> VarDictionary {
        projectiles::step_projectiles_into(
            &mut self.projectiles,
            &self.grid,
            delta,
            self.max_enemy_radius,
            &mut self.proj_result_scratch,
            &mut self.proj_expired_scratch,
        );
        let mut dict = VarDictionary::new();
        dict.set(
            "positions",
            &PackedFloat32Array::from(self.proj_result_scratch.positions.as_slice()),
        );
        dict.set(
            "hits",
            &PackedInt32Array::from(self.proj_result_scratch.hits.as_slice()),
        );
        dict.set(
            "expired",
            &PackedInt32Array::from(self.proj_result_scratch.expired.as_slice()),
        );
        dict
    }

    /// Computes damage with crit roll, shielded front-hit reduction, and armor mitigation.
    #[func]
    pub fn compute_damage(
        &mut self,
        base_damage: f32,
        crit_chance: f32,
        crit_mult: f32,
        target_armor: f32,
        is_shielded: bool,
        hit_from_front: bool,
    ) -> VarDictionary {
        let roll = self.next_unit_f32();
        let res = combat::compute_damage(
            base_damage,
            crit_chance,
            crit_mult,
            target_armor,
            is_shielded,
            hit_from_front,
            roll,
        );
        let mut dict = VarDictionary::new();
        dict.set("damage", res.damage);
        dict.set("is_crit", res.is_crit);
        dict
    }

    /// Generates a deterministic arena layout for `seed`, `biome_id`, `width_tiles`, and `height_tiles`.
    #[func]
    pub fn generate_arena(
        &self,
        seed: i64,
        biome_id: GString,
        width_tiles: i32,
        height_tiles: i32,
    ) -> VarDictionary {
        let biome = biome_id.to_string();
        let data = procedural::generate_arena(seed as u64, &biome, width_tiles, height_tiles);

        let mut dict = VarDictionary::new();
        dict.set("tiles", &PackedInt32Array::from(data.tiles.as_slice()));
        dict.set("obstacles", &props_to_godot_array(&data.obstacles));
        dict.set("hazards", &props_to_godot_array(&data.hazards));
        dict.set("decorations", &props_to_godot_array(&data.decorations));

        let spawns: Vec<Vector2> = data
            .spawn_points
            .iter()
            .map(|&(x, y)| Vector2::new(x, y))
            .collect();
        dict.set("spawn_points", &PackedVector2Array::from(spawns.as_slice()));
        dict
    }

    /// Evaluates wave pacing, enemy scaling, elite probability, and boss triggers.
    #[func]
    pub fn evaluate_wave(
        &mut self,
        elapsed_sec: f32,
        active_enemies: i32,
        max_enemies: i32,
    ) -> VarDictionary {
        let eval = spawning::evaluate_wave(
            elapsed_sec,
            active_enemies,
            max_enemies,
            &mut self.triggered_bosses,
        );
        let mut dict = VarDictionary::new();
        dict.set("spawn_count", eval.spawn_count);
        dict.set("elite_chance", eval.elite_chance);
        dict.set("hp_mult", eval.hp_mult);
        dict.set("speed_mult", eval.speed_mult);
        dict.set("boss_trigger", &eval.boss_trigger.to_godot());
        dict
    }

    #[inline]
    fn next_unit_f32(&mut self) -> f32 {
        self.rng_state = self.rng_state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.rng_state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^= z >> 31;
        ((z >> 40) as f32) / ((1u64 << 24) as f32)
    }

    #[func]
    fn compute_majin_ring_positions(
        &self,
        center_x: f32,
        center_y: f32,
        count: i32,
        radius: f32,
        angle_offset: f32,
        arena_size: f32,
    ) -> PackedFloat32Array {
        let mut out = PackedFloat32Array::new();
        let n = count.max(1) as usize;
        let max_coord = (arena_size - 32.0).max(32.0);
        for i in 0..n {
            let ang = angle_offset + std::f32::consts::TAU * (i as f32) / (n as f32);
            let px = (center_x + ang.cos() * radius).clamp(32.0, max_coord);
            let py = (center_y + ang.sin() * radius).clamp(32.0, max_coord);
            out.push(px);
            out.push(py);
        }
        out
    }

    #[func]
    fn compute_boss_phase_mult(&self, hp: f32, max_hp: f32) -> f32 {
        if max_hp <= 0.0 {
            return 1.0;
        }
        let ratio = hp / max_hp;
        if ratio <= 0.25 {
            1.35
        } else if ratio <= 0.50 {
            1.18
        } else {
            1.0
        }
    }

    #[func]
    fn compute_spiral_velocities(
        &self,
        count: i32,
        base_speed: f32,
        alt_speed: f32,
        angle_offset: f32,
    ) -> PackedFloat32Array {
        let mut out = PackedFloat32Array::new();
        let n = count.max(1) as usize;
        for i in 0..n {
            let ang = angle_offset + std::f32::consts::TAU * (i as f32) / (n as f32);
            let spd = if i % 2 == 0 { base_speed } else { alt_speed };
            out.push(ang.cos() * spd);
            out.push(ang.sin() * spd);
        }
        out
    }

    #[func]
    fn compute_xp_for_level(&self, level: i32) -> i32 {
        let lv = level.max(1) as f32;
        (10.0 + lv * 6.0 + lv * lv * 1.4).round() as i32
    }

    #[func]
    fn compute_crit_damage(
        &mut self,
        raw_damage: f32,
        armor: f32,
        crit_chance: f32,
        crit_mult: f32,
    ) -> PackedFloat32Array {
        let mut out = PackedFloat32Array::new();
        let is_crit = self.next_unit_f32() < crit_chance;
        let dmg = (raw_damage - armor).max(1.0) * if is_crit { crit_mult } else { 1.0 };
        out.push(dmg);
        out.push(if is_crit { 1.0 } else { 0.0 });
        out
    }
}

fn props_to_godot_array(props: &[ArenaProp]) -> Array<VarDictionary> {
    let mut arr = Array::new();
    for p in props {
        let mut d = VarDictionary::new();
        d.set("id", &p.id.to_godot());
        d.set("x", p.x);
        d.set("y", p.y);
        d.set("radius", p.radius);
        arr.push(&d);
    }
    arr
}

#[cfg(test)]
mod stress_tests {
    use super::*;

    #[test]
    fn stress_500_enemies_and_1000_projectiles() {
        let mut grid = SpatialGrid::new(32.0);
        let mut enemies = Vec::with_capacity(500);
        for i in 0..500 {
            let x = ((i * 37) % 1800) as f32 + 50.0;
            let y = ((i * 53) % 1000) as f32 + 40.0;
            enemies.push(EnemyState::new(i + 1, x, y, 55.0, 8.0, 40.0, 1.0, i % 6));
        }

        let mut projs = Vec::with_capacity(1000);
        for i in 0..1000 {
            let angle = (i as f32) * 0.00628;
            projs.push(ProjectileState::new(
                i + 1,
                960.0,
                540.0,
                angle.cos() * 220.0,
                angle.sin() * 220.0,
                4.0,
                15.0,
                2,
                3.0,
                3.0,
            ));
        }

        for frame in 0..10 {
            let enemy_out = ai::step_enemies(&mut enemies, &mut grid, 1.0 / 60.0, 960.0, 540.0, 1920.0, 1080.0);
            assert_eq!(enemy_out.len(), 500 * 4);
            let proj_out = projectiles::step_projectiles(&mut projs, &grid, 1.0 / 60.0, 8.0);
            assert!(proj_out.positions.len() % 3 == 0, "Frame {frame} stride mismatch");
        }
    }
}
