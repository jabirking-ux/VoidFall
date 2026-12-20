use crate::data::{GameData, strip_res_prefix};
use crate::save::{EquippedPassiveSummary, EquippedWeaponSummary, RunSummary, SaveData};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use std::collections::{HashMap, HashSet};
use std::f32::consts::{PI, TAU};

pub const ARENA_WIDTH: f32 = 1600.0;
pub const ARENA_HEIGHT: f32 = 1600.0;
pub const TILE_SIZE: f32 = 16.0;
pub const TILES_X: usize = 100;
pub const TILES_Y: usize = 100;

pub const MAX_ENEMIES: usize = 150;
pub const MAX_ENEMY_PROJECTILES: usize = 120;
pub const MAX_PICKUPS: usize = 320;
pub const MAX_WEAPONS: usize = 6;
pub const MAX_PASSIVES: usize = 6;
pub const MAX_DAMAGE_NUMBERS: usize = 48;

// ============================================================================
// Deterministic Arena Generation & Spatial Grid
// ============================================================================

#[derive(Debug, Clone, PartialEq)]
pub struct ArenaProp {
    pub id: String,
    pub x: f32,
    pub y: f32,
    pub radius: f32,
    pub dps: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArenaLayout {
    pub tiles: Vec<i32>,
    pub obstacles: Vec<ArenaProp>,
    pub hazards: Vec<ArenaProp>,
    pub decorations: Vec<ArenaProp>,
    pub spawn_points: Vec<(f32, f32)>,
}

struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn next_f32(&mut self) -> f32 {
        ((self.next_u64() >> 40) as f32) / ((1u64 << 24) as f32)
    }
}

fn fnv1a_hash(s: &str) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for &b in s.as_bytes() {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

struct BiomeSpec {
    base_tile: i32,
    obstacle_id: &'static str,
    hazard_id: &'static str,
    deco_ids: [&'static str; 2],
}

fn biome_spec(stage_id: &str) -> BiomeSpec {
    match stage_id {
        "ancient_ruins" => BiomeSpec {
            base_tile: 10,
            obstacle_id: "ruins_pillar",
            hazard_id: "void_rift_hazard",
            deco_ids: ["ruins_slab", "ruins_rubble"],
        },
        "volcanic_wasteland" => BiomeSpec {
            base_tile: 20,
            obstacle_id: "volcanic_crag",
            hazard_id: "magma_vent",
            deco_ids: ["ash_mound", "ember_shard"],
        },
        "frozen_ruins" => BiomeSpec {
            base_tile: 30,
            obstacle_id: "frozen_obelisk",
            hazard_id: "frost_geyser",
            deco_ids: ["snow_drift", "frozen_pillar_shard"],
        },
        "corrupted_temple" => BiomeSpec {
            base_tile: 40,
            obstacle_id: "temple_statue",
            hazard_id: "blood_altar_hazard",
            deco_ids: ["temple_brazier", "eldritch_rune"],
        },
        "the_kingdom" | "kingdom" => BiomeSpec {
            base_tile: 50,
            obstacle_id: "temple_statue",
            hazard_id: "void_rift_hazard",
            deco_ids: ["royal_banner", "marble_cobble"],
        },
        "endless_majin" | "origin_x" => BiomeSpec {
            base_tile: 60,
            obstacle_id: "majin_pillar",
            hazard_id: "majin_rift_hazard",
            deco_ids: ["ruins_slab", "eldritch_rune"],
        },
        _ => BiomeSpec {
            base_tile: 0,
            obstacle_id: "forest_tree",
            hazard_id: "void_bramble",
            deco_ids: ["forest_fern", "moss_stone"],
        },
    }
}

/// Generates a deterministic 1600x1600 arena layout for `seed`, `stage_id`, and tile dimensions.
pub fn generate_arena(seed: u64, stage_id: &str, width_tiles: usize, height_tiles: usize) -> ArenaLayout {
    let w = width_tiles.max(4);
    let h = height_tiles.max(4);
    let spec = biome_spec(stage_id);
    let mut rng = SplitMix64::new(seed ^ fnv1a_hash(stage_id));

    let mut tiles = Vec::with_capacity(w * h);
    for _ in 0..(w * h) {
        let roll = rng.next_f32();
        let variant = if roll < 0.72 {
            0
        } else if roll < 0.88 {
            1
        } else if roll < 0.96 {
            2
        } else {
            3
        };
        tiles.push(spec.base_tile + variant);
    }

    let world_w = (w as f32) * TILE_SIZE;
    let world_h = (h as f32) * TILE_SIZE;
    let center_x = world_w * 0.5;
    let center_y = world_h * 0.5;
    let safe_radius_sq = 64.0 * 64.0;

    let area_tiles = (w * h) as f32;
    let obstacle_target = ((area_tiles * 0.012).round() as usize).clamp(4, 48);
    let hazard_target = ((area_tiles * 0.008).round() as usize).clamp(2, 32);
    let deco_target = ((area_tiles * 0.025).round() as usize).clamp(8, 96);

    let mut obstacles = Vec::with_capacity(obstacle_target);
    let mut hazards = Vec::with_capacity(hazard_target);
    let mut decorations = Vec::with_capacity(deco_target);

    let margin = TILE_SIZE * 2.0;

    let mut attempts = 0;
    while obstacles.len() < obstacle_target && attempts < obstacle_target * 6 {
        attempts += 1;
        let x = margin + rng.next_f32() * (world_w - 2.0 * margin).max(1.0);
        let y = margin + rng.next_f32() * (world_h - 2.0 * margin).max(1.0);
        let dx = x - center_x;
        let dy = y - center_y;
        if dx * dx + dy * dy < safe_radius_sq {
            continue;
        }
        let overlaps = obstacles.iter().any(|o: &ArenaProp| {
            let ox = o.x - x;
            let oy = o.y - y;
            ox * ox + oy * oy < 44.0 * 44.0
        });
        if overlaps {
            continue;
        }
        obstacles.push(ArenaProp {
            id: spec.obstacle_id.to_string(),
            x,
            y,
            radius: 14.0,
            dps: 0.0,
        });
    }

    attempts = 0;
    while hazards.len() < hazard_target && attempts < hazard_target * 6 {
        attempts += 1;
        let x = margin + rng.next_f32() * (world_w - 2.0 * margin).max(1.0);
        let y = margin + rng.next_f32() * (world_h - 2.0 * margin).max(1.0);
        let dx = x - center_x;
        let dy = y - center_y;
        if dx * dx + dy * dy < safe_radius_sq {
            continue;
        }
        let near_obstacle = obstacles.iter().any(|o| {
            let ox = o.x - x;
            let oy = o.y - y;
            ox * ox + oy * oy < 30.0 * 30.0
        });
        if near_obstacle {
            continue;
        }
        hazards.push(ArenaProp {
            id: spec.hazard_id.to_string(),
            x,
            y,
            radius: 10.0,
            dps: 6.0,
        });
    }

    for i in 0..deco_target {
        let x = TILE_SIZE + rng.next_f32() * (world_w - 2.0 * TILE_SIZE).max(1.0);
        let y = TILE_SIZE + rng.next_f32() * (world_h - 2.0 * TILE_SIZE).max(1.0);
        decorations.push(ArenaProp {
            id: spec.deco_ids[i % spec.deco_ids.len()].to_string(),
            x,
            y,
            radius: 6.0,
            dps: 0.0,
        });
    }

    let mut spawn_points = Vec::new();
    let inset = TILE_SIZE;
    let step_x = ((world_w - 2.0 * inset) / 6.0).max(TILE_SIZE);
    let step_y = ((world_h - 2.0 * inset) / 4.0).max(TILE_SIZE);

    let mut sx = inset;
    while sx <= world_w - inset + 0.5 {
        spawn_points.push((sx, inset));
        spawn_points.push((sx, world_h - inset));
        sx += step_x;
    }
    let mut sy = inset + step_y;
    while sy < world_h - inset - 0.5 {
        spawn_points.push((inset, sy));
        spawn_points.push((world_w - inset, sy));
        sy += step_y;
    }

    ArenaLayout {
        tiles,
        obstacles,
        hazards,
        decorations,
        spawn_points,
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpatialEntry {
    pub id: i32,
    pub x: f32,
    pub y: f32,
    pub radius: f32,
}

#[derive(Debug, Clone)]
pub struct SpatialGrid {
    inv_cell_size: f32,
    entries: Vec<SpatialEntry>,
    buckets: HashMap<(i32, i32), Vec<usize>>,
}

impl SpatialGrid {
    pub fn new(cell_size: f32) -> Self {
        let clamped = cell_size.max(1.0);
        Self {
            inv_cell_size: 1.0 / clamped,
            entries: Vec::with_capacity(256),
            buckets: HashMap::with_capacity(256),
        }
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        for bucket in self.buckets.values_mut() {
            bucket.clear();
        }
    }

    pub fn insert(&mut self, id: i32, x: f32, y: f32, radius: f32) {
        let idx = self.entries.len();
        self.entries.push(SpatialEntry { id, x, y, radius });
        let cell = self.cell_coords(x, y);
        self.buckets.entry(cell).or_default().push(idx);
    }

    pub fn query_radius(&self, x: f32, y: f32, radius: f32) -> Vec<i32> {
        if radius < 0.0 {
            return Vec::new();
        }
        let r_sq = radius * radius;
        let (min_cx, min_cy) = self.cell_coords(x - radius, y - radius);
        let (max_cx, max_cy) = self.cell_coords(x + radius, y + radius);
        let mut out = Vec::new();
        for cy in min_cy..=max_cy {
            for cx in min_cx..=max_cx {
                if let Some(indices) = self.buckets.get(&(cx, cy)) {
                    for &idx in indices {
                        let e = self.entries[idx];
                        let dx = e.x - x;
                        let dy = e.y - y;
                        if dx * dx + dy * dy <= r_sq {
                            out.push(e.id);
                        }
                    }
                }
            }
        }
        out
    }

    pub fn query_entries_in_radius(&self, x: f32, y: f32, radius: f32) -> Vec<SpatialEntry> {
        if radius < 0.0 {
            return Vec::new();
        }
        let r_sq = radius * radius;
        let (min_cx, min_cy) = self.cell_coords(x - radius, y - radius);
        let (max_cx, max_cy) = self.cell_coords(x + radius, y + radius);
        let mut out = Vec::new();
        for cy in min_cy..=max_cy {
            for cx in min_cx..=max_cx {
                if let Some(indices) = self.buckets.get(&(cx, cy)) {
                    for &idx in indices {
                        let e = self.entries[idx];
                        let dx = e.x - x;
                        let dy = e.y - y;
                        if dx * dx + dy * dy <= r_sq {
                            out.push(e);
                        }
                    }
                }
            }
        }
        out
    }

    pub fn query_circle_entries(
        &self,
        x: f32,
        y: f32,
        radius: f32,
        max_entity_radius: f32,
    ) -> Vec<SpatialEntry> {
        if radius < 0.0 {
            return Vec::new();
        }
        let search_r = radius + max_entity_radius.max(0.0);
        let (min_cx, min_cy) = self.cell_coords(x - search_r, y - search_r);
        let (max_cx, max_cy) = self.cell_coords(x + search_r, y + search_r);
        let mut out = Vec::new();
        for cy in min_cy..=max_cy {
            for cx in min_cx..=max_cx {
                if let Some(indices) = self.buckets.get(&(cx, cy)) {
                    for &idx in indices {
                        let e = self.entries[idx];
                        let combined = radius + e.radius.max(0.0);
                        let dx = e.x - x;
                        let dy = e.y - y;
                        if dx * dx + dy * dy <= combined * combined {
                            out.push(e);
                        }
                    }
                }
            }
        }
        out
    }

    pub fn query_nearest(&self, x: f32, y: f32, max_radius: f32) -> Option<i32> {
        if max_radius < 0.0 || self.entries.is_empty() {
            return None;
        }
        let (min_cx, min_cy) = self.cell_coords(x - max_radius, y - max_radius);
        let (max_cx, max_cy) = self.cell_coords(x + max_radius, y + max_radius);
        let mut best_id = None;
        let mut best_d2 = max_radius * max_radius;
        for cy in min_cy..=max_cy {
            for cx in min_cx..=max_cx {
                if let Some(indices) = self.buckets.get(&(cx, cy)) {
                    for &idx in indices {
                        let e = self.entries[idx];
                        let dx = e.x - x;
                        let dy = e.y - y;
                        let d2 = dx * dx + dy * dy;
                        if d2 <= best_d2 {
                            best_d2 = d2;
                            best_id = Some(e.id);
                        }
                    }
                }
            }
        }
        best_id
    }

    #[inline]
    fn cell_coords(&self, x: f32, y: f32) -> (i32, i32) {
        (
            (x * self.inv_cell_size).floor() as i32,
            (y * self.inv_cell_size).floor() as i32,
        )
    }
}

// ============================================================================
// Input, Events, VFX & Upgrade Structs
// ============================================================================

#[derive(Debug, Clone, Copy, Default)]
pub struct PlayerInput {
    pub move_x: f32,
    pub move_y: f32,
    pub activate_ability: bool,
}

#[derive(Debug, Clone)]
pub enum SimEvent {
    PlaySfx(&'static str),
    ScreenShake { intensity: f32, duration: f32 },
    Hitstop { duration: f32 },
    LevelUp { new_level: i32 },
    BossSpawned { boss_id: String, boss_name: String, max_hp: f32 },
    BossMessage(String),
    BossDefeated { boss_id: String, boss_name: String },
    MajinQuoteSvg(String),
    PlayerBanned,
    AchievementUnlocked(String),
    RunEnded { victory: bool, summary: RunSummary },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpgradeKind {
    Evolution,
    Weapon,
    Passive,
    Heal,
}

#[derive(Debug, Clone)]
pub struct UpgradeChoice {
    pub kind: UpgradeKind,
    pub id: String,
    pub name: String,
    pub description: String,
    pub icon: String,
    pub level: i32,
    pub max_level: i32,
    pub rarity: String,
}

#[derive(Debug, Clone)]
pub struct VfxRing {
    pub x: f32,
    pub y: f32,
    pub radius: f32,
    pub max_radius: f32,
    pub color: [u8; 4],
    pub life: f32,
    pub max_life: f32,
}

#[derive(Debug, Clone)]
pub struct VfxSlash {
    pub x: f32,
    pub y: f32,
    pub angle: f32,
    pub radius: f32,
    pub life: f32,
    pub max_life: f32,
    pub evolved: bool,
}

#[derive(Debug, Clone)]
pub struct VfxChain {
    pub points: Vec<(f32, f32)>,
    pub color: [u8; 4],
    pub life: f32,
    pub max_life: f32,
}

#[derive(Debug, Clone)]
pub struct VfxSpriteBurst {
    pub sprite_path: String,
    pub x: f32,
    pub y: f32,
    pub rotation: f32,
    pub start_scale: f32,
    pub end_scale: f32,
    pub color: [u8; 4],
    pub life: f32,
    pub max_life: f32,
}

#[derive(Debug, Clone)]
pub struct AoeZone {
    pub x: f32,
    pub y: f32,
    pub radius: f32,
    pub dps_tick: f32,
    pub tick_timer: f32,
    pub life: f32,
    pub evolved: bool,
}

#[derive(Debug, Clone)]
pub struct TurretState {
    pub x: f32,
    pub y: f32,
    pub fire_timer: f32,
    pub life: f32,
    pub damage: f32,
    pub range: f32,
}

#[derive(Debug, Clone)]
pub struct OrbitalBlade {
    pub weapon_id: String,
    pub x: f32,
    pub y: f32,
    pub rotation: f32,
}

#[derive(Debug, Clone)]
pub struct DamageNumber {
    pub x: f32,
    pub y: f32,
    pub vy: f32,
    pub vx: f32,
    pub amount: i32,
    pub is_crit: bool,
    pub life: f32,
    pub max_life: f32,
}

// ============================================================================
// Player & Weapons
// ============================================================================

#[derive(Debug, Clone)]
pub struct PlayerState {
    pub character_id: String,
    pub ability_id: String,
    pub ability_cd_total: f32,
    pub ability_cd_remaining: f32,

    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub facing_x: f32,
    pub facing_y: f32,
    pub flip_h: bool,
    pub is_moving: bool,
    pub anim_timer: f32,
    pub anim_frame: usize,

    pub max_hp: f32,
    pub current_hp: f32,
    pub move_speed: f32,
    pub armor: f32,
    pub might: f32,
    pub area: f32,
    pub cooldown_mult: f32,
    pub duration_mult: f32,
    pub pickup_radius: f32,
    pub crit_chance: f32,
    pub vampiric_level: i32,

    pub invuln_timer: f32,
    pub hit_flash_timer: f32,
    pub dash_timer: f32,
    pub dash_dir_x: f32,
    pub dash_dir_y: f32,
    pub dash_wake_timer: f32,
    pub ward_timer: f32,
    pub regen_timer: f32,
    pub god_mode: bool,

    pub base_kill_heal_counter: i32,
    pub vampiric_kill_counter: i32,
}

impl Default for PlayerState {
    fn default() -> Self {
        Self {
            character_id: "vael".to_string(),
            ability_id: "phase_dash".to_string(),
            ability_cd_total: 3.5,
            ability_cd_remaining: 0.0,
            x: ARENA_WIDTH * 0.5,
            y: ARENA_HEIGHT * 0.5,
            vx: 0.0,
            vy: 0.0,
            facing_x: 1.0,
            facing_y: 0.0,
            flip_h: false,
            is_moving: false,
            anim_timer: 0.0,
            anim_frame: 0,
            max_hp: 120.0,
            current_hp: 120.0,
            move_speed: 108.0,
            armor: 1.0,
            might: 1.2,
            area: 1.0,
            cooldown_mult: 0.95,
            duration_mult: 1.0,
            pickup_radius: 38.0,
            crit_chance: 0.10,
            vampiric_level: 0,
            invuln_timer: 0.0,
            hit_flash_timer: 0.0,
            dash_timer: 0.0,
            dash_dir_x: 1.0,
            dash_dir_y: 0.0,
            dash_wake_timer: 0.0,
            ward_timer: 0.0,
            regen_timer: 0.0,
            god_mode: false,
            base_kill_heal_counter: 0,
            vampiric_kill_counter: 0,
        }
    }
}

impl PlayerState {
    pub fn recalculate_stats(
        &mut self,
        data: &GameData,
        save: &SaveData,
        passives: &HashMap<String, i32>,
        is_majin_stage: bool,
        is_hacker_fight: bool,
        reset_hp: bool,
    ) {
        let old_max = self.max_hp;
        let Some(cfg) = data.characters.get(&self.character_id) else {
            return;
        };
        let stats = &cfg.stats;

        let iron_lvl = *passives.get("iron_core").unwrap_or(&0) as f32;
        let swift_lvl = *passives.get("swift_boots").unwrap_or(&0) as f32;
        let might_lvl = *passives.get("might_tome").unwrap_or(&0) as f32;
        let lens_lvl = *passives.get("arcane_lens").unwrap_or(&0) as f32;
        let vial_lvl = *passives.get("alchemist_vial").unwrap_or(&0) as f32;
        let coil_lvl = *passives.get("storm_coil").unwrap_or(&0) as f32;
        let magnet_lvl = *passives.get("magnet_core").unwrap_or(&0) as f32;
        let vamp_lvl = *passives.get("vampiric_fang").unwrap_or(&0);
        let vitality_lvl = *passives.get("vitality_heart").unwrap_or(&0) as f32;
        let exec_lvl = *passives.get("executioner_edge").unwrap_or(&0) as f32;
        let blood_tax_lvl = *passives.get("blood_tax").unwrap_or(&0) as f32;
        let glass_cannon_lvl = *passives.get("glass_cannon").unwrap_or(&0) as f32;
        let juggernaut_lvl = *passives.get("juggernaut_oath").unwrap_or(&0) as f32;

        let base_hp = stats.max_hp
            + save.get_meta_bonus("max_hp", data)
            + iron_lvl * 12.0
            + vitality_lvl * 25.0
            + juggernaut_lvl * 60.0;
        self.max_hp = base_hp.max(10.0);
        if is_hacker_fight {
            self.max_hp = 700.0;
        } else if is_majin_stage {
            self.max_hp = self.max_hp.max(600.0);
            self.might *= 1.15;
            self.move_speed *= 1.10;
        }

        if reset_hp {
            self.current_hp = self.max_hp;
        } else if self.max_hp > old_max {
            self.current_hp = (self.current_hp + (self.max_hp - old_max)).min(self.max_hp);
        } else {
            self.current_hp = self.current_hp.min(self.max_hp);
        }

        let speed_mult =
            1.0 + save.get_meta_bonus("move_speed_mult", data) + swift_lvl * 0.10;
        self.move_speed = stats.move_speed * 1.15 * speed_mult + 3.0;

        self.armor = stats.armor + save.get_meta_bonus("armor", data) + iron_lvl * 1.5;
        self.might = (stats.might
            + save.get_meta_bonus("might", data)
            + might_lvl * 0.12
            + blood_tax_lvl * 0.30
            + glass_cannon_lvl * 0.40)
            * 1.05;
        self.area = stats.area + lens_lvl * 0.12 + vial_lvl * 0.15;
        self.cooldown_mult = (stats.cooldown_mult - coil_lvl * 0.08).max(0.35);
        self.duration_mult = 1.0 + vial_lvl * 0.15;
        self.pickup_radius = stats.pickup_radius * (1.0 + magnet_lvl * 0.25);
        self.vampiric_level = vamp_lvl;
        self.crit_chance =
            (stats.crit_chance + (vamp_lvl as f32) * 0.03 + exec_lvl * 0.06).clamp(0.0, 0.85);
    }

    pub fn heal(&mut self, amount: f32) {
        if self.current_hp <= 0.0 || amount <= 0.0 {
            return;
        }
        self.current_hp = (self.current_hp + amount).min(self.max_hp);
    }
}

#[derive(Debug, Clone)]
pub struct WeaponInstance {
    pub id: String,
    pub name: String,
    pub category: String,
    pub description: String,
    pub level: i32,
    pub max_level: i32,
    pub is_evolved: bool,
    pub cooldown_timer: f32,
    pub base_damage: f32,
    pub cooldown: f32,
    pub range: f32,
    pub pierce: i32,
    pub projectiles: i32,
    pub speed: f32,
    pub homing: f32,
    pub evolution_id: String,
    pub evolution_passive: String,
    pub icon: String,
    pub orbital_angle: f32,
    pub orbital_hit_cd: HashMap<i32, f32>,
}

impl WeaponInstance {
    pub fn from_weapon(def: &crate::data::WeaponDef) -> Self {
        let cat = if def.category.is_empty() {
            "projectile".to_string()
        } else {
            def.category.clone()
        };
        Self {
            id: def.id.clone(),
            name: def.name.clone(),
            category: cat,
            description: def.description.clone(),
            level: 1,
            max_level: def.max_level.max(1),
            is_evolved: false,
            cooldown_timer: 0.0,
            base_damage: def.base_damage,
            cooldown: def.cooldown,
            range: def.range,
            pierce: def.pierce,
            projectiles: def.projectiles.max(1),
            speed: def.speed,
            homing: def.homing,
            evolution_id: def.evolution_id.clone(),
            evolution_passive: def.evolution_passive.clone(),
            icon: strip_res_prefix(&def.icon).to_string(),
            orbital_angle: 0.0,
            orbital_hit_cd: HashMap::new(),
        }
    }

    pub fn from_evolution(def: &crate::data::EvolutionDef) -> Self {
        let cat = if def.category.is_empty() {
            "projectile".to_string()
        } else {
            def.category.clone()
        };
        Self {
            id: def.id.clone(),
            name: def.name.clone(),
            category: cat,
            description: def.description.clone(),
            level: def.max_level.max(1),
            max_level: def.max_level.max(1),
            is_evolved: true,
            cooldown_timer: 0.0,
            base_damage: def.base_damage,
            cooldown: def.cooldown,
            range: def.range,
            pierce: def.pierce,
            projectiles: def.projectiles.max(1),
            speed: def.speed,
            homing: def.homing,
            evolution_id: String::new(),
            evolution_passive: String::new(),
            icon: strip_res_prefix(&def.icon).to_string(),
            orbital_angle: 0.0,
            orbital_hit_cd: HashMap::new(),
        }
    }

    pub fn can_level_up(&self) -> bool {
        !self.is_evolved && self.level < self.max_level
    }

    pub fn get_damage(&self, might: f32) -> f32 {
        let lvl_mult = if self.is_evolved {
            1.0
        } else {
            1.0 + (self.level - 1) as f32 * 0.22
        };
        self.base_damage * lvl_mult * might
    }

    pub fn get_cooldown(&self, cooldown_mult: f32) -> f32 {
        let lvl_scale = if self.is_evolved {
            1.0
        } else {
            (1.0 - (self.level - 1) as f32 * 0.06).max(0.65)
        };
        (self.cooldown * lvl_scale * cooldown_mult).max(0.15)
    }

    pub fn get_range(&self, area_mult: f32) -> f32 {
        let lvl_scale = if self.is_evolved {
            1.0
        } else {
            1.0 + (self.level - 1) as f32 * 0.10
        };
        self.range * lvl_scale * area_mult
    }

    pub fn get_projectile_count(&self) -> i32 {
        if self.is_evolved {
            return self.projectiles;
        }
        let mut bonus = 0;
        if self.id == "orbiting_sigils" && self.level >= 2 {
            bonus += 2;
        }
        if self.level >= 3 {
            bonus += 1;
        }
        if self.level >= 5 {
            bonus += 1;
        }
        self.projectiles + bonus
    }

    pub fn get_pierce(&self) -> i32 {
        if self.is_evolved || self.pierce >= 99 {
            return self.pierce;
        }
        self.pierce + ((self.level - 1) / 2)
    }
}

#[derive(Debug, Clone)]
pub struct PlayerProjectile {
    pub id: i32,
    pub weapon_id: String,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub radius: f32,
    pub damage: f32,
    pub pierce: i32,
    pub lifetime: f32,
    pub homing_strength: f32,
    pub is_split: bool,
    pub hit_enemies: Vec<i32>,
}

// ============================================================================
// Enemies, Pickups & Bosses
// ============================================================================

#[derive(Debug, Clone)]
pub struct EnemyUnit {
    pub sim_id: i32,
    pub archetype_id: String,
    pub archetype: String,
    pub ai_type: i32,
    pub x: f32,
    pub y: f32,
    pub max_hp: f32,
    pub hp: f32,
    pub base_speed: f32,
    pub current_speed: f32,
    pub damage: f32,
    pub armor: f32,
    pub radius: f32,
    pub xp_value: i32,
    pub is_shielded: bool,
    pub facing_x: f32,
    pub slow_timer: f32,
    pub slow_factor: f32,
    pub stun_timer: f32,
    pub bleed_timer: f32,
    pub bleed_dps: f32,
    pub armor_melt: f32,
    pub hit_flash_timer: f32,
    pub action_timer: f32,
    pub anim_timer: f32,
    pub anim_frame: usize,
    pub sprite_base: String,
}

impl EnemyUnit {
    pub fn get_effective_armor(&self) -> f32 {
        (self.armor - self.armor_melt).max(0.0)
    }

    pub fn get_effective_speed(&self) -> f32 {
        if self.stun_timer > 0.0 {
            0.0
        } else if self.slow_timer > 0.0 {
            self.base_speed * self.slow_factor
        } else {
            self.base_speed
        }
    }

    pub fn apply_status(&mut self, status_type: &str, duration: f32, potency: f32) {
        match status_type {
            "slow" => {
                self.slow_timer = self.slow_timer.max(duration);
                self.slow_factor = self.slow_factor.min((1.0 - potency).clamp(0.25, 1.0));
            }
            "stun" => {
                self.stun_timer = self.stun_timer.max(duration);
            }
            "bleed" => {
                self.bleed_timer = self.bleed_timer.max(duration);
                self.bleed_dps = self.bleed_dps.max(potency);
            }
            "armor_melt" => {
                self.armor_melt = self.armor_melt.max(potency);
            }
            _ => {}
        }
    }
}

#[derive(Debug, Clone)]
pub struct EnemyProjectile {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub damage: f32,
    pub life: f32,
    pub sprite_path: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickupKind {
    XpBlue,
    XpGreen,
    XpPurple,
    HealthOrb,
    FullHealBoost,
    Chest,
    VoidShard,
    BanGem,
}

#[derive(Debug, Clone)]
pub struct Pickup {
    pub kind: PickupKind,
    pub x: f32,
    pub y: f32,
    pub value: i32,
    pub magnetized: bool,
    pub speed: f32,
}

#[derive(Debug, Clone)]
pub struct BossTelegraph {
    pub pattern: String,
    pub timer: f32,
    pub max_timer: f32,
    pub target_x: f32,
    pub target_y: f32,
    pub points: Vec<(f32, f32)>,
    pub radius: f32,
}

#[derive(Debug, Clone)]
pub struct MajinClone {
    pub x: f32,
    pub y: f32,
    pub life: f32,
    pub max_life: f32,
    pub speed: f32,
    pub flip_h: bool,
    pub sprite_path: String,
}

#[derive(Debug, Clone)]
pub struct MajinAfterimage {
    pub x: f32,
    pub y: f32,
    pub timer: f32,
    pub max_timer: f32,
    pub flip_h: bool,
    pub sprite_path: String,
}

#[derive(Debug, Clone)]
pub struct AllyNpc {
    pub id: String,
    pub x: f32,
    pub y: f32,
    pub flip_h: bool,
    pub hit_flash_timer: f32,
}

#[derive(Debug, Clone)]
pub struct BossState {
    pub sim_id: i32,
    pub boss_id: String,
    pub boss_name: String,
    pub x: f32,
    pub y: f32,
    pub max_hp: f32,
    pub hp: f32,
    pub speed: f32,
    pub damage: f32,
    pub armor: f32,
    pub radius: f32,
    pub xp_value: i32,
    pub phase: i32,
    pub is_dead: bool,
    pub flip_h: bool,
    pub sprite_base: String,
    pub anim_timer: f32,
    pub anim_frame: usize,
    pub sprite_offset_x: f32,
    pub sprite_offset_y: f32,
    pub sprite_offset_timer: f32,
    pub spin_rotation: f32,

    pub attack_timer: f32,
    pub attack_pattern_idx: usize,
    pub telegraph: Option<BossTelegraph>,
    pub dash_timer: f32,
    pub dash_vx: f32,
    pub dash_vy: f32,
    pub block_timer: f32,
    pub deflect_cd_timer: f32,
    pub hit_flash_timer: f32,
    pub troop_timer: f32,

    // H4ck3r specifics
    pub hacker_regen_timer: f32,
    pub pulse_blink_timer: f32,
    pub timer_range_timer: f32,
    pub lag_range_timer: f32,
    pub backtrack_timer: f32,
    pub backtrack_saved_pos: Option<(f32, f32)>,
    pub reverse_controls_timer: f32,
    pub ban_triggered: bool,
    pub pending_king_ally_timer: Option<f32>,
    pub ally_prince: Option<AllyNpc>,
    pub ally_king: Option<AllyNpc>,
    pub ally_fire_timer: f32,
    pub hacker_aura_angle: f32,

    // Majin Sonic & Origin X Majin specifics
    pub origin_intro_playing: bool,
    pub origin_intro_timer: f32,
    pub origin_aura_active: bool,
    pub origin_aura_angle: f32,
    pub majin_clones: Vec<MajinClone>,
    pub majin_afterimages: Vec<MajinAfterimage>,
    pub majin_note_beats_left: i32,
    pub majin_note_beat_idx: i32,
    pub majin_note_beat_timer: f32,
    pub majin_spiral_beats_left: i32,
    pub majin_spiral_beat_idx: i32,
    pub majin_spiral_beat_timer: f32,
}

impl BossState {
    pub fn is_majin_boss(&self) -> bool {
        self.boss_id == "majin_sonic" || self.boss_id == "origin_x_majin"
    }

    pub fn uses_generic_phase2_minions(&self) -> bool {
        !self.is_majin_boss()
    }

    pub fn get_attack_patterns(&self) -> Vec<&'static str> {
        match self.boss_id.as_str() {
            "thorn_warden" => vec!["void_pillars", "radial_volley"],
            "rune_sovereign" => vec!["radial_volley", "void_pillars"],
            "archon_of_ashes" => vec!["dash_slam", "void_pillars", "radial_volley"],
            "glacial_monarch" => vec!["radial_volley", "dash_slam"],
            "crimson_seraph" => vec!["dash_slam", "radial_volley"],
            "the_prince" => vec!["block", "charge", "royal_attack"],
            "the_king" => vec!["spawn_mini_princes", "royal_attack", "dash_slam", "block"],
            "h4ck3r" => {
                if self.phase >= 3 {
                    vec![
                        "kernel_panic",
                        "alt_f4_fakeout",
                        "firewall_breach",
                        "ddos_flood",
                        "sql_injection",
                        "corrupt_blink",
                        "glitch_teleport",
                        "reverse_controls",
                        "lag_spike",
                        "spawn_ban_gems",
                        "hack_barrage",
                        "summon_all_kind",
                    ]
                } else {
                    vec![
                        "reverse_controls",
                        "lag_spike",
                        "hitbox_desync",
                        "memory_leak",
                        "firewall_breach",
                        "alt_f4_fakeout",
                        "ddos_flood",
                        "sql_injection",
                        "spawn_ban_gems",
                        "packet_loss",
                        "corrupt_blink",
                        "glitch_teleport",
                        "hack_barrage",
                        "summon_all_kind",
                        "block",
                    ]
                }
            }
            "majin_sonic" => {
                let mut v = vec![
                    "infinite_clones",
                    "musical_note_barrage",
                    "fun_is_infinite_stare",
                    "double_vision_swap",
                    "sega_screen_flash",
                    "sonic_cd_warp",
                    "spin_roll",
                    "encore_laser_cross",
                    "eternal_laugh_ring",
                    "clone_ambush_ring",
                    "clone_choir_barrage",
                    "mazin_mirror_wall",
                    "endless_encore_swarm",
                    "sega_cd_time_warp",
                ];
                if self.phase >= 2 {
                    v.extend([
                        "double_clone_ambush",
                        "rhythm_note_spiral",
                        "sega_flash_double_ring",
                    ]);
                }
                v
            }
            "origin_x_majin" => {
                let mut v = vec![
                    "origin_x_singularity",
                    "origin_x_void_cross",
                    "origin_x_echo_burst",
                    "origin_x_crimson_spiral",
                    "origin_x_x_judgment",
                ];
                if self.phase >= 2 {
                    v.push("origin_x_rift_blitz");
                }
                v
            }
            _ => {
                if self.phase == 2 {
                    vec!["dash_slam", "radial_volley", "void_pillars"]
                } else {
                    vec!["dash_slam", "radial_volley"]
                }
            }
        }
    }

    fn proj_sprite(&self) -> &'static str {
        match self.boss_id.as_str() {
            "thorn_warden" => "assets/svg/projectiles/boss_thorn_spear.svg",
            "rune_sovereign" => "assets/svg/projectiles/boss_rune_orb.svg",
            "glacial_monarch" => "assets/svg/projectiles/boss_ice_lance.svg",
            "crimson_seraph" => "assets/svg/projectiles/boss_blood_scythe.svg",
            "the_prince" | "the_king" => "assets/svg/projectiles/royal_lance.svg",
            "h4ck3r" => "assets/svg/projectiles/glitch_bolt.svg",
            "majin_sonic" => "assets/svg/projectiles/majin_stare_orb.svg",
            "origin_x_majin" => "assets/svg/projectiles/majin_origin_x_shard.svg",
            _ => "assets/svg/projectiles/boss_ember_proj.svg",
        }
    }

    fn majin_clone_svg(&self) -> &'static str {
        if self.boss_id == "origin_x_majin" {
            "assets/svg/enemies/majin_origin_x_walk_0.svg"
        } else {
            "assets/svg/enemies/majin_sonic_walk_0.svg"
        }
    }

    fn majin_idle_svg(&self) -> &'static str {
        if self.boss_id == "origin_x_majin" {
            "assets/svg/enemies/majin_origin_x_idle_0.svg"
        } else {
            "assets/svg/enemies/majin_sonic_idle_0.svg"
        }
    }

    fn majin_choir_svg(&self) -> &'static str {
        if self.boss_id == "origin_x_majin" {
            "assets/svg/enemies/majin_origin_x_walk_0.svg"
        } else {
            "assets/svg/enemies/majin_sonic_idle_0.svg"
        }
    }

    fn majin_ring_color(&self) -> [u8; 4] {
        if self.boss_id == "origin_x_majin" {
            [76, 217, 255, 230]
        } else {
            [148, 112, 250, 217]
        }
    }
}

// ============================================================================
// Pure-Rust Full Arena Simulation
// ============================================================================

pub struct ArenaState {
    pub stage_id: String,
    pub layout: ArenaLayout,
    pub player: PlayerState,
    pub weapons: Vec<WeaponInstance>,
    pub passives: HashMap<String, i32>,

    pub is_run_active: bool,
    pub simulation_no_autospawn: bool,
    pub is_hacker_fight: bool,
    pub controls_reversed: bool,
    pub controls_reversed_timer: f32,
    pub time_scale: f32,
    pub time_scale_timer: f32,

    pub run_elapsed: f32,
    pub run_kills: u64,
    pub run_shards_earned: i64,
    pub run_damage_dealt: f32,
    pub player_level: i32,
    pub player_xp: i32,
    pub next_xp_threshold: i32,

    pub pending_level_ups: i32,
    pub pending_choices: Vec<UpgradeChoice>,
    pub pending_bonus_levels: i32,
    pub secret_boss_id: Option<String>,
    pub pending_secret_boss: Option<String>,
    pub secret_spawn_delay: f32,
    pub pending_king_spawn_timer: Option<f32>,
    pub player_banned: bool,
    pub last_summary: Option<RunSummary>,

    pub enemies: Vec<EnemyUnit>,
    pub bosses: Vec<BossState>,
    pub player_projectiles: Vec<PlayerProjectile>,
    pub enemy_projectiles: Vec<EnemyProjectile>,
    pub pickups: Vec<Pickup>,

    pub vfx_rings: Vec<VfxRing>,
    pub vfx_slashes: Vec<VfxSlash>,
    pub vfx_chains: Vec<VfxChain>,
    pub vfx_sprites: Vec<VfxSpriteBurst>,
    pub aoe_zones: Vec<AoeZone>,
    pub turrets: Vec<TurretState>,
    pub orbital_blades: Vec<OrbitalBlade>,
    pub damage_numbers: Vec<DamageNumber>,

    pub events: Vec<SimEvent>,

    grid: SpatialGrid,
    next_sim_id: i32,
    next_proj_id: i32,
    wave_timer: f32,
    chest_timer: f32,
    hazard_tick_timer: f32,
    triggered_wave_bosses: [bool; 3],
    spawned_boss_keys: HashSet<String>,
    pending_majin_boss: Option<String>,
    rng: StdRng,
}

impl ArenaState {
    pub fn is_majin_stage_id(stage_id: &str) -> bool {
        matches!(stage_id, "endless_majin" | "origin_x")
    }

    pub fn is_majin_stage(&self) -> bool {
        Self::is_majin_stage_id(&self.stage_id)
    }

    pub fn xp_for_level(lvl: i32) -> i32 {
        let l = lvl.max(1) as f32;
        (8.0 + l * 7.0 + l.powf(1.45) * 2.0) as i32
    }

    /// Creates a new run in the given stage with the chosen character.
    pub fn new(
        data: &GameData,
        save: &SaveData,
        character_id: &str,
        stage_id: &str,
        seed: u64,
    ) -> Self {
        let mut rng = StdRng::seed_from_u64(seed);
        let actual_char_id = if data.characters.contains_key(character_id) {
            character_id.to_string()
        } else {
            data.character_order
                .first()
                .cloned()
                .unwrap_or_else(|| "vael".to_string())
        };
        let actual_stage_id = if data.stages.contains_key(stage_id) {
            stage_id.to_string()
        } else {
            data.stage_order
                .first()
                .cloned()
                .unwrap_or_else(|| "forgotten_forest".to_string())
        };

        let layout = generate_arena(seed, &actual_stage_id, TILES_X, TILES_Y);
        let is_majin = Self::is_majin_stage_id(&actual_stage_id);

        let mut player = PlayerState {
            character_id: actual_char_id.clone(),
            ..PlayerState::default()
        };
        if let Some(cdef) = data.characters.get(&actual_char_id) {
            player.ability_id = cdef.active_ability.id.clone();
            player.ability_cd_total = cdef.active_ability.cooldown;
        }

        let passives = HashMap::new();
        player.recalculate_stats(data, save, &passives, is_majin, false, true);
        if is_majin {
            player.max_hp = 600.0;
            player.current_hp = 600.0;
        }

        let mut weapons = Vec::new();
        if let Some(cdef) = data.characters.get(&actual_char_id) {
            if let Some(wdef) = data.weapons.get(&cdef.starting_weapon) {
                weapons.push(WeaponInstance::from_weapon(wdef));
            }
        }

        let chest_timer = rng.gen_range(60.0..=180.0);
        let next_xp = Self::xp_for_level(1);

        let mut state = Self {
            stage_id: actual_stage_id.clone(),
            layout,
            player,
            weapons,
            passives,
            is_run_active: true,
            simulation_no_autospawn: is_majin,
            is_hacker_fight: false,
            controls_reversed: false,
            controls_reversed_timer: 0.0,
            time_scale: 1.0,
            time_scale_timer: 0.0,
            run_elapsed: 0.0,
            run_kills: 0,
            run_shards_earned: 0,
            run_damage_dealt: 0.0,
            player_level: 1,
            player_xp: 0,
            next_xp_threshold: next_xp,
            pending_level_ups: 0,
            pending_choices: Vec::new(),
            pending_bonus_levels: if is_majin { 5 } else { 0 },
            secret_boss_id: if actual_stage_id == "endless_majin" {
                Some("majin_sonic".to_string())
            } else if actual_stage_id == "origin_x" {
                Some("origin_x_majin".to_string())
            } else {
                None
            },
            pending_secret_boss: None,
            secret_spawn_delay: -1.0,
            pending_king_spawn_timer: None,
            player_banned: false,
            last_summary: None,
            enemies: Vec::with_capacity(MAX_ENEMIES),
            bosses: Vec::with_capacity(2),
            player_projectiles: Vec::with_capacity(256),
            enemy_projectiles: Vec::with_capacity(MAX_ENEMY_PROJECTILES),
            pickups: Vec::with_capacity(MAX_PICKUPS),
            vfx_rings: Vec::new(),
            vfx_slashes: Vec::new(),
            vfx_chains: Vec::new(),
            vfx_sprites: Vec::new(),
            aoe_zones: Vec::new(),
            turrets: Vec::new(),
            orbital_blades: Vec::new(),
            damage_numbers: Vec::new(),
            events: Vec::new(),
            grid: SpatialGrid::new(48.0),
            next_sim_id: 1,
            next_proj_id: 1,
            wave_timer: 0.0,
            chest_timer,
            hazard_tick_timer: 0.0,
            triggered_wave_bosses: [false; 3],
            spawned_boss_keys: HashSet::new(),
            pending_majin_boss: None,
            rng,
        };

        if is_majin {
            let boss_id = data
                .stages
                .get(&actual_stage_id)
                .map(|s| s.boss_id.clone())
                .unwrap_or_else(|| {
                    if actual_stage_id == "origin_x" {
                        "origin_x_majin".to_string()
                    } else {
                        "majin_sonic".to_string()
                    }
                });
            state.pending_majin_boss = Some(boss_id);
            state.grant_bonus_level_if_pending(data);
        }

        state
    }

    /// Creates the secret H4ck3r boss encounter on `the_kingdom`.
    pub fn new_hacker_encounter(
        data: &GameData,
        save: &SaveData,
        character_id: &str,
        seed: u64,
    ) -> Self {
        let mut state = Self::new(data, save, character_id, "the_kingdom", seed);
        state.trigger_secret_boss(data, save, "h4ck3r");
        state
    }

    /// Triggers a secret boss encounter (`h4ck3r`, `majin_sonic`, `origin_x_majin`, etc.).
    pub fn trigger_secret_boss(&mut self, data: &GameData, save: &SaveData, boss_id: &str) {
        self.simulation_no_autospawn = true;
        self.secret_boss_id = Some(boss_id.to_string());
        self.pending_secret_boss = Some(boss_id.to_string());
        self.is_hacker_fight = boss_id == "h4ck3r";
        self.secret_spawn_delay = 0.25;
        if self.is_hacker_fight {
            self.player
                .recalculate_stats(data, save, &self.passives, self.is_majin_stage(), true, true);
            self.pending_bonus_levels = 9;
            self.grant_bonus_level_if_pending(data);
        }
    }

    pub fn is_awaiting_upgrade(&self) -> bool {
        !self.pending_choices.is_empty()
    }

    pub fn drain_events(&mut self) -> Vec<SimEvent> {
        std::mem::take(&mut self.events)
    }

    pub fn apply_upgrade_index(
        &mut self,
        choice_idx: usize,
        data: &GameData,
        save: &mut SaveData,
    ) -> bool {
        if choice_idx >= self.pending_choices.len() {
            return false;
        }
        let choice = self.pending_choices[choice_idx].clone();
        self.pending_choices.clear();
        self.apply_upgrade_choice(&choice, data, save);
        self.pending_level_ups = (self.pending_level_ups - 1).max(0);
        if self.pending_level_ups > 0 {
            self.pending_choices = self.get_upgrade_choices(3, data);
        } else {
            self.grant_bonus_level_if_pending(data);
        }
        true
    }

    fn grant_bonus_level_if_pending(&mut self, data: &GameData) {
        if self.pending_choices.is_empty() && self.pending_bonus_levels > 0 {
            self.pending_bonus_levels -= 1;
            let threshold = self.next_xp_threshold;
            self.add_xp(threshold, data);
        }
        if self.pending_choices.is_empty() && self.pending_bonus_levels == 0 {
            if let Some(boss_id) = self.pending_majin_boss.take() {
                self.spawn_boss(&boss_id, 1.0, data);
            }
        }
    }

    /// Advances the entire simulation by `raw_delta` seconds.
    pub fn step(
        &mut self,
        raw_delta: f32,
        input: PlayerInput,
        data: &GameData,
        save: &mut SaveData,
    ) {
        if !self.is_run_active {
            return;
        }

        // While upgrade selection is open, simulation stays paused (1:1 with Godot tree pause).
        if self.is_awaiting_upgrade() {
            return;
        }
        if self.pending_bonus_levels > 0 {
            self.grant_bonus_level_if_pending(data);
            if self.is_awaiting_upgrade() {
                return;
            }
        }
        if let Some(majin_id) = self.pending_majin_boss.take() {
            self.spawn_boss(&majin_id, 1.0, data);
        }

        // Handle real-time time_scale recovery (hitstop / lag_spike / TimerRange / LagRange).
        if self.time_scale_timer > 0.0 {
            self.time_scale_timer = (self.time_scale_timer - raw_delta).max(0.0);
            if self.time_scale_timer <= 0.0 {
                self.time_scale = 1.0;
            }
        }

        let delta = raw_delta.clamp(0.0, 0.1) * self.time_scale;
        if delta <= 0.0 {
            return;
        }

        self.run_elapsed += delta;

        // Pending secret boss spawn delay (e.g. h4ck3r after 0.25s)
        if self.secret_spawn_delay > 0.0 {
            self.secret_spawn_delay -= delta;
            if self.secret_spawn_delay <= 0.0 {
                if let Some(sb) = self.pending_secret_boss.take() {
                    self.spawn_boss(&sb, 1.0, data);
                }
            }
        }

        // Pending The King descent after The Prince falls (1.5s)
        if let Some(timer) = self.pending_king_spawn_timer.as_mut() {
            *timer -= delta;
            if *timer <= 0.0 {
                self.pending_king_spawn_timer = None;
                self.spawn_boss("the_king", 1.0, data);
                self.events.push(SimEvent::Hitstop { duration: 0.03 });
                self.events.push(SimEvent::ScreenShake {
                    intensity: 9.0,
                    duration: 0.25,
                });
                self.events.push(SimEvent::PlaySfx("boss_spawn"));
            }
        }

        // Control reversal timer
        if self.controls_reversed_timer > 0.0 {
            self.controls_reversed_timer = (self.controls_reversed_timer - delta).max(0.0);
            if self.controls_reversed_timer <= 0.0 {
                self.controls_reversed = false;
            }
        }

        self.step_player(delta, input, data, save);
        if !self.is_run_active {
            return;
        }

        self.step_hazards(delta, save);
        if !self.is_run_active {
            return;
        }

        self.step_wave_director(delta, data);
        self.rebuild_enemy_grid();

        self.step_weapons(delta, data, save);
        self.step_projectiles(delta, data, save);
        self.step_orbitals(delta, data, save);
        self.step_aoe_zones(delta, data, save);
        self.step_turrets(delta);

        self.step_enemies(delta, data, save);
        if !self.is_run_active {
            return;
        }
        self.step_enemy_behaviors(delta, data, save);
        self.step_bosses(delta, data, save);
        if !self.is_run_active {
            return;
        }
        self.step_enemy_projectiles(delta, save);
        if !self.is_run_active {
            return;
        }

        self.step_pickups(delta, data, save);
        self.step_vfx(delta);
    }

    // ------------------------------------------------------------------------
    // Player Step & Abilities
    // ------------------------------------------------------------------------

    fn step_player(
        &mut self,
        delta: f32,
        input: PlayerInput,
        data: &GameData,
        save: &mut SaveData,
    ) {
        // Regen ticks
        self.player.regen_timer += delta;
        let regen_interval = if self.is_majin_stage() {
            0.5
        } else if self.is_hacker_fight {
            1.0
        } else {
            5.0
        };
        if self.player.regen_timer >= regen_interval {
            self.player.regen_timer -= regen_interval;
            if self.player.current_hp > 0.0 && self.player.current_hp < self.player.max_hp {
                let amt = if self.is_hacker_fight { 2.0 } else { 0.5 };
                self.player.heal(amt);
            }
        }

        if self.player.invuln_timer > 0.0 {
            self.player.invuln_timer = (self.player.invuln_timer - delta).max(0.0);
        }
        if self.player.ward_timer > 0.0 {
            self.player.ward_timer = (self.player.ward_timer - delta).max(0.0);
        }
        if self.player.hit_flash_timer > 0.0 {
            self.player.hit_flash_timer = (self.player.hit_flash_timer - delta).max(0.0);
        }
        if self.player.ability_cd_remaining > 0.0 {
            self.player.ability_cd_remaining =
                (self.player.ability_cd_remaining - delta).max(0.0);
        }

        // Movement
        let mut ix = input.move_x.clamp(-1.0, 1.0);
        let mut iy = input.move_y.clamp(-1.0, 1.0);
        if self.controls_reversed {
            ix = -ix;
            iy = -iy;
        }
        let mag2 = ix * ix + iy * iy;
        if mag2 > 1.0 {
            let inv = 1.0 / mag2.sqrt();
            ix *= inv;
            iy *= inv;
        }
        if mag2 > 0.01 {
            let inv = 1.0 / mag2.sqrt();
            self.player.facing_x = ix * inv;
            self.player.facing_y = iy * inv;
            if ix.abs() > 0.05 {
                self.player.flip_h = ix < 0.0;
            }
        }

        if self.player.dash_timer > 0.0 {
            self.player.dash_timer = (self.player.dash_timer - delta).max(0.0);
            self.player.vx = self.player.dash_dir_x * self.player.move_speed * 3.95;
            self.player.vy = self.player.dash_dir_y * self.player.move_speed * 3.95;
            self.player.dash_wake_timer -= delta;
            if self.player.dash_wake_timer <= 0.0 {
                self.player.dash_wake_timer = 0.06;
                let area = self.player.area;
                let dmg = 18.0 * self.player.might;
                let crit = self.player.crit_chance;
                let px = self.player.x;
                let py = self.player.y;
                self.spawn_ring(px, py, 22.0 * area, [157, 78, 221, 191], 0.28);
                self.damage_enemies_in_radius(px, py, 24.0 * area, dmg, crit, 0.0, 0.0, data, save);
            }
        } else if mag2 > 0.01 {
            let inv = 1.0 / mag2.sqrt();
            self.player.vx = ix * inv * self.player.move_speed;
            self.player.vy = iy * inv * self.player.move_speed;
        } else {
            self.player.vx = 0.0;
            self.player.vy = 0.0;
        }

        self.player.x += self.player.vx * delta;
        self.player.y += self.player.vy * delta;

        // Obstacle collision push-out (player radius = 8.0)
        let player_rad = 8.0f32;
        for obs in &self.layout.obstacles {
            let dx = self.player.x - obs.x;
            let dy = self.player.y - obs.y;
            let min_dist = player_rad + obs.radius;
            let d2 = dx * dx + dy * dy;
            if d2 < min_dist * min_dist {
                if d2 > 1e-6 {
                    let d = d2.sqrt();
                    let push = min_dist - d;
                    self.player.x += (dx / d) * push;
                    self.player.y += (dy / d) * push;
                } else {
                    self.player.x += min_dist;
                }
            }
        }

        self.player.x = self.player.x.clamp(16.0, ARENA_WIDTH - 16.0);
        self.player.y = self.player.y.clamp(16.0, ARENA_HEIGHT - 16.0);

        self.player.is_moving =
            self.player.vx * self.player.vx + self.player.vy * self.player.vy > 4.0;
        self.player.anim_timer += delta;
        if self.player.anim_timer >= 0.16 {
            self.player.anim_timer -= 0.16;
            self.player.anim_frame = (self.player.anim_frame + 1) % 2;
        }

        // Active ability trigger
        if input.activate_ability && self.player.ability_cd_remaining <= 0.0 {
            self.activate_ability(data, save);
        }
    }

    pub fn activate_ability(&mut self, data: &GameData, save: &mut SaveData) {
        match self.player.ability_id.as_str() {
            "aegis_slam" => {
                let steps = (self.run_elapsed / 30.0).floor();
                self.player.ability_cd_remaining = (self.player.ability_cd_total
                    * 0.94_f32.powf(steps)
                    * self.player.cooldown_mult)
                    .max(3.5);
                let rad = 75.0 * self.player.area;
                let dmg = 40.0 * self.player.might;
                let crit = self.player.crit_chance;
                self.player.ward_timer = 2.0 * self.player.duration_mult;
                self.player.invuln_timer = self.player.invuln_timer.max(0.6);
                let px = self.player.x;
                let py = self.player.y;
                self.spawn_ring(px, py, rad, [244, 196, 48, 217], 0.40);
                self.vfx_sprites.push(VfxSpriteBurst {
                    sprite_path: "assets/svg/effects/frost_ring.svg".to_string(),
                    x: px,
                    y: py,
                    rotation: 0.0,
                    start_scale: 0.5,
                    end_scale: (rad / 16.0).max(1.4),
                    color: [244, 196, 48, 242],
                    life: 0.32,
                    max_life: 0.32,
                });
                self.events.push(SimEvent::PlaySfx("explosion"));
                self.events.push(SimEvent::ScreenShake {
                    intensity: 3.5,
                    duration: 0.18,
                });
                self.damage_enemies_in_radius(px, py, rad, dmg, crit, 40.0, 1.5, data, save);
            }
            "nova_pulse" => {
                self.player.ability_cd_remaining =
                    self.player.ability_cd_total * self.player.cooldown_mult;
                let rad = 115.0 * self.player.area;
                let dmg = 44.0 * self.player.might;
                let crit = self.player.crit_chance;
                let px = self.player.x;
                let py = self.player.y;
                self.spawn_ring(px, py, rad, [76, 201, 240, 217], 0.35);
                self.vfx_sprites.push(VfxSpriteBurst {
                    sprite_path: "assets/svg/effects/frost_ring.svg".to_string(),
                    x: px,
                    y: py,
                    rotation: 0.0,
                    start_scale: 0.5,
                    end_scale: (rad / 16.0).max(1.5),
                    color: [76, 201, 240, 255],
                    life: 0.30,
                    max_life: 0.30,
                });
                self.events.push(SimEvent::PlaySfx("explosion"));
                self.events.push(SimEvent::ScreenShake {
                    intensity: 2.5,
                    duration: 0.18,
                });
                self.damage_enemies_in_radius(px, py, rad, dmg, crit, 95.0, 0.0, data, save);
            }
            // "phase_dash" and default
            _ => {
                self.player.ability_cd_remaining =
                    self.player.ability_cd_total * 0.78 * self.player.cooldown_mult;
                let f2 = self.player.facing_x * self.player.facing_x
                    + self.player.facing_y * self.player.facing_y;
                if f2 > 0.01 {
                    let inv = 1.0 / f2.sqrt();
                    self.player.dash_dir_x = self.player.facing_x * inv;
                    self.player.dash_dir_y = self.player.facing_y * inv;
                } else {
                    self.player.dash_dir_x = 1.0;
                    self.player.dash_dir_y = 0.0;
                }
                self.player.dash_timer = 0.27;
                self.player.invuln_timer = self.player.invuln_timer.max(0.32);
                self.player.dash_wake_timer = 0.0;
                self.events.push(SimEvent::PlaySfx("dash"));
            }
        }
    }

    pub fn damage_player(&mut self, raw_amount: f32, save: &mut SaveData) {
        if !self.is_run_active || self.player.god_mode || self.player.invuln_timer > 0.0 {
            return;
        }
        let mut dmg = (raw_amount - self.player.armor).max(1.0);
        if self.player.ward_timer > 0.0 {
            dmg *= 0.35;
        }
        self.player.current_hp = (self.player.current_hp - dmg).max(0.0);
        self.player.invuln_timer = 0.45;
        self.player.hit_flash_timer = 0.16;
        self.events.push(SimEvent::PlaySfx("player_hurt"));
        self.events.push(SimEvent::ScreenShake {
            intensity: 3.0,
            duration: 0.18,
        });

        if self.player.current_hp <= 0.0 {
            self.finish_run(false, save);
        }
    }

    fn step_hazards(&mut self, delta: f32, save: &mut SaveData) {
        self.hazard_tick_timer -= delta;
        if self.hazard_tick_timer > 0.0 {
            return;
        }
        self.hazard_tick_timer = 0.5;
        let px = self.player.x;
        let py = self.player.y;
        let mut hit_dmg = None;
        for h in &self.layout.hazards {
            let dx = px - h.x;
            let dy = py - h.y;
            let r = h.radius + 4.0;
            if dx * dx + dy * dy <= r * r {
                hit_dmg = Some(h.dps * 0.5);
                break;
            }
        }
        if let Some(dmg) = hit_dmg {
            self.damage_player(dmg, save);
        }
    }

    // ------------------------------------------------------------------------
    // XP, Level-ups, Weapons, Passives & Evolutions
    // ------------------------------------------------------------------------

    pub fn add_xp(&mut self, amount: i32, data: &GameData) {
        if !self.is_run_active || amount <= 0 {
            return;
        }
        let boosted = ((amount as f32) * 1.05).ceil().max(1.0) as i32;
        self.player_xp += boosted;
        let mut gained_levels = 0;
        while self.player_xp >= self.next_xp_threshold {
            self.player_xp -= self.next_xp_threshold;
            self.player_level += 1;
            self.next_xp_threshold = Self::xp_for_level(self.player_level);
            gained_levels += 1;
            self.events.push(SimEvent::LevelUp {
                new_level: self.player_level,
            });
        }
        if gained_levels > 0 {
            self.events.push(SimEvent::PlaySfx("level_up"));
            self.pending_level_ups += gained_levels;
            if self.pending_choices.is_empty() {
                self.pending_choices = self.get_upgrade_choices(3, data);
            }
        }
    }

    pub fn add_or_level_weapon(&mut self, weapon_id: &str, data: &GameData) {
        for w in &mut self.weapons {
            if w.id == weapon_id {
                if w.can_level_up() {
                    w.level += 1;
                }
                return;
            }
        }
        if self.weapons.len() >= MAX_WEAPONS {
            return;
        }
        if let Some(def) = data.weapons.get(weapon_id) {
            self.weapons.push(WeaponInstance::from_weapon(def));
        }
    }

    pub fn evolve_weapon(&mut self, evolution_id: &str, data: &GameData, save: &mut SaveData) {
        let Some(evo_def) = data.evolutions.get(evolution_id) else {
            return;
        };
        for w in &mut self.weapons {
            if w.id == evo_def.source_weapon {
                *w = WeaponInstance::from_evolution(evo_def);
                if save.unlock_achievement("weapon_evolved", data) {
                    self.events
                        .push(SimEvent::AchievementUnlocked("weapon_evolved".to_string()));
                }
                self.events.push(SimEvent::ScreenShake {
                    intensity: 0.8,
                    duration: 0.08,
                });
                return;
            }
        }
    }

    pub fn add_or_level_passive(
        &mut self,
        passive_id: &str,
        data: &GameData,
        save: &SaveData,
    ) {
        if let Some(lvl) = self.passives.get_mut(passive_id) {
            let max_lvl = data
                .passives
                .get(passive_id)
                .map(|p| p.max_level)
                .unwrap_or(5);
            if *lvl < max_lvl {
                *lvl += 1;
            }
        } else if self.passives.len() < MAX_PASSIVES {
            self.passives.insert(passive_id.to_string(), 1);
        }
        self.player.recalculate_stats(
            data,
            save,
            &self.passives,
            self.is_majin_stage(),
            self.is_hacker_fight,
            false,
        );
    }

    pub fn apply_upgrade_choice(
        &mut self,
        choice: &UpgradeChoice,
        data: &GameData,
        save: &mut SaveData,
    ) {
        match choice.kind {
            UpgradeKind::Evolution => self.evolve_weapon(&choice.id, data, save),
            UpgradeKind::Weapon => self.add_or_level_weapon(&choice.id, data),
            UpgradeKind::Passive => self.add_or_level_passive(&choice.id, data, save),
            UpgradeKind::Heal => self.player.heal(30.0),
        }
    }

    pub fn get_upgrade_choices(&mut self, count: usize, data: &GameData) -> Vec<UpgradeChoice> {
        let mut evolutions = Vec::new();
        let mut others = Vec::new();

        for w in &self.weapons {
            if w.is_evolved || w.evolution_id.is_empty() {
                continue;
            }
            if w.level >= w.max_level
                && (w.evolution_passive.is_empty() || self.passives.contains_key(&w.evolution_passive))
            {
                if let Some(evo) = data.evolutions.get(&w.evolution_id) {
                    evolutions.push(UpgradeChoice {
                        kind: UpgradeKind::Evolution,
                        id: evo.id.clone(),
                        name: evo.name.clone(),
                        description: evo.description.clone(),
                        icon: strip_res_prefix(&evo.icon).to_string(),
                        level: 1,
                        max_level: 1,
                        rarity: "evolution".to_string(),
                    });
                }
            }
        }

        let mut owned_ids = HashSet::new();
        for w in &self.weapons {
            owned_ids.insert(w.id.as_str());
            if w.can_level_up() {
                others.push(UpgradeChoice {
                    kind: UpgradeKind::Weapon,
                    id: w.id.clone(),
                    name: w.name.clone(),
                    description: w.description.clone(),
                    icon: w.icon.clone(),
                    level: w.level + 1,
                    max_level: w.max_level,
                    rarity: "uncommon".to_string(),
                });
            }
        }

        if self.weapons.len() < MAX_WEAPONS {
            for wid in &data.weapon_order {
                if owned_ids.contains(wid.as_str()) {
                    continue;
                }
                if let Some(w) = data.weapons.get(wid) {
                    others.push(UpgradeChoice {
                        kind: UpgradeKind::Weapon,
                        id: w.id.clone(),
                        name: w.name.clone(),
                        description: w.description.clone(),
                        icon: strip_res_prefix(&w.icon).to_string(),
                        level: 1,
                        max_level: w.max_level,
                        rarity: if w.rarity.is_empty() {
                            "rare".to_string()
                        } else {
                            w.rarity.clone()
                        },
                    });
                }
            }
        }

        for pid in &data.passive_order {
            if let Some(p) = data.passives.get(pid) {
                let cur_lvl = *self.passives.get(pid).unwrap_or(&0);
                if cur_lvl > 0 && cur_lvl < p.max_level {
                    others.push(UpgradeChoice {
                        kind: UpgradeKind::Passive,
                        id: p.id.clone(),
                        name: p.name.clone(),
                        description: p.description.clone(),
                        icon: strip_res_prefix(&p.icon).to_string(),
                        level: cur_lvl + 1,
                        max_level: p.max_level,
                        rarity: p.rarity.clone(),
                    });
                } else if cur_lvl == 0 && self.passives.len() < MAX_PASSIVES {
                    others.push(UpgradeChoice {
                        kind: UpgradeKind::Passive,
                        id: p.id.clone(),
                        name: p.name.clone(),
                        description: p.description.clone(),
                        icon: strip_res_prefix(&p.icon).to_string(),
                        level: 1,
                        max_level: p.max_level,
                        rarity: p.rarity.clone(),
                    });
                }
            }
        }

        // Fisher-Yates shuffle on `others`
        for i in (1..others.len()).rev() {
            let j = self.rng.gen_range(0..=i);
            others.swap(i, j);
        }

        let mut chosen = Vec::with_capacity(count);
        for ev in evolutions {
            if chosen.len() < count {
                chosen.push(ev);
            }
        }
        for ot in others {
            if chosen.len() < count {
                chosen.push(ot);
            }
        }
        if chosen.is_empty() {
            chosen.push(UpgradeChoice {
                kind: UpgradeKind::Heal,
                id: "vital_surge".to_string(),
                name: "Vital Surge".to_string(),
                description: "Restore 30 HP immediately.".to_string(),
                icon: String::new(),
                level: 1,
                max_level: 1,
                rarity: "common".to_string(),
            });
        }
        chosen
    }

    // ------------------------------------------------------------------------
    // Weapon Firing & Projectiles
    // ------------------------------------------------------------------------

    fn step_weapons(&mut self, delta: f32, data: &GameData, save: &mut SaveData) {
        let weapon_count = self.weapons.len();
        for idx in 0..weapon_count {
            if self.weapons[idx].category == "orbital" {
                continue;
            }
            self.weapons[idx].cooldown_timer -= delta;
            if self.weapons[idx].cooldown_timer <= 0.0 {
                let cd = self.weapons[idx].get_cooldown(self.player.cooldown_mult);
                self.weapons[idx].cooldown_timer = cd;
                let w = self.weapons[idx].clone();
                self.fire_weapon(&w, data, save);
            }
        }
    }

    fn fire_weapon(&mut self, w: &WeaponInstance, data: &GameData, save: &mut SaveData) {
        match w.id.as_str() {
            "void_cleave" | "eclipse_rend" => self.fire_melee(w, data, save),
            "astral_bolt" | "starfall_barrage" | "crimson_lance" => {
                self.fire_projectile_weapon(w)
            }
            "chain_arc" | "tempest_conduit" => self.fire_chain(w, data, save),
            "plague_flask" | "blight_cataclysm" => self.fire_plague_flask(w),
            "void_revolver" => self.fire_void_revolver(w),
            "photon_shotgun" => self.fire_photon_shotgun(w),
            "frost_nova" => self.fire_frost_nova(w, data, save),
            "void_turret" => self.summon_turret(w),
            _ => {}
        }
    }

    fn aim_direction_to_nearest(&self, max_range: f32) -> (f32, f32) {
        let px = self.player.x;
        let py = self.player.y;
        let mut dir_x = self.player.facing_x;
        let mut dir_y = self.player.facing_y;
        let mag2 = dir_x * dir_x + dir_y * dir_y;
        if mag2 > 1e-6 {
            let inv = 1.0 / mag2.sqrt();
            dir_x *= inv;
            dir_y *= inv;
        } else {
            dir_x = 1.0;
            dir_y = 0.0;
        }

        if let Some(tid) = self.grid.query_nearest(px, py, max_range) {
            if let Some((tx, ty)) = self.get_target_pos(tid) {
                let dx = tx - px;
                let dy = ty - py;
                let d2 = dx * dx + dy * dy;
                if d2 > 1e-6 {
                    let inv = 1.0 / d2.sqrt();
                    dir_x = dx * inv;
                    dir_y = dy * inv;
                }
            }
        }
        (dir_x, dir_y)
    }

    fn fire_melee(&mut self, w: &WeaponInstance, data: &GameData, save: &mut SaveData) {
        let dmg = w.get_damage(self.player.might);
        let rad = w.get_range(self.player.area);
        let is_360 = w.id == "eclipse_rend";
        let px = self.player.x;
        let py = self.player.y;
        let (aim_x, aim_y) = if is_360 {
            (self.player.facing_x, self.player.facing_y)
        } else {
            self.aim_direction_to_nearest(rad * 1.35)
        };
        let base_ang = aim_y.atan2(aim_x);
        let count = if is_360 { 2 } else { 1 };

        self.events.push(SimEvent::PlaySfx("slash"));
        for c in 0..count {
            let ang = base_ang + if is_360 { (c as f32) * PI } else { 0.0 };
            self.vfx_slashes.push(VfxSlash {
                x: px + ang.cos() * (rad * 0.45),
                y: py + ang.sin() * (rad * 0.45),
                angle: ang,
                radius: rad,
                life: 0.20,
                max_life: 0.20,
                evolved: is_360,
            });
        }

        let cos_cone = (75.0f32).to_radians().cos();
        let ids = self.grid.query_radius(px, py, rad);
        let bleed = if is_360 {
            Some(("bleed", 2.5 * self.player.duration_mult, dmg * 0.25))
        } else {
            None
        };
        let crit = self.player.crit_chance;
        for eid in ids {
            if !is_360 {
                if let Some((ex, ey)) = self.get_target_pos(eid) {
                    let dx = ex - px;
                    let dy = ey - py;
                    let d2 = dx * dx + dy * dy;
                    if d2 > 1e-6 {
                        let inv = 1.0 / d2.sqrt();
                        if (dx * inv) * aim_x + (dy * inv) * aim_y < cos_cone {
                            continue;
                        }
                    }
                }
            }
            self.damage_target(eid, dmg, crit, px, py, 45.0, bleed, data, save);
        }
    }

    fn fire_projectile_weapon(&mut self, w: &WeaponInstance) {
        let px = self.player.x;
        let py = self.player.y;
        let rng = w.get_range(self.player.area);
        let count = w.get_projectile_count();
        let dmg = w.get_damage(self.player.might);
        let lens_lvl = *self.passives.get("arcane_lens").unwrap_or(&0) as f32;
        let spd = w.speed * (1.0 + lens_lvl * 0.12);
        let pierce = w.get_pierce();
        let homing = w.homing;
        let (bx, by) = self.aim_direction_to_nearest(rng);
        let base_ang = by.atan2(bx);

        self.events.push(SimEvent::PlaySfx("bolt"));
        let spread = 0.18f32;
        for i in 0..count {
            let offset = (i as f32 - (count - 1) as f32 * 0.5) * spread;
            let ang = base_ang + offset;
            let vx = ang.cos() * spd;
            let vy = ang.sin() * spd;
            let lifetime = rng / spd.max(40.0);
            self.spawn_player_projectile(&w.id, px, py, vx, vy, dmg, pierce, lifetime, homing, false);
        }
    }

    fn fire_void_revolver(&mut self, w: &WeaponInstance) {
        let px = self.player.x;
        let py = self.player.y;
        let rng = w.get_range(self.player.area);
        let count = w.get_projectile_count();
        let dmg = w.get_damage(self.player.might);
        let lens_lvl = *self.passives.get("arcane_lens").unwrap_or(&0) as f32;
        let spd = (w.speed * 1.45).max(320.0) * (1.0 + lens_lvl * 0.12);
        let pierce = w.get_pierce().max(2);
        let (bx, by) = self.aim_direction_to_nearest(rng);
        let base_ang = by.atan2(bx);

        self.events.push(SimEvent::PlaySfx("slash"));
        let spread = 0.05f32;
        for i in 0..count {
            let offset = (i as f32 - (count - 1) as f32 * 0.5) * spread;
            let ang = base_ang + offset;
            let dx = ang.cos();
            let dy = ang.sin();
            self.spawn_player_projectile(
                &w.id,
                px + dx * 6.0,
                py + dy * 6.0,
                dx * spd,
                dy * spd,
                dmg,
                pierce,
                rng / spd.max(40.0),
                w.homing,
                false,
            );
        }
    }

    fn fire_photon_shotgun(&mut self, w: &WeaponInstance) {
        let px = self.player.x;
        let py = self.player.y;
        let rng = w.get_range(self.player.area);
        let pellets = w.get_projectile_count().max(5);
        let dmg = w.get_damage(self.player.might) * 0.65;
        let lens_lvl = *self.passives.get("arcane_lens").unwrap_or(&0) as f32;
        let spd = w.speed.max(240.0) * (1.0 + lens_lvl * 0.12);
        let pierce = w.get_pierce();
        let (bx, by) = self.aim_direction_to_nearest(rng);
        let base_ang = by.atan2(bx);

        self.events.push(SimEvent::PlaySfx("explosion"));
        self.events.push(SimEvent::ScreenShake {
            intensity: 0.22,
            duration: 0.04,
        });
        let cone = 0.52f32;
        let step = cone / (pellets - 1).max(1) as f32;
        for i in 0..pellets {
            let jitter = self.rng.gen_range(-0.04..=0.04);
            let ang = base_ang - cone * 0.5 + (i as f32) * step + jitter;
            let pellet_spd = spd * self.rng.gen_range(0.90..=1.10);
            let dx = ang.cos();
            let dy = ang.sin();
            self.spawn_player_projectile(
                &w.id,
                px + dx * 4.0,
                py + dy * 4.0,
                dx * pellet_spd,
                dy * pellet_spd,
                dmg,
                pierce,
                (rng * 0.78) / pellet_spd.max(40.0),
                0.0,
                true,
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn spawn_player_projectile(
        &mut self,
        weapon_id: &str,
        x: f32,
        y: f32,
        vx: f32,
        vy: f32,
        damage: f32,
        pierce: i32,
        lifetime: f32,
        homing_strength: f32,
        is_split: bool,
    ) {
        let id = self.next_proj_id;
        self.next_proj_id += 1;
        self.player_projectiles.push(PlayerProjectile {
            id,
            weapon_id: weapon_id.to_string(),
            x,
            y,
            vx,
            vy,
            radius: 5.0,
            damage,
            pierce,
            lifetime,
            homing_strength,
            is_split,
            hit_enemies: Vec::new(),
        });
    }

    fn step_projectiles(&mut self, delta: f32, data: &GameData, save: &mut SaveData) {
        let homing_range = 180.0f32;
        let max_enemy_rad = 24.0f32;
        let mut to_remove = Vec::new();
        let mut pending_hits: Vec<(usize, i32)> = Vec::new();

        for (idx, p) in self.player_projectiles.iter_mut().enumerate() {
            if p.homing_strength > 0.0 {
                let candidates = self.grid.query_entries_in_radius(p.x, p.y, homing_range);
                let mut best: Option<(f32, f32, f32)> = None;
                for c in candidates {
                    if p.hit_enemies.contains(&c.id) {
                        continue;
                    }
                    let dx = c.x - p.x;
                    let dy = c.y - p.y;
                    let d2 = dx * dx + dy * dy;
                    if best.map_or(true, |(bd, _, _)| d2 < bd) {
                        best = Some((d2, dx, dy));
                    }
                }
                if let Some((d2, dx, dy)) = best {
                    if d2 > 1e-6 {
                        let speed = (p.vx * p.vx + p.vy * p.vy).sqrt();
                        if speed > 1e-4 {
                            let inv_d = 1.0 / d2.sqrt();
                            let tvx = dx * inv_d * speed;
                            let tvy = dy * inv_d * speed;
                            let blend = (p.homing_strength * delta).clamp(0.0, 1.0);
                            let nvx = p.vx + (tvx - p.vx) * blend;
                            let nvy = p.vy + (tvy - p.vy) * blend;
                            let nmag = (nvx * nvx + nvy * nvy).sqrt();
                            if nmag > 1e-6 {
                                p.vx = nvx / nmag * speed;
                                p.vy = nvy / nmag * speed;
                            }
                        }
                    }
                }
            }

            p.x += p.vx * delta;
            p.y += p.vy * delta;
            p.lifetime -= delta;

            let mut expired = p.lifetime <= 0.0
                || p.x < 0.0
                || p.x > ARENA_WIDTH
                || p.y < 0.0
                || p.y > ARENA_HEIGHT;

            if !expired {
                let overlaps = self.grid.query_circle_entries(p.x, p.y, p.radius, max_enemy_rad);
                for target in overlaps {
                    if p.hit_enemies.contains(&target.id) {
                        continue;
                    }
                    p.hit_enemies.push(target.id);
                    pending_hits.push((idx, target.id));
                    p.pierce -= 1;
                    if p.pierce <= 0 {
                        expired = true;
                        break;
                    }
                }
            }

            if expired {
                to_remove.push(idx);
            }
        }

        // Apply damage and Starfall Barrage splitting
        let mut split_spawns = Vec::new();
        let crit = self.player.crit_chance;
        for (idx, eid) in pending_hits {
            let (px, py, dmg, wid, was_split) = {
                let p = &mut self.player_projectiles[idx];
                let ws = p.is_split;
                if p.weapon_id == "starfall_barrage" && !p.is_split {
                    p.is_split = true;
                }
                (p.x, p.y, p.damage, p.weapon_id.clone(), ws)
            };
            self.damage_target(eid, dmg, crit, px, py, 20.0, None, data, save);
            if wid == "starfall_barrage" && !was_split {
                for _ in 0..2 {
                    let ang = self.rng.gen_range(0.0..TAU);
                    split_spawns.push((px, py, ang.cos() * 220.0, ang.sin() * 220.0, dmg * 0.45));
                }
            }
        }

        for &idx in to_remove.iter().rev() {
            self.player_projectiles.swap_remove(idx);
        }
        for (x, y, vx, vy, dmg) in split_spawns {
            self.spawn_player_projectile("starfall_barrage", x, y, vx, vy, dmg, 1, 0.45, 4.0, true);
        }
    }

    fn fire_chain(&mut self, w: &WeaponInstance, data: &GameData, save: &mut SaveData) {
        let px = self.player.x;
        let py = self.player.y;
        let rng = w.get_range(self.player.area);
        let dmg = w.get_damage(self.player.might);
        let forks = w.get_projectile_count();
        let chains = w.get_pierce();
        let is_evolved = w.id == "tempest_conduit";

        let Some(first_id) = self.grid.query_nearest(px, py, rng) else {
            return;
        };

        self.events.push(SimEvent::PlaySfx("bolt"));
        let stun = if is_evolved {
            Some(("stun", 0.9, 1.0))
        } else {
            None
        };
        let crit = self.player.crit_chance;

        for _ in 0..forks {
            let mut visited = HashSet::new();
            let mut cur_x = px;
            let mut cur_y = py;
            let mut cur_id = Some(first_id);
            let mut pts = vec![(px, py)];

            for _ in 0..chains {
                let Some(eid) = cur_id else {
                    break;
                };
                if visited.contains(&eid) {
                    break;
                }
                let Some((ex, ey)) = self.get_target_pos(eid) else {
                    break;
                };
                visited.insert(eid);
                pts.push((ex, ey));
                self.damage_target(eid, dmg, crit, cur_x, cur_y, 10.0, stun, data, save);
                cur_x = ex;
                cur_y = ey;

                let candidates = self.grid.query_radius(cur_x, cur_y, 95.0);
                cur_id = candidates.into_iter().find(|cid| !visited.contains(cid));
            }

            if pts.len() >= 2 {
                self.vfx_chains.push(VfxChain {
                    points: pts,
                    color: if is_evolved {
                        [202, 240, 248, 255]
                    } else {
                        [76, 201, 240, 255]
                    },
                    life: 0.16,
                    max_life: 0.16,
                });
            }
        }
    }

    fn fire_plague_flask(&mut self, w: &WeaponInstance) {
        let px = self.player.x;
        let py = self.player.y;
        let rng = w.get_range(self.player.area);
        let count = w.get_projectile_count();
        let dmg = w.get_damage(self.player.might);
        let is_evolved = w.id == "blight_cataclysm";

        for i in 0..count {
            let mut tx = px + self.rng.gen_range((-rng * 0.7)..=(rng * 0.7));
            let mut ty = py + self.rng.gen_range((-rng * 0.7)..=(rng * 0.7));
            if i == 0 {
                if let Some(tid) = self.grid.query_nearest(px, py, rng) {
                    if let Some((ex, ey)) = self.get_target_pos(tid) {
                        tx = ex;
                        ty = ey;
                    }
                }
            }
            self.aoe_zones.push(AoeZone {
                x: tx.clamp(16.0, ARENA_WIDTH - 16.0),
                y: ty.clamp(16.0, ARENA_HEIGHT - 16.0),
                radius: (if is_evolved { 42.0 } else { 28.0 }) * self.player.area,
                dps_tick: dmg,
                tick_timer: 0.0,
                life: (if is_evolved { 4.0 } else { 3.0 }) * self.player.duration_mult,
                evolved: is_evolved,
            });
        }
    }

    fn fire_frost_nova(&mut self, w: &WeaponInstance, data: &GameData, save: &mut SaveData) {
        let px = self.player.x;
        let py = self.player.y;
        let rad = w.get_range(self.player.area);
        let dmg = w.get_damage(self.player.might);
        let crit = self.player.crit_chance;
        self.events.push(SimEvent::PlaySfx("explosion"));
        self.spawn_ring(px, py, rad, [202, 240, 248, 255], 0.35);

        let ids = self.grid.query_radius(px, py, rad);
        let slow = Some(("slow", 2.2 * self.player.duration_mult, 0.50));
        for eid in ids {
            self.damage_target(eid, dmg, crit, px, py, 25.0, slow, data, save);
        }
    }

    fn summon_turret(&mut self, w: &WeaponInstance) {
        if self.turrets.len() >= 3 {
            self.turrets.remove(0);
        }
        self.turrets.push(TurretState {
            x: self.player.x,
            y: self.player.y,
            fire_timer: 0.1,
            life: 8.0 * self.player.duration_mult,
            damage: w.get_damage(self.player.might),
            range: w.get_range(self.player.area),
        });
    }

    fn step_orbitals(&mut self, delta: f32, data: &GameData, save: &mut SaveData) {
        self.orbital_blades.clear();
        let px = self.player.x;
        let py = self.player.y;
        let area = self.player.area;
        let might = self.player.might;
        let cd_mult = self.player.cooldown_mult;
        let crit = self.player.crit_chance;

        let mut pending_hits: Vec<(i32, f32)> = Vec::new();

        for w in &mut self.weapons {
            if w.category != "orbital" {
                continue;
            }
            let count = w.get_projectile_count().max(1);
            w.orbital_angle = (w.orbital_angle + w.speed * delta) % TAU;
            let rad = w.get_range(area);
            let dmg = w.get_damage(might);
            let hit_cd = w.get_cooldown(cd_mult);

            w.orbital_hit_cd.retain(|_, v| {
                *v -= delta;
                *v > 0.0
            });

            for i in 0..count {
                let ang = w.orbital_angle + (i as f32) * (TAU / count as f32);
                let bx = px + ang.cos() * rad;
                let by = py + ang.sin() * rad;
                self.orbital_blades.push(OrbitalBlade {
                    weapon_id: w.id.clone(),
                    x: bx,
                    y: by,
                    rotation: ang + PI * 0.5,
                });
                let ids = self.grid.query_radius(bx, by, 14.0);
                for eid in ids {
                    if !w.orbital_hit_cd.contains_key(&eid) {
                        w.orbital_hit_cd.insert(eid, hit_cd);
                        pending_hits.push((eid, dmg));
                    }
                }
            }
        }

        for (eid, dmg) in pending_hits {
            self.damage_target(eid, dmg, crit, px, py, 25.0, None, data, save);
        }
    }

    fn step_aoe_zones(&mut self, delta: f32, data: &GameData, save: &mut SaveData) {
        let mut to_remove = Vec::new();
        let mut ticks: Vec<(f32, f32, f32, f32, bool)> = Vec::new();
        let mut expirations: Vec<(f32, f32, f32, f32)> = Vec::new();

        for (idx, z) in self.aoe_zones.iter_mut().enumerate() {
            z.life -= delta;
            z.tick_timer -= delta;
            if z.tick_timer <= 0.0 {
                z.tick_timer = 0.45;
                ticks.push((z.x, z.y, z.radius, z.dps_tick, z.evolved));
            }
            if z.life <= 0.0 {
                if z.evolved {
                    expirations.push((z.x, z.y, z.radius * 1.25, z.dps_tick * 2.2));
                }
                to_remove.push(idx);
            }
        }

        let crit = self.player.crit_chance;
        for (zx, zy, rad, dmg, evolved) in ticks {
            let ids = self.grid.query_radius(zx, zy, rad);
            let status = if evolved {
                Some(("armor_melt", 2.0, 2.0))
            } else {
                None
            };
            for eid in ids {
                self.damage_target(eid, dmg, crit, zx, zy, 0.0, status, data, save);
            }
        }
        for (zx, zy, rad, dmg) in expirations {
            self.damage_enemies_in_radius(zx, zy, rad, dmg, crit, 40.0, 0.0, data, save);
        }

        for &idx in to_remove.iter().rev() {
            self.aoe_zones.swap_remove(idx);
        }
    }

    fn step_turrets(&mut self, delta: f32) {
        let mut to_remove = Vec::new();
        let mut shots = Vec::new();
        let cd_mult = self.player.cooldown_mult;

        for idx in 0..self.turrets.len() {
            self.turrets[idx].life -= delta;
            if self.turrets[idx].life <= 0.0 {
                to_remove.push(idx);
                continue;
            }
            self.turrets[idx].fire_timer -= delta;
            if self.turrets[idx].fire_timer <= 0.0 {
                self.turrets[idx].fire_timer = 0.55 * cd_mult;
                let tx = self.turrets[idx].x;
                let ty = self.turrets[idx].y;
                let trange = self.turrets[idx].range;
                let tdmg = self.turrets[idx].damage;
                if let Some(tid) = self.grid.query_nearest(tx, ty, trange) {
                    if let Some((ex, ey)) = self.get_target_pos(tid) {
                        let dx = ex - tx;
                        let dy = ey - ty;
                        let d2 = dx * dx + dy * dy;
                        if d2 > 1e-6 {
                            let inv = 1.0 / d2.sqrt();
                            shots.push((tx, ty, dx * inv * 195.0, dy * inv * 195.0, tdmg));
                        }
                    }
                }
            }
        }

        for &idx in to_remove.iter().rev() {
            self.turrets.swap_remove(idx);
        }
        for (x, y, vx, vy, dmg) in shots {
            self.spawn_player_projectile("astral_bolt", x, y, vx, vy, dmg, 1, 1.1, 2.0, true);
        }
    }

    // ------------------------------------------------------------------------
    // Wave Director & Spawning
    // ------------------------------------------------------------------------

    fn is_royal_duel_active(&self) -> bool {
        self.bosses.iter().any(|b| {
            !b.is_dead && matches!(b.boss_id.as_str(), "the_prince" | "the_king" | "h4ck3r")
        })
    }

    fn stage_difficulty(&self) -> (f32, f32) {
        match self.stage_id.as_str() {
            "forgotten_forest" => (0.90, 0.92),
            "ancient_ruins" => (1.02, 0.97),
            "volcanic_wasteland" => (1.12, 1.01),
            "frozen_ruins" => (1.20, 1.04),
            "corrupted_temple" => (1.28, 1.07),
            "the_kingdom" => (1.35, 1.10),
            _ => (1.0, 1.0),
        }
    }

    pub fn evaluate_wave(&mut self, active_enemies: i32, max_enemies: i32) -> (i32, f32, f32, f32, Option<&'static str>) {
        let t = self.run_elapsed.max(0.0);
        let minutes = t / 60.0;

        let hp_mult = 1.0 + minutes * 0.16 + minutes * minutes * 0.025;
        let speed_mult = (1.0 + minutes * 0.05).min(1.60);
        let spawn_mult = match self.stage_id.as_str() {
            "forgotten_forest" => 0.85,
            "ancient_ruins" => 0.95,
            "volcanic_wasteland" => 1.02,
            "frozen_ruins" => 1.08,
            "corrupted_temple" => 1.14,
            "the_kingdom" => 1.20,
            _ => 1.0,
        };
        let elite_chance = if t < 60.0 {
            0.0
        } else {
            ((0.03 + (minutes - 1.0) * 0.025) * spawn_mult).clamp(0.0, 0.35)
        };
        let desired_batch = ((2.0 + minutes * 3.0 + minutes * minutes * 0.12) * 0.75 * spawn_mult).round() as i32;
        let available_slots = (max_enemies - active_enemies).max(0);
        let spawn_count = desired_batch.min(available_slots);

        let boss_trigger = if t >= 600.0 && !self.triggered_wave_bosses[2] {
            self.triggered_wave_bosses[2] = true;
            Some("archon_of_ashes")
        } else if t >= 360.0 && !self.triggered_wave_bosses[1] {
            self.triggered_wave_bosses[1] = true;
            Some("void_harbinger")
        } else if t >= 180.0 && !self.triggered_wave_bosses[0] {
            self.triggered_wave_bosses[0] = true;
            Some("void_harbinger")
        } else {
            None
        };

        (spawn_count, elite_chance, hp_mult, speed_mult, boss_trigger)
    }

    fn step_wave_director(&mut self, delta: f32, data: &GameData) {
        if self.simulation_no_autospawn || self.is_royal_duel_active() {
            return;
        }
        self.chest_timer -= delta;
        if self.chest_timer <= 0.0 {
            self.chest_timer = self.rng.gen_range(60.0..=180.0);
            if self.rng.gen::<f32>() < 0.65 {
                let ang = self.rng.gen_range(0.0..TAU);
                let dist = self.rng.gen_range(140.0..=220.0);
                let cx = (self.player.x + ang.cos() * dist).clamp(32.0, ARENA_WIDTH - 32.0);
                let cy = (self.player.y + ang.sin() * dist).clamp(32.0, ARENA_HEIGHT - 32.0);
                self.spawn_pickup(PickupKind::Chest, cx, cy, 25);
            }
        }

        self.wave_timer -= delta;
        if self.wave_timer > 0.0 {
            return;
        }
        self.wave_timer = 0.85;

        let active = self.enemies.len() as i32;
        let (spawn_count, elite_chance, hp_mult, speed_mult, boss_trigger) =
            self.evaluate_wave(active, MAX_ENEMIES as i32);

        if let Some(trigger_key) = boss_trigger {
            if !self.spawned_boss_keys.contains(trigger_key) {
                self.spawned_boss_keys.insert(trigger_key.to_string());
                let boss_id = if trigger_key == "archon_of_ashes" {
                    data.stages
                        .get(&self.stage_id)
                        .map(|s| s.boss_id.clone())
                        .unwrap_or_else(|| "archon_of_ashes".to_string())
                } else {
                    "void_harbinger".to_string()
                };
                self.spawn_boss(&boss_id, hp_mult, data);
            }
        }

        let (diff_hp, diff_spd) = self.stage_difficulty();
        let mut effective_count = spawn_count;
        if self.stage_id == "the_kingdom" {
            let t = (self.run_elapsed / 360.0).clamp(0.0, 1.0);
            let kingdom_ramp = 0.25 + (0.75 - 0.25) * t;
            effective_count = ((spawn_count as f32) * kingdom_ramp).ceil().max(1.0) as i32;
        }

        for _ in 0..effective_count {
            let eid = self.pick_enemy_for_time(elite_chance);
            let (sx, sy) = self.pick_spawn_position_around_player();
            self.spawn_enemy(eid, sx, sy, hp_mult * diff_hp, speed_mult * diff_spd, data);
        }
    }

    fn pick_enemy_for_time(&mut self, elite_chance: f32) -> &'static str {
        if self.rng.gen::<f32>() < elite_chance {
            return match self.stage_id.as_str() {
                "the_kingdom" => "castle_deflector",
                "ancient_ruins" | "frozen_ruins" => "aegis_construct",
                "volcanic_wasteland" | "forgotten_forest" => "obsidian_golem",
                _ => "dread_knight",
            };
        }

        let elapsed = self.run_elapsed;
        let mut pool: Vec<&'static str> = match self.stage_id.as_str() {
            "the_kingdom" => {
                let mut v = vec!["castle_warrior", "castle_archer"];
                if elapsed >= 30.0 {
                    v.push("castle_deflector");
                }
                if elapsed >= 120.0 {
                    v.push("dread_knight");
                }
                v
            }
            "ancient_ruins" => {
                let mut v = vec!["aegis_construct", "cult_acolyte"];
                if elapsed >= 30.0 {
                    v.push("obsidian_golem");
                }
                if elapsed >= 60.0 {
                    v.push("rift_spitter");
                }
                v
            }
            "volcanic_wasteland" => {
                let mut v = vec!["volatile_husk", "obsidian_golem"];
                if elapsed >= 30.0 {
                    v.push("rift_spitter");
                }
                if elapsed >= 90.0 {
                    v.push("dread_knight");
                }
                v
            }
            "frozen_ruins" => {
                let mut v = vec!["shadow_stalker", "aegis_construct"];
                if elapsed >= 30.0 {
                    v.push("cult_acolyte");
                }
                if elapsed >= 60.0 {
                    v.push("obsidian_golem");
                }
                v
            }
            "corrupted_temple" => {
                let mut v = vec!["cult_acolyte", "volatile_husk"];
                if elapsed >= 30.0 {
                    v.push("rift_spitter");
                }
                if elapsed >= 60.0 {
                    v.push("aegis_construct");
                }
                if elapsed >= 120.0 {
                    v.push("dread_knight");
                }
                v
            }
            _ => {
                let mut v = vec!["void_mite", "shadow_stalker"];
                if elapsed >= 30.0 {
                    v.push("rift_spitter");
                }
                if elapsed >= 60.0 {
                    v.push("obsidian_golem");
                }
                v
            }
        };
        let idx = self.rng.gen_range(0..pool.len());
        pool.swap_remove(idx)
    }

    fn pick_spawn_position_around_player(&mut self) -> (f32, f32) {
        let ang = self.rng.gen_range(0.0..TAU);
        let dist = self.rng.gen_range(260.0..=320.0);
        let x = (self.player.x + ang.cos() * dist).clamp(24.0, ARENA_WIDTH - 24.0);
        let y = (self.player.y + ang.sin() * dist).clamp(24.0, ARENA_HEIGHT - 24.0);
        (x, y)
    }

    fn pick_offscreen_corner_positions(&mut self, count: usize, min_dist: f32) -> Vec<(f32, f32)> {
        let px = self.player.x;
        let py = self.player.y;
        let req_dist = min_dist.max(360.0);
        let mut dirs = [
            0.25 * PI,
            0.75 * PI,
            1.25 * PI,
            1.75 * PI,
        ];
        for i in (1..dirs.len()).rev() {
            let j = self.rng.gen_range(0..=i);
            dirs.swap(i, j);
        }

        let mut out = Vec::with_capacity(count);
        for base_ang in dirs {
            if out.len() >= count {
                break;
            }
            let ang = base_ang + self.rng.gen_range(-0.22..=0.22);
            let dist = self.rng.gen_range((req_dist + 5.0)..=(req_dist + 65.0));
            let sx = px + ang.cos() * dist;
            let sy = py + ang.sin() * dist;
            if (24.0..=(ARENA_WIDTH - 24.0)).contains(&sx)
                && (24.0..=(ARENA_HEIGHT - 24.0)).contains(&sy)
                && (sx - px).hypot(sy - py) >= req_dist
            {
                out.push((sx, sy));
            }
        }

        if out.len() < count {
            let corner_x = if px < ARENA_WIDTH * 0.5 {
                ARENA_WIDTH - 32.0
            } else {
                32.0
            };
            let corner_y = if py < ARENA_HEIGHT * 0.5 {
                ARENA_HEIGHT - 32.0
            } else {
                32.0
            };
            let base_ang = (corner_y - py).atan2(corner_x - px);
            let mut attempt = 0;
            while out.len() < count {
                let spread = ((attempt as f32) - 0.5) * 0.45;
                let ang = base_ang + spread;
                let dist = self.rng.gen_range((req_dist + 10.0)..=(req_dist + 60.0));
                let sx = px + ang.cos() * dist;
                let sy = py + ang.sin() * dist;
                if (24.0..=(ARENA_WIDTH - 24.0)).contains(&sx)
                    && (24.0..=(ARENA_HEIGHT - 24.0)).contains(&sy)
                    && (sx - px).hypot(sy - py) >= req_dist
                {
                    out.push((sx, sy));
                } else {
                    let jitter_x = if attempt % 2 == 0 {
                        0.0
                    } else if corner_x < ARENA_WIDTH * 0.5 {
                        24.0
                    } else {
                        -24.0
                    };
                    out.push((
                        (corner_x + jitter_x).clamp(24.0, ARENA_WIDTH - 24.0),
                        corner_y.clamp(24.0, ARENA_HEIGHT - 24.0),
                    ));
                }
                attempt += 1;
            }
        }
        out
    }

    pub fn spawn_mini_majin_sonic(
        &mut self,
        x: f32,
        y: f32,
        data: &GameData,
    ) -> Option<i32> {
        if self.enemies.len() >= MAX_ENEMIES {
            return None;
        }
        let spawned_id = if let Some(sim_id) = self.spawn_enemy("mini_majin", x, y, 1.0, 1.0, data) {
            if let Some(unit) = self.enemies.iter_mut().find(|e| e.sim_id == sim_id) {
                unit.hp = 80.0;
                unit.max_hp = 80.0;
                unit.ai_type = 0;
            }
            sim_id
        } else {
            let sim_id = self.next_sim_id;
            self.next_sim_id += 1;
            let dmg_mult = 0.80 * (1.0 + 0.05 * (self.run_elapsed / 60.0).floor());
            self.enemies.push(EnemyUnit {
                sim_id,
                archetype_id: "mini_majin".to_string(),
                archetype: "boss_troop".to_string(),
                ai_type: 0,
                x: x.clamp(9.0, ARENA_WIDTH - 9.0),
                y: y.clamp(9.0, ARENA_HEIGHT - 9.0),
                max_hp: 80.0,
                hp: 80.0,
                base_speed: 88.0,
                current_speed: 88.0,
                damage: 16.0 * dmg_mult,
                armor: 0.0,
                radius: 9.0,
                xp_value: 5,
                is_shielded: false,
                facing_x: if self.player.x >= x { 1.0 } else { -1.0 },
                slow_timer: 0.0,
                slow_factor: 1.0,
                stun_timer: 0.0,
                bleed_timer: 0.0,
                bleed_dps: 0.0,
                armor_melt: 0.0,
                hit_flash_timer: 0.0,
                action_timer: self.rng.gen_range(1.2..=2.8),
                anim_timer: self.rng.gen_range(0.0..=0.2),
                anim_frame: 0,
                sprite_base: "assets/svg/enemies/majin_sonic".to_string(),
            });
            sim_id
        };
        self.spawn_ring(x, y, 28.0, [148, 112, 250, 217], 0.25);
        Some(spawned_id)
    }

    pub fn spawn_enemy(
        &mut self,
        enemy_id: &str,
        x: f32,
        y: f32,
        hp_mult: f32,
        speed_mult: f32,
        data: &GameData,
    ) -> Option<i32> {
        if self.enemies.len() >= MAX_ENEMIES {
            return None;
        }
        let cfg = data.enemies.get(enemy_id)?;
        let sim_id = self.next_sim_id;
        self.next_sim_id += 1;

        let max_hp = cfg.hp * hp_mult;
        let base_speed = cfg.speed * speed_mult;
        let dmg_mult = 0.80 * (1.0 + 0.05 * (self.run_elapsed / 60.0).floor());
        let damage = cfg.damage * (1.0 + (hp_mult - 1.0) * 0.25) * dmg_mult;

        self.enemies.push(EnemyUnit {
            sim_id,
            archetype_id: cfg.id.clone(),
            archetype: cfg.archetype.clone(),
            ai_type: cfg.ai_type,
            x: x.clamp(cfg.radius, ARENA_WIDTH - cfg.radius),
            y: y.clamp(cfg.radius, ARENA_HEIGHT - cfg.radius),
            max_hp,
            hp: max_hp,
            base_speed,
            current_speed: base_speed,
            damage,
            armor: cfg.armor,
            radius: cfg.radius.max(1.0),
            xp_value: cfg.xp_value,
            is_shielded: cfg.archetype == "shielded",
            facing_x: 1.0,
            slow_timer: 0.0,
            slow_factor: 1.0,
            stun_timer: 0.0,
            bleed_timer: 0.0,
            bleed_dps: 0.0,
            armor_melt: 0.0,
            hit_flash_timer: 0.0,
            action_timer: self.rng.gen_range(1.2..=2.8),
            anim_timer: self.rng.gen_range(0.0..=0.2),
            anim_frame: 0,
            sprite_base: strip_res_prefix(&cfg.sprite).to_string(),
        });
        Some(sim_id)
    }

    pub fn spawn_boss(&mut self, boss_id: &str, hp_mult: f32, data: &GameData) -> Option<i32> {
        let cfg = data.enemies.get(boss_id);
        let (name, base_hp, base_speed, base_damage, armor, radius, xp_value, sprite_base) =
            if let Some(c) = cfg {
                (
                    c.name.clone(),
                    c.hp,
                    c.speed,
                    c.damage,
                    c.armor,
                    c.radius,
                    c.xp_value,
                    strip_res_prefix(&c.sprite).to_string(),
                )
            } else {
                match boss_id {
                    "h4ck3r" => (
                        "H4ck3r".to_string(),
                        15500.0,
                        82.0,
                        46.0,
                        8.0,
                        22.0,
                        500,
                        "assets/svg/bosses/h4ck3r".to_string(),
                    ),
                    "majin_sonic" => (
                        "Majin Sonic".to_string(),
                        9500.0,
                        70.0,
                        25.0,
                        3.0,
                        22.0,
                        250,
                        "assets/svg/enemies/majin_sonic".to_string(),
                    ),
                    "origin_x_majin" => (
                        "Origin X Majin".to_string(),
                        16000.0,
                        80.0,
                        34.0,
                        5.0,
                        22.0,
                        350,
                        "assets/svg/enemies/majin_origin_x".to_string(),
                    ),
                    _ => return None,
                }
            };

        if boss_id == "h4ck3r" {
            self.is_hacker_fight = true;
            if self.secret_boss_id.is_none() {
                self.secret_boss_id = Some("h4ck3r".to_string());
            }
            self.player.max_hp = 700.0;
            self.player.heal(700.0);
        }

        let sim_id = self.next_sim_id;
        self.next_sim_id += 1;
        let (sx, sy) = self.pick_spawn_position_around_player();
        let max_hp = base_hp * hp_mult * 1.25;
        let speed = base_speed * 1.08;
        let damage = base_damage * 1.15;

        let mut ally_prince = None;
        if boss_id == "h4ck3r" {
            ally_prince = Some(AllyNpc {
                id: "the_prince".to_string(),
                x: (self.player.x - 42.0).clamp(24.0, ARENA_WIDTH - 24.0),
                y: (self.player.y - 20.0).clamp(24.0, ARENA_HEIGHT - 24.0),
                flip_h: false,
                hit_flash_timer: 0.0,
            });
            self.events.push(SimEvent::BossMessage(
                "THE PRINCE: I'll help you take down this anomaly!".to_string(),
            ));
        }

        let is_origin_x = boss_id == "origin_x_majin";
        if is_origin_x {
            self.events.push(SimEvent::BossMessage(
                "ORIGIN X MAJIN: BEYOND INFINITY...".to_string(),
            ));
            self.events.push(SimEvent::MajinQuoteSvg(
                "assets/svg/ui/majin_quote_origin_x.svg".to_string(),
            ));
            self.events.push(SimEvent::ScreenShake {
                intensity: 10.0,
                duration: 0.70,
            });
            self.spawn_ring(sx, sy, 78.0, [36, 87, 245, 230], 0.34);
        }

        self.bosses.push(BossState {
            sim_id,
            boss_id: boss_id.to_string(),
            boss_name: name.clone(),
            x: sx,
            y: sy,
            max_hp,
            hp: max_hp,
            speed,
            damage,
            armor,
            radius,
            xp_value,
            phase: 1,
            is_dead: false,
            flip_h: false,
            sprite_base,
            anim_timer: 0.0,
            anim_frame: 0,
            sprite_offset_x: 0.0,
            sprite_offset_y: 0.0,
            sprite_offset_timer: 0.0,
            spin_rotation: 0.0,
            attack_timer: 2.2,
            attack_pattern_idx: 0,
            telegraph: None,
            dash_timer: 0.0,
            dash_vx: 0.0,
            dash_vy: 0.0,
            block_timer: 0.0,
            deflect_cd_timer: 0.0,
            hit_flash_timer: 0.0,
            troop_timer: 20.0,
            hacker_regen_timer: 2.0,
            pulse_blink_timer: 1.5,
            timer_range_timer: 4.5,
            lag_range_timer: 6.0,
            backtrack_timer: 7.5,
            backtrack_saved_pos: None,
            reverse_controls_timer: 0.0,
            ban_triggered: false,
            pending_king_ally_timer: None,
            ally_prince,
            ally_king: None,
            ally_fire_timer: 1.0,
            hacker_aura_angle: 0.0,
            origin_intro_playing: is_origin_x,
            origin_intro_timer: if is_origin_x { 0.85 } else { 0.0 },
            origin_aura_active: false,
            origin_aura_angle: 0.0,
            majin_clones: Vec::new(),
            majin_afterimages: Vec::new(),
            majin_note_beats_left: 0,
            majin_note_beat_idx: 0,
            majin_note_beat_timer: 0.0,
            majin_spiral_beats_left: 0,
            majin_spiral_beat_idx: 0,
            majin_spiral_beat_timer: 0.0,
        });

        self.events.push(SimEvent::PlaySfx("boss_spawn"));
        self.events.push(SimEvent::BossSpawned {
            boss_id: boss_id.to_string(),
            boss_name: name,
            max_hp,
        });
        Some(sim_id)
    }

    // ------------------------------------------------------------------------
    // Enemy AI, Behaviors & Damage
    // ------------------------------------------------------------------------

    fn rebuild_enemy_grid(&mut self) {
        self.grid.clear();
        for e in &self.enemies {
            self.grid.insert(e.sim_id, e.x, e.y, e.radius);
        }
        for b in &self.bosses {
            if !b.is_dead {
                self.grid.insert(b.sim_id, b.x, b.y, b.radius);
            }
        }
    }

    fn get_target_pos(&self, sim_id: i32) -> Option<(f32, f32)> {
        if let Some(e) = self.enemies.iter().find(|e| e.sim_id == sim_id) {
            return Some((e.x, e.y));
        }
        if let Some(b) = self.bosses.iter().find(|b| b.sim_id == sim_id && !b.is_dead) {
            return Some((b.x, b.y));
        }
        None
    }

    fn step_enemies(&mut self, delta: f32, _data: &GameData, save: &mut SaveData) {
        let px = self.player.x;
        let py = self.player.y;
        let royal_flee = !self.is_hacker_fight && self.is_royal_duel_active();

        let mut next_positions = Vec::with_capacity(self.enemies.len());
        for e in &self.enemies {
            if royal_flee && e.archetype_id != "mini_prince" {
                let dx = e.x - px;
                let dy = e.y - py;
                let d2 = dx * dx + dy * dy;
                let (ax, ay) = if d2 > 1.0 {
                    let inv = 1.0 / d2.sqrt();
                    (dx * inv, dy * inv)
                } else {
                    (1.0, 0.0)
                };
                next_positions.push((e.x + ax * 160.0 * delta, e.y + ay * 160.0 * delta, ax));
                continue;
            }

            let spd = e.current_speed;
            let (dir_x, dir_y) = desired_direction(e, px, py);
            let sep_query_r = e.radius * 2.5 + 10.0;
            let neighbors = self.grid.query_entries_in_radius(e.x, e.y, sep_query_r);
            let mut sep_x = 0.0f32;
            let mut sep_y = 0.0f32;
            for n in neighbors {
                if n.id == e.sim_id {
                    continue;
                }
                let dx = e.x - n.x;
                let dy = e.y - n.y;
                let d2 = dx * dx + dy * dy;
                let desired_sep = e.radius + n.radius + 2.0;
                if d2 < desired_sep * desired_sep {
                    if d2 > 1e-6 {
                        let d = d2.sqrt();
                        let weight = (desired_sep - d) / desired_sep;
                        sep_x += (dx / d) * weight;
                        sep_y += (dy / d) * weight;
                    } else {
                        let angle = (e.sim_id as f32) * 1.618_034;
                        sep_x += angle.cos();
                        sep_y += angle.sin();
                    }
                }
            }

            let mut vx = dir_x * spd + sep_x * (spd * 1.6);
            let mut vy = dir_y * spd + sep_y * (spd * 1.6);
            let mag2 = vx * vx + vy * vy;
            if mag2 > spd * spd && mag2 > 1e-6 {
                let scale = spd / mag2.sqrt();
                vx *= scale;
                vy *= scale;
            }

            let nx = (e.x + vx * delta).clamp(e.radius, ARENA_WIDTH - e.radius);
            let ny = (e.y + vy * delta).clamp(e.radius, ARENA_HEIGHT - e.radius);
            let to_px = px - nx;
            let fx = if to_px.abs() > 0.5 {
                if to_px >= 0.0 { 1.0 } else { -1.0 }
            } else {
                e.facing_x
            };
            next_positions.push((nx, ny, fx));
        }

        let mut despawn_indices = Vec::new();
        let mut contact_damage = 0.0f32;
        for (idx, (e, (nx, ny, fx))) in self.enemies.iter_mut().zip(next_positions).enumerate() {
            e.x = nx;
            e.y = ny;
            e.facing_x = fx;

            if e.hit_flash_timer > 0.0 {
                e.hit_flash_timer = (e.hit_flash_timer - delta).max(0.0);
            }
            e.anim_timer += delta;
            if e.anim_timer >= 0.22 {
                e.anim_timer -= 0.22;
                e.anim_frame = (e.anim_frame + 1) % 8;
            }

            let dx = e.x - px;
            let dy = e.y - py;
            if royal_flee && e.archetype_id != "mini_prince" && dx * dx + dy * dy > 360.0 * 360.0 {
                despawn_indices.push(idx);
            } else {
                let contact_r = e.radius + 7.0;
                if dx * dx + dy * dy <= contact_r * contact_r {
                    contact_damage = contact_damage.max(e.damage);
                }
            }
        }

        for &idx in despawn_indices.iter().rev() {
            self.enemies.swap_remove(idx);
        }
        if contact_damage > 0.0 {
            self.damage_player(contact_damage, save);
        }
    }

    fn step_enemy_behaviors(&mut self, delta: f32, data: &GameData, save: &mut SaveData) {
        let px = self.player.x;
        let py = self.player.y;
        let mut to_kill = Vec::new();
        let mut proj_spawns = Vec::new();
        let mut minion_spawns = Vec::new();

        for e in &mut self.enemies {
            let mut speed_dirty = false;
            if e.slow_timer > 0.0 {
                e.slow_timer = (e.slow_timer - delta).max(0.0);
                if e.slow_timer <= 0.0 {
                    e.slow_factor = 1.0;
                    speed_dirty = true;
                }
            }
            if e.stun_timer > 0.0 {
                e.stun_timer = (e.stun_timer - delta).max(0.0);
                speed_dirty = true;
            }
            if e.bleed_timer > 0.0 {
                e.bleed_timer = (e.bleed_timer - delta).max(0.0);
                e.hp -= e.bleed_dps * delta;
                if e.hp <= 0.0 {
                    to_kill.push(e.sim_id);
                    continue;
                }
            }
            if speed_dirty {
                e.current_speed = e.get_effective_speed();
            }
            if e.stun_timer > 0.0 {
                e.current_speed = 0.0;
                continue;
            }

            e.action_timer -= delta;
            if e.action_timer > 0.0 {
                continue;
            }

            match e.archetype_id.as_str() {
                "rift_spitter" | "castle_archer" => {
                    let is_archer = e.archetype_id == "castle_archer";
                    e.action_timer = if is_archer { 2.5 } else { 2.8 };
                    let dx = px - e.x;
                    let dy = py - e.y;
                    let dist = (dx * dx + dy * dy).sqrt();
                    let max_r = if is_archer { 200.0 } else { 180.0 };
                    if dist <= max_r && dist > 16.0 {
                        let mut ang = dy.atan2(dx);
                        if self.rng.gen::<f32>() < 0.12 {
                            let sign = if self.rng.gen_bool(0.5) { 1.0 } else { -1.0 };
                            ang += self.rng.gen_range(22.0f32..=42.0f32).to_radians() * sign;
                        }
                        let spd = if is_archer { 145.0 } else { 118.0 };
                        let sprite = if is_archer {
                            "assets/svg/projectiles/medieval_arrow.svg"
                        } else {
                            "assets/svg/projectiles/enemy_rift_proj.svg"
                        };
                        proj_spawns.push((e.x, e.y, ang.cos() * spd, ang.sin() * spd, e.damage, sprite));
                    }
                }
                "castle_deflector" => {
                    e.action_timer = 3.5;
                    e.armor = e.armor.max(8.0);
                }
                "cult_acolyte" => {
                    e.action_timer = 5.5;
                    for _ in 0..2 {
                        let ox = self.rng.gen_range(-18.0..=18.0);
                        let oy = self.rng.gen_range(-18.0..=18.0);
                        minion_spawns.push(("void_mite", e.x + ox, e.y + oy));
                    }
                }
                "castle_warrior" => {
                    e.action_timer = 2.8;
                    e.current_speed = e.get_effective_speed() * 1.55;
                }
                "mini_prince" => {
                    e.action_timer = 2.6;
                    e.current_speed = e.get_effective_speed() * 1.60;
                }
                "dread_knight" => {
                    e.action_timer = 3.2;
                    e.current_speed = e.get_effective_speed() * 1.65;
                }
                _ => {
                    e.action_timer = 3.0;
                }
            }
        }

        for (x, y, vx, vy, dmg, sprite) in proj_spawns {
            self.spawn_enemy_projectile(x, y, vx, vy, dmg, sprite);
        }
        for (eid, x, y) in minion_spawns {
            self.spawn_enemy(eid, x, y, 1.0, 1.0, data);
        }
        for sim_id in to_kill {
            self.kill_enemy(sim_id, data, save);
        }
    }

    pub fn spawn_enemy_projectile(
        &mut self,
        x: f32,
        y: f32,
        vx: f32,
        vy: f32,
        damage: f32,
        sprite_path: &str,
    ) {
        if self.enemy_projectiles.len() >= MAX_ENEMY_PROJECTILES {
            return;
        }
        let sprite = if sprite_path.is_empty() {
            "assets/svg/projectiles/enemy_rift_proj.svg".to_string()
        } else {
            strip_res_prefix(sprite_path).to_string()
        };
        self.enemy_projectiles.push(EnemyProjectile {
            x,
            y,
            vx,
            vy,
            damage,
            life: 3.2,
            sprite_path: sprite,
        });
    }

    fn step_enemy_projectiles(&mut self, delta: f32, save: &mut SaveData) {
        let px = self.player.x;
        let py = self.player.y;
        let mut to_remove = Vec::new();
        let mut hit_damages = Vec::new();

        for (idx, p) in self.enemy_projectiles.iter_mut().enumerate() {
            p.life -= delta;
            p.x += p.vx * delta;
            p.y += p.vy * delta;
            if p.life <= 0.0
                || p.x < 0.0
                || p.x > ARENA_WIDTH
                || p.y < 0.0
                || p.y > ARENA_HEIGHT
            {
                to_remove.push(idx);
                continue;
            }
            let dx = p.x - px;
            let dy = p.y - py;
            if dx * dx + dy * dy <= 9.0 * 9.0 {
                hit_damages.push(p.damage);
                to_remove.push(idx);
            }
        }

        for &idx in to_remove.iter().rev() {
            self.enemy_projectiles.swap_remove(idx);
        }
        for dmg in hit_damages {
            self.damage_player(dmg, save);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn compute_damage(
        &mut self,
        base_damage: f32,
        crit_chance: f32,
        crit_mult: f32,
        target_armor: f32,
        is_shielded: bool,
        hit_from_front: bool,
    ) -> (f32, bool) {
        if base_damage <= 0.0 {
            return (0.0, false);
        }
        let clamped_crit = crit_chance.clamp(0.0, 1.0);
        let is_crit = clamped_crit > 0.0 && self.rng.gen::<f32>() < clamped_crit;
        let mut dmg = if is_crit {
            base_damage * crit_mult.max(1.0)
        } else {
            base_damage
        };
        if is_shielded && hit_from_front {
            dmg *= 0.5;
        }
        dmg = (dmg - target_armor.max(0.0)).max(1.0);
        (dmg, is_crit)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn damage_target(
        &mut self,
        sim_id: i32,
        base_damage: f32,
        crit_chance: f32,
        source_x: f32,
        source_y: f32,
        knockback: f32,
        status: Option<(&str, f32, f32)>,
        data: &GameData,
        save: &mut SaveData,
    ) -> bool {
        if let Some(boss_idx) = self
            .bosses
            .iter()
            .position(|b| b.sim_id == sim_id && !b.is_dead)
        {
            let armor = self.bosses[boss_idx].armor;
            let (dmg, is_crit) = self.compute_damage(base_damage, crit_chance, 1.75, armor, false, false);
            self.run_damage_dealt += dmg;
            if is_crit && dmg >= 35.0 {
                self.trigger_hitstop(0.020);
            }
            let bx = self.bosses[boss_idx].x;
            let by = self.bosses[boss_idx].y;
            if is_crit {
                self.spawn_ring(bx, by, 22.0, [255, 220, 90, 180], 0.18);
            }
            self.spawn_damage_number(bx, by, dmg, is_crit, save);
            self.damage_boss_idx(boss_idx, dmg, data, save);
            return self.bosses.get(boss_idx).map_or(true, |b| b.is_dead);
        }

        let Some(idx) = self.enemies.iter().position(|e| e.sim_id == sim_id) else {
            return false;
        };

        let (ex, ey, facing_x, is_shielded, eff_armor) = {
            let e = &self.enemies[idx];
            (e.x, e.y, e.facing_x, e.is_shielded, e.get_effective_armor())
        };

        let hit_dx = ex - source_x;
        let hit_dy = ey - source_y;
        let hit_d2 = hit_dx * hit_dx + hit_dy * hit_dy;
        let hit_from_front =
            is_shielded && hit_d2 > 0.01 && ((source_x - ex) * facing_x) > 0.0;

        let (dmg, is_crit) =
            self.compute_damage(base_damage, crit_chance, 1.75, eff_armor, is_shielded, hit_from_front);

        self.run_damage_dealt += dmg;
        if is_crit && dmg >= 35.0 {
            self.trigger_hitstop(0.020);
        }

        let killed = {
            let e = &mut self.enemies[idx];
            e.hp -= dmg;
            e.hit_flash_timer = 0.11;
            if let Some((stype, sdur, spot)) = status {
                e.apply_status(stype, sdur, spot);
                if matches!(stype, "slow" | "stun") {
                    e.current_speed = e.get_effective_speed();
                }
            }
            if knockback > 0.0 && hit_d2 > 0.01 {
                let d = hit_d2.sqrt();
                let kb_mult = if is_crit { 1.35 } else { 1.0 };
                let push = (knockback * 0.15 * kb_mult).min(20.0);
                e.x = (e.x + (hit_dx / d) * push).clamp(16.0, ARENA_WIDTH - 16.0);
                e.y = (e.y + (hit_dy / d) * push).clamp(16.0, ARENA_HEIGHT - 16.0);
            }
            e.hp <= 0.0
        };

        if is_crit {
            self.spawn_ring(ex, ey, 18.0, [255, 220, 90, 180], 0.16);
        }
        self.spawn_damage_number(ex, ey, dmg, is_crit, save);
        if killed {
            self.kill_enemy(sim_id, data, save);
        }
        killed
    }

    #[allow(clippy::too_many_arguments)]
    pub fn damage_enemies_in_radius(
        &mut self,
        cx: f32,
        cy: f32,
        radius: f32,
        base_damage: f32,
        crit_chance: f32,
        knockback: f32,
        stun_dur: f32,
        data: &GameData,
        save: &mut SaveData,
    ) {
        let ids = self.grid.query_radius(cx, cy, radius);
        let status = if stun_dur > 0.0 {
            Some(("stun", stun_dur, 1.0))
        } else {
            None
        };
        for id in ids {
            self.damage_target(id, base_damage, crit_chance, cx, cy, knockback, status, data, save);
        }
    }

    fn kill_enemy(&mut self, sim_id: i32, data: &GameData, save: &mut SaveData) {
        let Some(idx) = self.enemies.iter().position(|e| e.sim_id == sim_id) else {
            return;
        };
        let u = self.enemies.swap_remove(idx);

        self.run_kills += 1;
        self.on_player_enemy_killed();

        if u.archetype_id == "volatile_husk" {
            self.events.push(SimEvent::PlaySfx("explosion"));
            let dx = self.player.x - u.x;
            let dy = self.player.y - u.y;
            if dx * dx + dy * dy <= 32.0 * 32.0 {
                self.damage_player(u.damage, save);
            }
            let nearby = self.grid.query_radius(u.x, u.y, 36.0);
            for nid in nearby {
                if nid != sim_id {
                    self.damage_target(nid, 24.0, 0.0, u.x, u.y, 0.0, None, data, save);
                }
            }
        }

        self.spawn_xp_pickup(u.x, u.y, u.xp_value);
        let roll = self.rng.gen::<f32>();
        if roll < 0.035 {
            self.spawn_pickup(PickupKind::HealthOrb, u.x + 6.0, u.y, 15);
        } else if roll < 0.09 {
            let shards = self.rng.gen_range(1..=3);
            self.spawn_pickup(PickupKind::VoidShard, u.x - 6.0, u.y, shards);
        }
    }

    fn on_player_enemy_killed(&mut self) {
        self.player.base_kill_heal_counter += 1;
        if self.stage_id == "the_kingdom" {
            let k_req = if self.run_elapsed >= 300.0 { 2 } else { 3 };
            if self.player.base_kill_heal_counter >= k_req
                || (self.player.base_kill_heal_counter >= 1 && self.rng.gen::<f32>() < 0.25)
            {
                self.player.base_kill_heal_counter = 0;
                self.player.heal(0.5);
            }
        } else {
            let req = if self.run_elapsed >= 300.0 { 4 } else { 6 };
            if self.player.base_kill_heal_counter >= req {
                self.player.base_kill_heal_counter = 0;
                self.player.heal(0.75);
            }
        }

        if self.player.vampiric_level > 0 {
            self.player.vampiric_kill_counter += 1;
            let threshold = (16 - self.player.vampiric_level * 2).max(6);
            if self.player.vampiric_kill_counter >= threshold {
                self.player.vampiric_kill_counter = 0;
                self.player.heal(1.0);
            }
        }
    }

    // ------------------------------------------------------------------------
    // Pickups
    // ------------------------------------------------------------------------

    pub fn spawn_pickup(&mut self, kind: PickupKind, x: f32, y: f32, value: i32) {
        if self.pickups.len() >= MAX_PICKUPS {
            return;
        }
        self.pickups.push(Pickup {
            kind,
            x: x.clamp(12.0, ARENA_WIDTH - 12.0),
            y: y.clamp(12.0, ARENA_HEIGHT - 12.0),
            value,
            magnetized: false,
            speed: 60.0,
        });
    }

    pub fn spawn_xp_pickup(&mut self, x: f32, y: f32, xp_amount: i32) {
        let kind = if xp_amount >= 25 {
            PickupKind::XpPurple
        } else if xp_amount >= 5 {
            PickupKind::XpGreen
        } else {
            PickupKind::XpBlue
        };
        self.spawn_pickup(kind, x, y, xp_amount);
    }

    pub fn count_active_pickups(&self, kind: PickupKind) -> usize {
        self.pickups.iter().filter(|p| p.kind == kind).count()
    }

    pub fn magnetize_all_pickups(&mut self) {
        for p in &mut self.pickups {
            p.magnetized = true;
            p.speed = p.speed.max(220.0);
        }
    }

    fn step_pickups(&mut self, delta: f32, data: &GameData, save: &mut SaveData) {
        let px = self.player.x;
        let py = self.player.y;
        let pull_r2 = self.player.pickup_radius * self.player.pickup_radius;
        let collect_r2 = 12.0 * 12.0;

        let mut collected = Vec::new();
        for idx in (0..self.pickups.len()).rev() {
            let p = &mut self.pickups[idx];
            let dx = px - p.x;
            let dy = py - p.y;
            let d2 = dx * dx + dy * dy;
            if d2 <= collect_r2 {
                collected.push(self.pickups.swap_remove(idx));
                continue;
            }
            if !p.magnetized && d2 <= pull_r2 {
                p.magnetized = true;
                p.speed = p.speed.max(90.0);
            }
            if p.magnetized && d2 > 1e-6 {
                p.speed = (p.speed + 480.0 * delta).min(520.0);
                let d = d2.sqrt();
                let step = (p.speed * delta).min(d);
                let inv = 1.0 / d;
                p.x += dx * inv * step;
                p.y += dy * inv * step;
            }
        }

        for item in collected {
            match item.kind {
                PickupKind::HealthOrb => {
                    self.player.heal(item.value as f32);
                    self.events.push(SimEvent::PlaySfx("xp_pickup"));
                }
                PickupKind::FullHealBoost => {
                    let max_hp = self.player.max_hp;
                    self.player.heal(max_hp);
                    self.events.push(SimEvent::PlaySfx("xp_pickup"));
                }
                PickupKind::Chest => {
                    self.run_shards_earned += item.value as i64;
                    self.player.heal(25.0);
                    self.add_xp(150, data);
                    for other in &mut self.pickups {
                        if matches!(
                            other.kind,
                            PickupKind::XpBlue | PickupKind::XpGreen | PickupKind::XpPurple
                        ) {
                            other.magnetized = true;
                        }
                    }
                    self.events.push(SimEvent::PlaySfx("level_up"));
                }
                PickupKind::VoidShard => {
                    self.run_shards_earned += item.value as i64;
                    self.events.push(SimEvent::PlaySfx("xp_pickup"));
                }
                PickupKind::BanGem => {
                    self.player_banned = true;
                    self.events.push(SimEvent::BossMessage(
                        "H4CK3R: [BAN HAMMER] > /ban Player — REJOIN REQUIRED!".to_string(),
                    ));
                    self.events.push(SimEvent::PlaySfx("player_hurt"));
                    self.events.push(SimEvent::ScreenShake {
                        intensity: 14.0,
                        duration: 0.3,
                    });
                    self.events.push(SimEvent::PlayerBanned);
                    self.finish_run(false, save);
                    return;
                }
                PickupKind::XpBlue | PickupKind::XpGreen | PickupKind::XpPurple => {
                    self.add_xp(item.value, data);
                    self.events.push(SimEvent::PlaySfx("xp_pickup"));
                }
            }
        }
    }

    // ------------------------------------------------------------------------
    // Boss AI, Phases, H4ck3r & Majin Mechanics
    // ------------------------------------------------------------------------

    fn step_bosses(&mut self, delta: f32, data: &GameData, save: &mut SaveData) {
        let boss_count = self.bosses.len();
        for b_idx in 0..boss_count {
            if self.bosses[b_idx].is_dead {
                continue;
            }
            self.step_single_boss(b_idx, delta, data, save);
            if !self.is_run_active {
                return;
            }
        }
        self.bosses.retain(|b| !b.is_dead);
    }

    fn step_single_boss(
        &mut self,
        b_idx: usize,
        delta: f32,
        data: &GameData,
        save: &mut SaveData,
    ) {
        let boss_id = self.bosses[b_idx].boss_id.clone();

        // H4ck3r regen, allies, aura & passives
        if boss_id == "h4ck3r" {
            self.bosses[b_idx].hacker_regen_timer -= delta;
            if self.bosses[b_idx].hacker_regen_timer <= 0.0 {
                self.bosses[b_idx].hacker_regen_timer = 2.0;
                let b = &mut self.bosses[b_idx];
                if b.hp > 0.0 && b.hp < b.max_hp {
                    let amt = if b.phase >= 3 {
                        4.0
                    } else if b.phase >= 2 {
                        1.5
                    } else {
                        0.5
                    };
                    b.hp = (b.hp + amt).min(b.max_hp);
                }
            }
            self.step_hacker_allies(b_idx, delta, data, save);
            if self.bosses[b_idx].is_dead {
                return;
            }
            self.bosses[b_idx].hacker_aura_angle =
                (self.bosses[b_idx].hacker_aura_angle + delta * 2.2) % TAU;
            self.step_hacker_passives(b_idx, delta);
        }

        // Reverse controls restore for boss speed
        if self.bosses[b_idx].reverse_controls_timer > 0.0 {
            self.bosses[b_idx].reverse_controls_timer =
                (self.bosses[b_idx].reverse_controls_timer - delta).max(0.0);
            if self.bosses[b_idx].reverse_controls_timer <= 0.0 {
                self.bosses[b_idx].speed *= 2.0;
            }
        }

        // Majin & Origin X active effects (note beats, spiral beats, clones, afterimages, intro)
        self.step_majin_effects(b_idx, delta, save);

        // Visual timers
        {
            let b = &mut self.bosses[b_idx];
            if b.hit_flash_timer > 0.0 {
                b.hit_flash_timer = (b.hit_flash_timer - delta).max(0.0);
            }
            if b.sprite_offset_timer > 0.0 {
                b.sprite_offset_timer = (b.sprite_offset_timer - delta).max(0.0);
                if b.sprite_offset_timer <= 0.0 {
                    b.sprite_offset_x = 0.0;
                    b.sprite_offset_y = 0.0;
                } else {
                    b.sprite_offset_x = self.rng.gen_range(-18.0..=18.0);
                    b.sprite_offset_y = self.rng.gen_range(-12.0..=12.0);
                }
            }
            if b.dash_timer <= 0.0 {
                b.spin_rotation = 0.0;
            } else if b.is_majin_boss() {
                b.spin_rotation = (b.spin_rotation + delta * TAU * 6.0) % TAU;
            }
            if !b.origin_intro_playing && !(b.is_majin_boss() && b.dash_timer > 0.0) {
                b.anim_timer += delta;
                if b.anim_timer >= 0.25 {
                    b.anim_timer -= 0.25;
                    b.anim_frame = (b.anim_frame + 1) % 10;
                }
            }
        }

        // Origin X intro sequence lock
        if self.bosses[b_idx].origin_intro_playing {
            self.bosses[b_idx].origin_intro_timer -= delta;
            self.bosses[b_idx].sprite_offset_x = self.rng.gen_range(-2.5..=2.5);
            self.bosses[b_idx].sprite_offset_y = self.rng.gen_range(-2.5..=2.5);
            if self.bosses[b_idx].origin_intro_timer <= 0.0 {
                self.bosses[b_idx].origin_intro_playing = false;
                self.bosses[b_idx].sprite_offset_x = 0.0;
                self.bosses[b_idx].sprite_offset_y = 0.0;
                self.bosses[b_idx].origin_aura_active = true;
                self.bosses[b_idx].attack_timer = 0.55;
                self.spawn_origin_x_flash_burst(b_idx, 12, 185.0);
            }
            return;
        }
        if self.bosses[b_idx].origin_aura_active {
            self.bosses[b_idx].origin_aura_angle =
                (self.bosses[b_idx].origin_aura_angle + delta * 1.85) % TAU;
        }

        if self.bosses[b_idx].block_timer > 0.0 {
            self.bosses[b_idx].block_timer = (self.bosses[b_idx].block_timer - delta).max(0.0);
        }
        if self.bosses[b_idx].deflect_cd_timer > 0.0 {
            self.bosses[b_idx].deflect_cd_timer =
                (self.bosses[b_idx].deflect_cd_timer - delta).max(0.0);
        }

        // Majin Sonic passive: spawn 2 mini 80 HP Majin Sonics every 20s from off-screen/corners
        if boss_id == "majin_sonic" {
            self.bosses[b_idx].troop_timer -= delta;
            if self.bosses[b_idx].troop_timer <= 0.0 {
                self.bosses[b_idx].troop_timer += 20.0;
                if self.bosses[b_idx].troop_timer <= 0.0 {
                    self.bosses[b_idx].troop_timer = 20.0;
                }
                let positions = self.pick_offscreen_corner_positions(2, 360.0);
                for (sx, sy) in positions {
                    self.spawn_mini_majin_sonic(sx, sy, data);
                }
            }
        }

        // Phase 2 generic minion spawns every 20s
        if self.bosses[b_idx].phase == 2 && self.bosses[b_idx].uses_generic_phase2_minions() {
            self.bosses[b_idx].troop_timer -= delta;
            if self.bosses[b_idx].troop_timer <= 0.0 {
                self.bosses[b_idx].troop_timer = 20.0;
                self.summon_boss_troops(b_idx, 1, data);
                let bx = self.bosses[b_idx].x;
                let by = self.bosses[b_idx].y;
                let dmg = self.bosses[b_idx].damage * 0.85;
                let proj_svg = self.bosses[b_idx].proj_sprite();
                let lead_x = self.player.x + self.player.vx * 0.35;
                let lead_y = self.player.y + self.player.vy * 0.35;
                let aim_ang = (lead_y - by).atan2(lead_x - bx);
                for deg in [-14.0f32, 0.0, 14.0] {
                    let ang = aim_ang + deg.to_radians();
                    self.spawn_enemy_projectile(
                        bx,
                        by,
                        ang.cos() * 165.0,
                        ang.sin() * 165.0,
                        dmg,
                        proj_svg,
                    );
                }
            }
        }

        // Dash execution
        if self.bosses[b_idx].dash_timer > 0.0 {
            self.bosses[b_idx].dash_timer = (self.bosses[b_idx].dash_timer - delta).max(0.0);
            let vx = self.bosses[b_idx].dash_vx;
            let vy = self.bosses[b_idx].dash_vy;
            let r = self.bosses[b_idx].radius;
            self.bosses[b_idx].x =
                (self.bosses[b_idx].x + vx * delta).clamp(r + 12.0, ARENA_WIDTH - r - 12.0);
            self.bosses[b_idx].y =
                (self.bosses[b_idx].y + vy * delta).clamp(r + 12.0, ARENA_HEIGHT - r - 12.0);
            if self.bosses[b_idx].dash_timer <= 0.0 {
                self.execute_boss_slam_impact(b_idx, save);
            }
            return;
        }

        // Active telegraph countdown
        if self.bosses[b_idx].telegraph.is_some() {
            if let Some(tel) = self.bosses[b_idx].telegraph.as_mut() {
                tel.timer -= delta;
                if tel.timer > 0.0 {
                    return;
                }
            }
            let saved_tel = self.bosses[b_idx].telegraph.take().unwrap();
            self.execute_telegraph_pattern(b_idx, saved_tel, data, save);
            return;
        }

        // Smooth chase
        let bx = self.bosses[b_idx].x;
        let by = self.bosses[b_idx].y;
        let dx = self.player.x - bx;
        let dy = self.player.y - by;
        let d2 = dx * dx + dy * dy;
        if d2 > 1.0 {
            let d = d2.sqrt();
            let mut mx = dx / d;
            let mut my = dy / d;
            if matches!(boss_id.as_str(), "the_prince" | "the_king") {
                let perp_x = -my;
                let perp_y = mx;
                let weave = (self.run_elapsed * 3.2).sin() * 0.55;
                let wx = mx + perp_x * weave;
                let wy = my + perp_y * weave;
                let wmag = (wx * wx + wy * wy).sqrt().max(1e-5);
                mx = wx / wmag;
                my = wy / wmag;
                if d2 < 32400.0 && self.rng.gen::<f32>() < delta * 0.35 {
                    let side = if self.rng.gen_bool(0.5) { 1.0 } else { -1.0 };
                    self.bosses[b_idx].dash_timer = 0.16;
                    self.bosses[b_idx].dash_vx = perp_x * side * 340.0;
                    self.bosses[b_idx].dash_vy = perp_y * side * 340.0;
                }
            }
            let b = &mut self.bosses[b_idx];
            let p_mult = if b.phase >= 3 {
                1.15
            } else if b.phase == 2 {
                1.18
            } else {
                1.0
            };
            b.x = (b.x + mx * b.speed * p_mult * delta).clamp(b.radius + 12.0, ARENA_WIDTH - b.radius - 12.0);
            b.y = (b.y + my * b.speed * p_mult * delta).clamp(b.radius + 12.0, ARENA_HEIGHT - b.radius - 12.0);
            b.flip_h = mx < 0.0;
        }

        let b_rad = self.bosses[b_idx].radius + 8.0;
        let b_dmg = self.bosses[b_idx].damage;
        let cdx = self.bosses[b_idx].x - self.player.x;
        let cdy = self.bosses[b_idx].y - self.player.y;
        if cdx * cdx + cdy * cdy <= b_rad * b_rad {
            self.damage_player(b_dmg, save);
        }

        self.bosses[b_idx].attack_timer -= delta;
        if self.bosses[b_idx].attack_timer <= 0.0
            && self.bosses[b_idx].majin_note_beats_left <= 0
            && self.bosses[b_idx].majin_spiral_beats_left <= 0
        {
            self.start_next_telegraph(b_idx);
        }
    }

    fn execute_boss_slam_impact(&mut self, b_idx: usize, save: &mut SaveData) {
        self.events.push(SimEvent::PlaySfx("explosion"));
        self.events.push(SimEvent::ScreenShake {
            intensity: 3.5,
            duration: 0.18,
        });
        let bx = self.bosses[b_idx].x;
        let by = self.bosses[b_idx].y;
        let dmg = self.bosses[b_idx].damage * 1.2;
        let dx = self.player.x - bx;
        let dy = self.player.y - by;
        if dx * dx + dy * dy <= 44.0 * 44.0 {
            self.damage_player(dmg, save);
        }
        self.bosses[b_idx].attack_timer = if self.bosses[b_idx].phase == 1 {
            2.2
        } else {
            1.6
        };
    }

    fn start_next_telegraph(&mut self, b_idx: usize) {
        let patterns = self.bosses[b_idx].get_attack_patterns();
        if patterns.is_empty() {
            return;
        }
        let idx = self.bosses[b_idx].attack_pattern_idx % patterns.len();
        self.bosses[b_idx].attack_pattern_idx += 1;
        let pat = patterns[idx];
        self.start_telegraph_for_pattern(b_idx, pat);
    }

    fn start_telegraph_for_pattern(&mut self, b_idx: usize, pattern: &str) {
        let bx = self.bosses[b_idx].x;
        let by = self.bosses[b_idx].y;
        let b_rad = self.bosses[b_idx].radius;
        let phase = self.bosses[b_idx].phase;
        let px = self.player.x;
        let py = self.player.y;
        let pvx = self.player.vx;
        let pvy = self.player.vy;

        let make = |pat: &str, dur: f32, tx: f32, ty: f32, pts: Vec<(f32, f32)>, rad: f32| {
            Some(BossTelegraph {
                pattern: pat.to_string(),
                timer: dur,
                max_timer: dur,
                target_x: tx,
                target_y: ty,
                points: pts,
                radius: rad,
            })
        };

        match pattern {
            "dash_slam" => {
                let d = if phase == 1 { 0.80 } else { 0.62 };
                self.bosses[b_idx].telegraph = make(pattern, d, px, py, Vec::new(), 38.0);
            }
            "radial_volley" => {
                self.bosses[b_idx].telegraph = make(pattern, 0.65, bx, by, Vec::new(), 30.0);
            }
            "void_pillars" => {
                let count = if phase == 1 { 4 } else { 6 };
                let mut pts = Vec::with_capacity(count);
                for i in 0..count {
                    let (ox, oy) = if i == 0 {
                        (0.0, 0.0)
                    } else {
                        (self.rng.gen_range(-85.0..=85.0), self.rng.gen_range(-85.0..=85.0))
                    };
                    pts.push((
                        (px + ox).clamp(32.0, ARENA_WIDTH - 32.0),
                        (py + oy).clamp(32.0, ARENA_HEIGHT - 32.0),
                    ));
                }
                let d = if phase == 1 { 0.95 } else { 0.78 };
                self.bosses[b_idx].telegraph = make(pattern, d, px, py, pts, 28.0);
            }
            "block" => {
                self.bosses[b_idx].block_timer = if phase == 1 { 2.0 } else { 2.5 };
                self.bosses[b_idx].attack_timer = if phase == 1 { 0.85 } else { 0.65 };
            }
            "charge" => {
                let d = if phase == 1 { 0.45 } else { 0.34 };
                self.bosses[b_idx].telegraph =
                    make(pattern, d, px + pvx * 0.25, py + pvy * 0.25, Vec::new(), 34.0);
            }
            "royal_attack" => {
                let d = if phase == 1 { 0.55 } else { 0.42 };
                self.bosses[b_idx].telegraph = make(pattern, d, px, py, Vec::new(), 44.0);
            }
            "spawn_mini_princes" => {
                self.bosses[b_idx].telegraph = make(pattern, 0.75, bx, by, Vec::new(), 42.0);
            }
            "glitch_teleport" => {
                let ang = self.rng.gen_range(0.0..TAU);
                self.bosses[b_idx].telegraph = make(
                    pattern,
                    0.40,
                    px + ang.cos() * 85.0,
                    py + ang.sin() * 85.0,
                    Vec::new(),
                    28.0,
                );
            }
            "hack_barrage" => {
                self.bosses[b_idx].telegraph = make(pattern, 0.50, bx, by, Vec::new(), 46.0);
            }
            "summon_all_kind" => {
                self.bosses[b_idx].telegraph = make(pattern, 0.65, bx, by, Vec::new(), 46.0);
            }
            "lag_spike" => {
                self.bosses[b_idx].telegraph = make(pattern, 0.45, px, py, Vec::new(), 52.0);
            }
            "packet_loss" => {
                self.bosses[b_idx].telegraph = make(pattern, 0.42, bx, by, Vec::new(), 56.0);
            }
            "reverse_controls" => {
                self.bosses[b_idx].telegraph = make(pattern, 0.45, px, py, Vec::new(), 44.0);
            }
            "hitbox_desync" => {
                self.bosses[b_idx].telegraph = make(pattern, 0.40, bx, by, Vec::new(), 48.0);
            }
            "memory_leak" => {
                self.bosses[b_idx].telegraph = make(pattern, 0.50, px, py, Vec::new(), 52.0);
            }
            "firewall_breach" => {
                self.bosses[b_idx].telegraph = make(pattern, 0.42, px, py, Vec::new(), 40.0);
            }
            "alt_f4_fakeout" => {
                self.bosses[b_idx].telegraph = make(pattern, 0.55, bx, by, Vec::new(), 60.0);
            }
            "ddos_flood" => {
                self.bosses[b_idx].telegraph = make(pattern, 0.48, bx, by, Vec::new(), 58.0);
            }
            "sql_injection" => {
                self.bosses[b_idx].telegraph = make(pattern, 0.40, px, py, Vec::new(), 38.0);
            }
            "spawn_ban_gems" => {
                self.bosses[b_idx].telegraph = make(pattern, 0.45, bx, by, Vec::new(), 44.0);
            }
            "kernel_panic" => {
                self.bosses[b_idx].telegraph = make(pattern, 0.42, bx, by, Vec::new(), 72.0);
            }
            "corrupt_blink" => {
                let ang = self.rng.gen_range(0.0..TAU);
                self.bosses[b_idx].telegraph = make(
                    pattern,
                    0.38,
                    px + ang.cos() * 95.0,
                    py + ang.sin() * 95.0,
                    Vec::new(),
                    30.0,
                );
            }
            "infinite_clones" => {
                let c_count = if phase == 1 { 8 } else { 10 };
                let mut pts = Vec::with_capacity(c_count);
                for i in 0..c_count {
                    let ang = PI * 0.25 + (TAU / c_count as f32) * (i as f32);
                    pts.push((
                        (px + ang.cos() * 115.0).clamp(32.0, ARENA_WIDTH - 32.0),
                        (py + ang.sin() * 115.0).clamp(32.0, ARENA_HEIGHT - 32.0),
                    ));
                }
                let d = if phase == 1 { 0.48 } else { 0.36 };
                self.bosses[b_idx].telegraph = make(pattern, d, bx, by, pts, 24.0);
            }
            "musical_note_barrage" => {
                let d = if phase == 1 { 0.52 } else { 0.40 };
                self.bosses[b_idx].telegraph = make(pattern, d, bx, by, Vec::new(), 38.0);
            }
            "fun_is_infinite_stare" => {
                let d = if phase == 1 { 0.68 } else { 0.54 };
                self.bosses[b_idx].telegraph = make(pattern, d, bx, by, Vec::new(), 64.0);
            }
            "double_vision_swap" => {
                let ox = bx - px;
                let oy = by - py;
                let len = (ox * ox + oy * oy).sqrt();
                let swap_dist = len.clamp(95.0, 145.0);
                let (opp_x, opp_y) = if len > 8.0 {
                    (-ox / len, -oy / len)
                } else {
                    let a = self.rng.gen_range(0.0..TAU);
                    (a.cos(), a.sin())
                };
                let tx = (px + opp_x * swap_dist).clamp(b_rad + 16.0, ARENA_WIDTH - b_rad - 16.0);
                let ty = (py + opp_y * swap_dist).clamp(b_rad + 16.0, ARENA_HEIGHT - b_rad - 16.0);
                let d = if phase == 1 { 0.40 } else { 0.34 };
                self.bosses[b_idx].telegraph = make(pattern, d, tx, ty, Vec::new(), 30.0);
            }
            "sega_screen_flash" => {
                let d = if phase == 1 { 0.50 } else { 0.38 };
                self.bosses[b_idx].telegraph = make(pattern, d, px, py, Vec::new(), 64.0);
            }
            "sonic_cd_warp" => {
                let d = if phase == 1 { 0.45 } else { 0.34 };
                self.bosses[b_idx].telegraph = make(pattern, d, bx, by, Vec::new(), 48.0);
            }
            "spin_roll" => {
                let d = if phase == 1 { 0.42 } else { 0.32 };
                self.bosses[b_idx].telegraph = make(pattern, d, px, py, Vec::new(), 38.0);
            }
            "encore_laser_cross" => {
                let d = if phase == 1 { 0.45 } else { 0.35 };
                self.bosses[b_idx].telegraph = make(pattern, d, bx, by, Vec::new(), 52.0);
            }
            "eternal_laugh_ring" => {
                let d = if phase == 1 { 0.40 } else { 0.34 };
                self.bosses[b_idx].telegraph = make(pattern, d, px, py, Vec::new(), 56.0);
            }
            "clone_ambush_ring" => {
                let d = if phase == 1 { 0.44 } else { 0.34 };
                self.bosses[b_idx].telegraph = make(pattern, d, px, py, Vec::new(), 60.0);
            }
            "clone_choir_barrage" => {
                let d = if phase == 1 { 0.42 } else { 0.32 };
                self.bosses[b_idx].telegraph = make(pattern, d, bx, by, Vec::new(), 46.0);
            }
            "mazin_mirror_wall" => {
                let dx = px - bx;
                let dy = py - by;
                let len = (dx * dx + dy * dy).sqrt().max(1e-5);
                self.vfx_sprites.push(VfxSpriteBurst {
                    sprite_path: "assets/svg/effects/majin_mirror_wall.svg".to_string(),
                    x: bx + (dx / len) * 48.0,
                    y: by + (dy / len) * 48.0,
                    rotation: 0.0,
                    start_scale: 0.8,
                    end_scale: 1.8,
                    color: [235, 214, 255, 242],
                    life: 0.35,
                    max_life: 0.35,
                });
                let d = if phase == 1 { 0.44 } else { 0.34 };
                self.bosses[b_idx].telegraph = make(pattern, d, px, py, Vec::new(), 52.0);
            }
            "endless_encore_swarm" => {
                let d = if phase == 1 { 0.46 } else { 0.34 };
                self.bosses[b_idx].telegraph = make(pattern, d, px, py, Vec::new(), 62.0);
            }
            "sega_cd_time_warp" => {
                let d = if phase == 1 { 0.45 } else { 0.34 };
                self.bosses[b_idx].telegraph = make(pattern, d, bx, by, Vec::new(), 56.0);
            }
            "double_clone_ambush" => {
                let mut pts = Vec::with_capacity(14);
                for i in 0..6 {
                    let ang = (TAU / 6.0) * (i as f32);
                    pts.push((
                        (px + ang.cos() * 78.0).clamp(32.0, ARENA_WIDTH - 32.0),
                        (py + ang.sin() * 78.0).clamp(32.0, ARENA_HEIGHT - 32.0),
                    ));
                }
                for i in 0..8 {
                    let ang = PI / 8.0 + (TAU / 8.0) * (i as f32);
                    pts.push((
                        (px + ang.cos() * 132.0).clamp(32.0, ARENA_WIDTH - 32.0),
                        (py + ang.sin() * 132.0).clamp(32.0, ARENA_HEIGHT - 32.0),
                    ));
                }
                self.bosses[b_idx].telegraph = make(pattern, 0.36, px, py, pts, 24.0);
            }
            "rhythm_note_spiral" => {
                self.bosses[b_idx].telegraph = make(pattern, 0.36, bx, by, Vec::new(), 44.0);
            }
            "sega_flash_double_ring" => {
                self.bosses[b_idx].telegraph = make(pattern, 0.40, px, py, Vec::new(), 72.0);
            }
            "origin_x_singularity" => {
                let mut pts = Vec::with_capacity(4);
                for deg in [45.0f32, 135.0, 225.0, 315.0] {
                    let ang = deg.to_radians();
                    pts.push((
                        (px + ang.cos() * 105.0).clamp(32.0, ARENA_WIDTH - 32.0),
                        (py + ang.sin() * 105.0).clamp(32.0, ARENA_HEIGHT - 32.0),
                    ));
                }
                let d = if phase == 1 { 0.44 } else { 0.34 };
                self.bosses[b_idx].telegraph = make(pattern, d, px, py, pts, 58.0);
            }
            "origin_x_void_cross" => {
                let mut pts = Vec::with_capacity(4);
                for deg in [45.0f32, 135.0, 225.0, 315.0] {
                    let ang = deg.to_radians();
                    pts.push((
                        (px + ang.cos() * 120.0).clamp(32.0, ARENA_WIDTH - 32.0),
                        (py + ang.sin() * 120.0).clamp(32.0, ARENA_HEIGHT - 32.0),
                    ));
                }
                let d = if phase == 1 { 0.46 } else { 0.36 };
                self.bosses[b_idx].telegraph = make(pattern, d, px, py, pts, 36.0);
            }
            "origin_x_echo_burst" => {
                let aim_ang = (py - by).atan2(px - bx);
                let mut pts = Vec::with_capacity(2);
                for side in [-1.0f32, 1.0] {
                    let ang = aim_ang + side * (PI * 0.5);
                    pts.push((
                        (px + ang.cos() * 110.0).clamp(32.0, ARENA_WIDTH - 32.0),
                        (py + ang.sin() * 110.0).clamp(32.0, ARENA_HEIGHT - 32.0),
                    ));
                }
                let d = if phase == 1 { 0.42 } else { 0.32 };
                self.bosses[b_idx].telegraph = make(pattern, d, bx, by, pts, 74.0);
            }
            "origin_x_crimson_spiral" => {
                let d = if phase == 1 { 0.45 } else { 0.34 };
                self.bosses[b_idx].telegraph = make(pattern, d, bx, by, vec![], 66.0);
            }
            "origin_x_x_judgment" => {
                let d = if phase == 1 { 0.48 } else { 0.36 };
                self.bosses[b_idx].telegraph = make(pattern, d, px, py, vec![], 78.0);
            }
            "origin_x_rift_blitz" => {
                let ox = bx - px;
                let oy = by - py;
                let len = (ox * ox + oy * oy).sqrt();
                let dist = len.clamp(90.0, 140.0);
                let (opp_x, opp_y) = if len > 8.0 {
                    (-ox / len, -oy / len)
                } else {
                    let a = self.rng.gen_range(0.0..TAU);
                    (a.cos(), a.sin())
                };
                let tx = (px + opp_x * dist).clamp(b_rad + 16.0, ARENA_WIDTH - b_rad - 16.0);
                let ty = (py + opp_y * dist).clamp(b_rad + 16.0, ARENA_HEIGHT - b_rad - 16.0);
                self.bosses[b_idx].telegraph = make(pattern, 0.40, tx, ty, Vec::new(), 44.0);
            }
            _ => {}
        }
    }

    fn execute_telegraph_pattern(
        &mut self,
        b_idx: usize,
        saved: BossTelegraph,
        data: &GameData,
        save: &mut SaveData,
    ) {
        let bx = self.bosses[b_idx].x;
        let by = self.bosses[b_idx].y;
        let b_rad = self.bosses[b_idx].radius;
        let phase = self.bosses[b_idx].phase;
        let dmg = self.bosses[b_idx].damage;
        let boss_id = self.bosses[b_idx].boss_id.clone();
        let proj_svg = self.bosses[b_idx].proj_sprite();

        match saved.pattern.as_str() {
            "dash_slam" => {
                let dx = saved.target_x - bx;
                let dy = saved.target_y - by;
                let dist = (dx * dx + dy * dy).sqrt();
                self.bosses[b_idx].dash_timer = 0.25;
                if dist > 1.0 {
                    let spd = (dist / 0.25).min(340.0);
                    self.bosses[b_idx].dash_vx = (dx / dist) * spd;
                    self.bosses[b_idx].dash_vy = (dy / dist) * spd;
                } else {
                    self.bosses[b_idx].dash_vx = 0.0;
                    self.bosses[b_idx].dash_vy = 0.0;
                }
            }
            "radial_volley" => {
                let count = if phase == 1 { 12 } else { 18 };
                let base_ang = self.rng.gen_range(0.0..TAU);
                let spd = if phase == 1 { 135.0 } else { 160.0 };
                for i in 0..count {
                    let ang = base_ang + (i as f32) * (TAU / count as f32);
                    self.spawn_enemy_projectile(
                        bx,
                        by,
                        ang.cos() * spd,
                        ang.sin() * spd,
                        dmg * 0.75,
                        proj_svg,
                    );
                }
                self.events.push(SimEvent::PlaySfx("bolt"));
                self.bosses[b_idx].attack_timer = if phase == 1 { 2.4 } else { 1.7 };
            }
            "void_pillars" => {
                for (ptx, pty) in &saved.points {
                    let dx = self.player.x - ptx;
                    let dy = self.player.y - pty;
                    if dx * dx + dy * dy <= saved.radius * saved.radius {
                        self.damage_player(dmg * 1.1, save);
                    }
                }
                self.events.push(SimEvent::PlaySfx("explosion"));
                self.events.push(SimEvent::ScreenShake {
                    intensity: 3.0,
                    duration: 0.18,
                });
                self.bosses[b_idx].attack_timer = if phase == 1 { 2.6 } else { 1.85 };
            }
            "charge" => {
                let dx = saved.target_x - bx;
                let dy = saved.target_y - by;
                let dist = (dx * dx + dy * dy).sqrt();
                self.bosses[b_idx].dash_timer = 0.34;
                if dist > 1.0 {
                    let spd = (dist / 0.22).min(760.0);
                    self.bosses[b_idx].dash_vx = (dx / dist) * spd;
                    self.bosses[b_idx].dash_vy = (dy / dist) * spd;
                }
                self.bosses[b_idx].attack_timer = (if phase == 1 { 2.6 } else { 1.85 }) * 0.95;
            }
            "royal_attack" => {
                let lead_x = self.player.x + self.player.vx * 0.28;
                let lead_y = self.player.y + self.player.vy * 0.28;
                let aim_ang = (lead_y - by).atan2(lead_x - bx);
                let count = if boss_id == "the_prince" { 5 } else { 9 };
                let spread = if boss_id == "the_prince" { 50.0 } else { 88.0 };
                for i in 0..count {
                    let t = (i as f32 / (count - 1).max(1) as f32) - 0.5;
                    let ang = aim_ang + (t * spread).to_radians();
                    self.spawn_enemy_projectile(
                        bx,
                        by,
                        ang.cos() * 185.0,
                        ang.sin() * 185.0,
                        dmg * 0.9,
                        proj_svg,
                    );
                }
                let dx = self.player.x - bx;
                let dy = self.player.y - by;
                let r = b_rad + 36.0;
                if dx * dx + dy * dy <= r * r {
                    self.damage_player(dmg * 1.15, save);
                }
                self.events.push(SimEvent::PlaySfx("bolt"));
                self.bosses[b_idx].attack_timer = if phase == 1 { 2.0 } else { 1.45 };
            }
            "spawn_mini_princes" => {
                self.summon_boss_troops(b_idx, 2, data);
                self.events.push(SimEvent::PlaySfx("boss_spawn"));
                self.bosses[b_idx].attack_timer = if phase == 1 { 2.8 } else { 2.2 };
            }
            "glitch_teleport" => {
                let old_x = bx;
                let old_y = by;
                self.bosses[b_idx].x =
                    saved.target_x.clamp(b_rad + 12.0, ARENA_WIDTH - b_rad - 12.0);
                self.bosses[b_idx].y =
                    saved.target_y.clamp(b_rad + 12.0, ARENA_HEIGHT - b_rad - 12.0);
                if let Some(cid) = self.spawn_enemy("mini_prince", old_x, old_y, 1.0, 1.0, data) {
                    if let Some(c) = self.enemies.iter_mut().find(|e| e.sim_id == cid) {
                        c.hp = 10.0;
                        c.max_hp = 10.0;
                    }
                }
                self.events.push(SimEvent::ScreenShake {
                    intensity: 4.5,
                    duration: 0.18,
                });
                self.events.push(SimEvent::PlaySfx("dash"));
                self.bosses[b_idx].attack_timer = 0.75;
            }
            "hack_barrage" => {
                let aim_ang = (self.player.y - by).atan2(self.player.x - bx);
                for i in 0..12 {
                    let ang = aim_ang + (TAU / 12.0) * (i as f32);
                    self.spawn_enemy_projectile(
                        bx,
                        by,
                        ang.cos() * 185.0,
                        ang.sin() * 185.0,
                        dmg * 0.60,
                        proj_svg,
                    );
                }
                self.events.push(SimEvent::PlaySfx("bolt"));
                self.bosses[b_idx].attack_timer = 1.65;
            }
            "summon_all_kind" => {
                let all_kinds = [
                    "mini_prince",
                    "castle_warrior",
                    "castle_archer",
                    "castle_deflector",
                    "dread_knight",
                    "void_mite",
                    "shadow_stalker",
                    "rift_spitter",
                    "aegis_construct",
                    "cult_acolyte",
                    "volatile_husk",
                ];
                let count = if phase == 2 { 12 } else { 6 };
                let spd_mult = if phase == 2 { 0.70 } else { 1.0 };
                for _ in 0..count {
                    let eid = all_kinds[self.rng.gen_range(0..all_kinds.len())];
                    let ang = self.rng.gen_range(0.0..TAU);
                    let dist = self.rng.gen_range(38.0..=68.0);
                    self.spawn_enemy(
                        eid,
                        bx + ang.cos() * dist,
                        by + ang.sin() * dist,
                        1.0,
                        spd_mult,
                        data,
                    );
                }
                self.events.push(SimEvent::PlaySfx("boss_spawn"));
                self.bosses[b_idx].attack_timer = 2.4;
            }
            "lag_spike" => {
                for i in 0..12 {
                    let ang = (TAU / 12.0) * (i as f32);
                    self.spawn_enemy_projectile(
                        bx,
                        by,
                        ang.cos() * 210.0,
                        ang.sin() * 210.0,
                        dmg * 0.80,
                        proj_svg,
                    );
                }
                let is_extreme = self.rng.gen::<f32>() < 0.30;
                if is_extreme {
                    self.events.push(SimEvent::BossMessage(
                        "H4CK3R: [CRITICAL LAG SPIKE DETECTED]".to_string(),
                    ));
                }
                self.events.push(SimEvent::ScreenShake {
                    intensity: if is_extreme { 14.0 } else { 10.0 },
                    duration: 0.25,
                });
                self.events.push(SimEvent::PlaySfx("explosion"));
                self.trigger_time_dilation(
                    if is_extreme { 0.05 } else { 0.12 },
                    if is_extreme { 0.22 } else { 0.12 },
                );
                self.bosses[b_idx].attack_timer = 1.35;
            }
            "packet_loss" => {
                for i in 0..16 {
                    let ang = (TAU / 16.0) * (i as f32);
                    let spd = 165.0 + ((i % 2) as f32) * 55.0;
                    self.spawn_enemy_projectile(
                        bx,
                        by,
                        ang.cos() * spd,
                        ang.sin() * spd,
                        dmg * 0.58,
                        proj_svg,
                    );
                }
                self.summon_boss_troops(b_idx, 2, data);
                self.events.push(SimEvent::ScreenShake {
                    intensity: 10.0,
                    duration: 0.18,
                });
                self.events.push(SimEvent::PlaySfx("boss_spawn"));
                self.bosses[b_idx].attack_timer = 1.5;
            }
            "reverse_controls" => {
                self.controls_reversed = true;
                self.controls_reversed_timer = 2.2;
                if self.bosses[b_idx].reverse_controls_timer <= 0.0 {
                    self.bosses[b_idx].speed *= 0.5;
                }
                self.bosses[b_idx].reverse_controls_timer = 2.2;
                self.events.push(SimEvent::PlaySfx("explosion"));
                self.bosses[b_idx].attack_timer = 1.6;
            }
            "hitbox_desync" => {
                self.events.push(SimEvent::BossMessage(
                    "H4CK3R: [DESYNC] > sprite_offset = ±18px".to_string(),
                ));
                for i in 0..10 {
                    let ang = (TAU / 10.0) * (i as f32);
                    self.spawn_enemy_projectile(
                        bx,
                        by,
                        ang.cos() * 175.0,
                        ang.sin() * 175.0,
                        dmg * 0.60,
                        proj_svg,
                    );
                }
                self.bosses[b_idx].sprite_offset_timer = 0.80;
                self.events.push(SimEvent::PlaySfx("dash"));
                self.bosses[b_idx].attack_timer = 1.3;
            }
            "memory_leak" => {
                self.events.push(SimEvent::BossMessage(
                    "H4CK3R: [ERR_MEMORY_LEAK] > allocating_hazards()".to_string(),
                ));
                for i in 0..6 {
                    let ang = (TAU / 6.0) * (i as f32);
                    let sx = self.player.x + ang.cos() * 90.0;
                    let sy = self.player.y + ang.sin() * 90.0;
                    let ix = self.player.x - sx;
                    let iy = self.player.y - sy;
                    let len = (ix * ix + iy * iy).sqrt().max(1e-5);
                    self.spawn_enemy_projectile(
                        sx,
                        sy,
                        (ix / len) * 65.0,
                        (iy / len) * 65.0,
                        dmg * 0.65,
                        proj_svg,
                    );
                }
                self.events.push(SimEvent::PlaySfx("boss_spawn"));
                self.bosses[b_idx].attack_timer = 1.6;
            }
            "firewall_breach" => {
                self.events.push(SimEvent::BossMessage(
                    "H4CK3R: [FIREWALL_BREACH] > bypassing_defenses()".to_string(),
                ));
                let aim_ang = (self.player.y - by).atan2(self.player.x - bx);
                for deg in [0.0f32, 90.0, 180.0, 270.0] {
                    let ang = aim_ang + deg.to_radians();
                    self.spawn_enemy_projectile(
                        bx,
                        by,
                        ang.cos() * 240.0,
                        ang.sin() * 240.0,
                        dmg * 0.70,
                        proj_svg,
                    );
                }
                self.bosses[b_idx].dash_timer = 0.20;
                self.bosses[b_idx].dash_vx = aim_ang.cos() * 460.0;
                self.bosses[b_idx].dash_vy = aim_ang.sin() * 460.0;
                self.events.push(SimEvent::PlaySfx("dash"));
                self.bosses[b_idx].attack_timer = 1.25;
            }
            "alt_f4_fakeout" => {
                self.events.push(SimEvent::BossMessage(
                    "H4CK3R: [ALT+F4] > terminating_player_process...".to_string(),
                ));
                for i in 0..14 {
                    let ang = (TAU / 14.0) * (i as f32);
                    self.spawn_enemy_projectile(
                        bx,
                        by,
                        ang.cos() * 190.0,
                        ang.sin() * 190.0,
                        dmg * 0.62,
                        proj_svg,
                    );
                }
                self.events.push(SimEvent::ScreenShake {
                    intensity: 11.0,
                    duration: 0.22,
                });
                self.events.push(SimEvent::PlaySfx("explosion"));
                self.bosses[b_idx].attack_timer = 1.55;
            }
            "ddos_flood" => {
                self.events.push(SimEvent::BossMessage(
                    "H4CK3R: [DDOS_FLOOD] > flooding_arena_ports()".to_string(),
                ));
                for i in 0..16 {
                    let ang = (TAU / 16.0) * (i as f32);
                    let spd = if i % 2 == 0 { 175.0 } else { 230.0 };
                    self.spawn_enemy_projectile(
                        bx,
                        by,
                        ang.cos() * spd,
                        ang.sin() * spd,
                        dmg * 0.60,
                        proj_svg,
                    );
                }
                self.events.push(SimEvent::PlaySfx("explosion"));
                self.bosses[b_idx].attack_timer = 1.35;
            }
            "sql_injection" => {
                self.events.push(SimEvent::BossMessage(
                    "H4CK3R: [SQL_INJECTION] > DROP TABLE player_hp;".to_string(),
                ));
                let aim_ang = (self.player.y - by).atan2(self.player.x - bx);
                for deg in [-16.0f32, -8.0, 0.0, 8.0, 16.0] {
                    let ang = aim_ang + deg.to_radians();
                    self.spawn_enemy_projectile(
                        bx,
                        by,
                        ang.cos() * 285.0,
                        ang.sin() * 285.0,
                        dmg * 0.68,
                        proj_svg,
                    );
                }
                self.events.push(SimEvent::PlaySfx("bolt"));
                self.bosses[b_idx].attack_timer = 1.15;
            }
            "spawn_ban_gems" => {
                let active_gems = self.count_active_pickups(PickupKind::BanGem);
                let target_total = self.rng.gen_range(3usize..=4usize);
                let to_spawn = target_total.saturating_sub(active_gems);
                for _ in 0..to_spawn {
                    let ang = self.rng.gen_range(0.0..TAU);
                    let dist = self.rng.gen_range(70.0..=175.0);
                    let gx = (self.player.x + ang.cos() * dist).clamp(40.0, ARENA_WIDTH - 40.0);
                    let gy = (self.player.y + ang.sin() * dist).clamp(40.0, ARENA_HEIGHT - 40.0);
                    self.spawn_pickup(PickupKind::BanGem, gx, gy, 1);
                }
                if to_spawn > 0 {
                    self.events.push(SimEvent::BossMessage(
                        "H4CK3R: [TRAP_DROP] > spawning_ban_gems()".to_string(),
                    ));
                }
                self.events.push(SimEvent::PlaySfx("boss_warn"));
                self.bosses[b_idx].attack_timer = 1.30;
            }
            "kernel_panic" => {
                self.events.push(SimEvent::BossMessage(
                    "H4CK3R: [KERNEL_PANIC] > 0xDEAD_BEEF // DODGE_THIS".to_string(),
                ));
                for i in 0..32 {
                    let ang = (TAU / 32.0) * (i as f32);
                    self.spawn_enemy_projectile(
                        bx,
                        by,
                        ang.cos() * 250.0,
                        ang.sin() * 250.0,
                        dmg * 0.85,
                        proj_svg,
                    );
                }
                let aim_ang = (self.player.y - by).atan2(self.player.x - bx);
                self.bosses[b_idx].dash_timer = 0.18;
                self.bosses[b_idx].dash_vx = aim_ang.cos() * 480.0;
                self.bosses[b_idx].dash_vy = aim_ang.sin() * 480.0;
                self.events.push(SimEvent::ScreenShake {
                    intensity: 12.0,
                    duration: 0.25,
                });
                self.events.push(SimEvent::PlaySfx("explosion"));
                self.bosses[b_idx].attack_timer = 0.70;
            }
            "corrupt_blink" => {
                for _ in 0..3 {
                    let ang = self.rng.gen_range(0.0..TAU);
                    let dist = self.rng.gen_range(75.0..=130.0);
                    let nx = (self.player.x + ang.cos() * dist)
                        .clamp(b_rad + 12.0, ARENA_WIDTH - b_rad - 12.0);
                    let ny = (self.player.y + ang.sin() * dist)
                        .clamp(b_rad + 12.0, ARENA_HEIGHT - b_rad - 12.0);
                    self.bosses[b_idx].x = nx;
                    self.bosses[b_idx].y = ny;
                    let aim_ang = (self.player.y - ny).atan2(self.player.x - nx);
                    for deg in [-18.0f32, 0.0, 18.0] {
                        let a = aim_ang + deg.to_radians();
                        self.spawn_enemy_projectile(
                            nx,
                            ny,
                            a.cos() * 195.0,
                            a.sin() * 195.0,
                            dmg * 0.65,
                            proj_svg,
                        );
                    }
                }
                self.events.push(SimEvent::PlaySfx("dash"));
                self.bosses[b_idx].attack_timer = 1.2;
            }
            "infinite_clones" => {
                let msg = if boss_id == "origin_x_majin" {
                    "ORIGIN X MAJIN: FUN IS ETERNAL!"
                } else {
                    "MAJIN SONIC: FUN IS INFINITE!"
                };
                self.events.push(SimEvent::BossMessage(msg.to_string()));
                self.events.push(SimEvent::MajinQuoteSvg(
                    if boss_id == "origin_x_majin" {
                        "assets/svg/ui/majin_quote_origin_x.svg"
                    } else {
                        "assets/svg/ui/majin_quote_fun_is_infinite.svg"
                    }
                    .to_string(),
                ));
                let life = if phase == 1 { 1.45 } else { 1.25 };
                let spd = if phase == 1 { 120.0 } else { 142.0 };
                let clone_svg = self.bosses[b_idx].majin_clone_svg();
                let ring_col = self.bosses[b_idx].majin_ring_color();
                for (cx, cy) in saved.points {
                    self.spawn_majin_clone(b_idx, cx, cy, clone_svg, life, spd, Some(ring_col));
                }
                self.events.push(SimEvent::PlaySfx("boss_spawn"));
                self.bosses[b_idx].attack_timer = if phase == 1 { 2.3 } else { 1.75 };
            }
            "musical_note_barrage" => {
                let msg = if boss_id == "origin_x_majin" {
                    "ORIGIN X MAJIN: [ENDLESS_CHART] > ♪ ♫ ♪"
                } else {
                    "MAJIN SONIC: [ENDLESS_CHART] > ♪ ♫ ♪"
                };
                self.events.push(SimEvent::BossMessage(msg.to_string()));
                self.events.push(SimEvent::MajinQuoteSvg(
                    "assets/svg/ui/majin_quote_endless_chart.svg".to_string(),
                ));
                self.fire_majin_note_beat(b_idx, 0);
                self.bosses[b_idx].majin_note_beats_left = 3;
                self.bosses[b_idx].majin_note_beat_idx = 1;
                self.bosses[b_idx].majin_note_beat_timer = if phase == 1 { 0.22 } else { 0.17 };
                self.bosses[b_idx].attack_timer = if phase == 1 { 2.3 } else { 1.75 };
            }
            "fun_is_infinite_stare" => {
                let msg = if boss_id == "origin_x_majin" {
                    "ORIGIN X MAJIN: ∞ BEYOND INFINITY ∞"
                } else {
                    "MAJIN SONIC: ∞ SEGA ENTERPRISES ∞"
                };
                self.events.push(SimEvent::BossMessage(msg.to_string()));
                self.events.push(SimEvent::ScreenShake {
                    intensity: 9.5,
                    duration: 0.30,
                });
                let dx = self.player.x - bx;
                let dy = self.player.y - by;
                if dx * dx + dy * dy <= saved.radius * saved.radius {
                    self.damage_player(dmg * 0.85, save);
                }
                let base_ang = dy.atan2(dx);
                let spd = if phase == 1 { 175.0 } else { 205.0 };
                for i in 0..12 {
                    let ang = base_ang + (TAU / 12.0) * (i as f32);
                    self.spawn_enemy_projectile(
                        bx,
                        by,
                        ang.cos() * spd,
                        ang.sin() * spd,
                        dmg * 0.72,
                        "assets/svg/projectiles/majin_stare_orb.svg",
                    );
                }
                self.spawn_lavender_shockwave(bx, by, 88.0, "assets/svg/effects/majin_infinite_shockwave.svg", 3.8);
                self.events.push(SimEvent::PlaySfx("explosion"));
                self.bosses[b_idx].attack_timer = if phase == 1 { 2.2 } else { 1.65 };
            }
            "double_vision_swap" => {
                let old_x = bx;
                let old_y = by;
                let nx = saved.target_x.clamp(b_rad + 12.0, ARENA_WIDTH - b_rad - 12.0);
                let ny = saved.target_y.clamp(b_rad + 12.0, ARENA_HEIGHT - b_rad - 12.0);
                self.bosses[b_idx].x = nx;
                self.bosses[b_idx].y = ny;
                self.bosses[b_idx].flip_h = (self.player.x - nx) < 0.0;
                let idle_svg = self.bosses[b_idx].majin_idle_svg().to_string();
                let flip = self.bosses[b_idx].flip_h;
                let ring_col = self.bosses[b_idx].majin_ring_color();
                self.bosses[b_idx].majin_afterimages.push(MajinAfterimage {
                    x: old_x,
                    y: old_y,
                    timer: 0.7,
                    max_timer: 0.7,
                    flip_h: flip,
                    sprite_path: idle_svg,
                });
                self.spawn_ring(nx, ny, 36.0, ring_col, 0.26);
                self.events.push(SimEvent::PlaySfx("dash"));
                self.bosses[b_idx].attack_timer = if phase == 1 { 1.9 } else { 1.45 };
            }
            "sega_screen_flash" => {
                let msg = if boss_id == "origin_x_majin" {
                    "ORIGIN X MAJIN: [ENDLESS_VOID] > NO_ESCAPE()"
                } else {
                    "MAJIN SONIC: [ENDLESS_VOID] > NO_ESCAPE()"
                };
                self.events.push(SimEvent::BossMessage(msg.to_string()));
                self.events.push(SimEvent::MajinQuoteSvg(
                    "assets/svg/ui/majin_quote_endless_void.svg".to_string(),
                ));
                let cx = saved.target_x;
                let cy = saved.target_y;
                self.vfx_sprites.push(VfxSpriteBurst {
                    sprite_path: "assets/svg/effects/majin_sega_flash.svg".to_string(),
                    x: cx,
                    y: cy,
                    rotation: 0.0,
                    start_scale: 0.4,
                    end_scale: 2.2,
                    color: [235, 214, 255, 242],
                    life: 0.35,
                    max_life: 0.35,
                });
                for i in 0..8 {
                    let ang = (TAU / 8.0) * (i as f32);
                    let sx = (cx + ang.cos() * 140.0).clamp(24.0, ARENA_WIDTH - 24.0);
                    let sy = (cy + ang.sin() * 140.0).clamp(24.0, ARENA_HEIGHT - 24.0);
                    let dx = cx - sx;
                    let dy = cy - sy;
                    let len = (dx * dx + dy * dy).sqrt().max(1e-5);
                    self.spawn_enemy_projectile(
                        sx,
                        sy,
                        (dx / len) * 175.0,
                        (dy / len) * 175.0,
                        dmg * 0.65,
                        "assets/svg/projectiles/majin_stare_orb.svg",
                    );
                }
                self.events.push(SimEvent::PlaySfx("boss_warn"));
                self.bosses[b_idx].attack_timer = if phase == 1 { 1.75 } else { 1.35 };
            }
            "sonic_cd_warp" => {
                self.vfx_sprites.push(VfxSpriteBurst {
                    sprite_path: "assets/svg/effects/majin_cd_warp.svg".to_string(),
                    x: bx,
                    y: by,
                    rotation: 0.0,
                    start_scale: 1.0,
                    end_scale: 1.4,
                    color: [200, 225, 255, 242],
                    life: 0.55,
                    max_life: 0.55,
                });
                let aim_ang = (self.player.y - by).atan2(self.player.x - bx);
                for i in 0..6 {
                    let spread = (-35.0f32 + 14.0 * (i as f32)).to_radians();
                    let a = aim_ang + spread;
                    self.spawn_enemy_projectile(
                        bx,
                        by,
                        a.cos() * 215.0,
                        a.sin() * 215.0,
                        dmg * 0.68,
                        "assets/svg/projectiles/majin_ring_saw.svg",
                    );
                }
                self.events.push(SimEvent::PlaySfx("bolt"));
                self.bosses[b_idx].attack_timer = if phase == 1 { 1.60 } else { 1.25 };
            }
            "spin_roll" => {
                let aim_ang = (self.player.y - by).atan2(self.player.x - bx);
                let spd = if phase == 1 { 410.0 } else { 470.0 };
                self.bosses[b_idx].dash_timer = 0.45;
                self.bosses[b_idx].dash_vx = aim_ang.cos() * spd;
                self.bosses[b_idx].dash_vy = aim_ang.sin() * spd;
                let clone_svg = self.bosses[b_idx].majin_clone_svg();
                self.spawn_majin_clone(
                    b_idx,
                    bx,
                    by,
                    clone_svg,
                    1.35,
                    if phase == 1 { 125.0 } else { 148.0 },
                    None,
                );
                self.events.push(SimEvent::PlaySfx("dash"));
                self.bosses[b_idx].attack_timer = if phase == 1 { 1.50 } else { 1.15 };
            }
            "encore_laser_cross" => {
                self.vfx_sprites.push(VfxSpriteBurst {
                    sprite_path: "assets/svg/effects/majin_encore_cross.svg".to_string(),
                    x: bx,
                    y: by,
                    rotation: 0.0,
                    start_scale: 0.7,
                    end_scale: 2.4,
                    color: [235, 214, 255, 242],
                    life: 0.40,
                    max_life: 0.40,
                });
                let degs: &[f32] = if phase >= 2 {
                    &[0.0, 45.0, 90.0, 135.0, 180.0, 225.0, 270.0, 315.0]
                } else {
                    &[45.0, 135.0, 225.0, 315.0]
                };
                for &deg in degs {
                    let ang = deg.to_radians();
                    for k in 0..3 {
                        let spd = 170.0 + 40.0 * (k as f32);
                        self.spawn_enemy_projectile(
                            bx,
                            by,
                            ang.cos() * spd,
                            ang.sin() * spd,
                            dmg * 0.65,
                            "assets/svg/projectiles/majin_note_bolt.svg",
                        );
                    }
                }
                self.events.push(SimEvent::PlaySfx("bolt"));
                self.bosses[b_idx].attack_timer = if phase == 1 { 1.45 } else { 1.10 };
            }
            "mazin_mirror_wall" => {
                let dx = self.player.x - bx;
                let dy = self.player.y - by;
                let len = (dx * dx + dy * dy).sqrt().max(1e-5);
                let tx = dx / len;
                let ty = dy / len;
                let px_perp = -ty;
                let py_perp = tx;
                let clone_svg = self.bosses[b_idx].majin_clone_svg();
                for i in -2..=2 {
                    let cx = (bx + tx * 48.0 + px_perp * (i as f32 * 34.0))
                        .clamp(32.0, ARENA_WIDTH - 32.0);
                    let cy = (by + ty * 48.0 + py_perp * (i as f32 * 34.0))
                        .clamp(32.0, ARENA_HEIGHT - 32.0);
                    self.spawn_majin_clone(
                        b_idx,
                        cx,
                        cy,
                        clone_svg,
                        1.30,
                        if phase == 1 { 135.0 } else { 158.0 },
                        None,
                    );
                    self.spawn_enemy_projectile(
                        cx,
                        cy,
                        tx * 200.0,
                        ty * 200.0,
                        dmg * 0.62,
                        "assets/svg/projectiles/majin_note_bolt.svg",
                    );
                }
                self.events.push(SimEvent::PlaySfx("bolt"));
                self.bosses[b_idx].attack_timer = if phase == 1 { 1.55 } else { 1.20 };
            }
            "endless_encore_swarm" => {
                let cx = saved.target_x;
                let cy = saved.target_y;
                self.vfx_sprites.push(VfxSpriteBurst {
                    sprite_path: "assets/svg/effects/majin_encore_swarm.svg".to_string(),
                    x: cx,
                    y: cy,
                    rotation: 0.0,
                    start_scale: 0.6,
                    end_scale: 2.2,
                    color: [235, 214, 255, 242],
                    life: 0.40,
                    max_life: 0.40,
                });
                let clone_svg = self.bosses[b_idx].majin_clone_svg();
                for i in 0..7 {
                    let ang = (TAU / 7.0) * (i as f32) + 0.3;
                    let sx = (cx + ang.cos() * 125.0).clamp(32.0, ARENA_WIDTH - 32.0);
                    let sy = (cy + ang.sin() * 125.0).clamp(32.0, ARENA_HEIGHT - 32.0);
                    self.spawn_majin_clone(
                        b_idx,
                        sx,
                        sy,
                        clone_svg,
                        1.40,
                        if phase == 1 { 130.0 } else { 155.0 },
                        None,
                    );
                }
                self.events.push(SimEvent::PlaySfx("boss_warn"));
                self.bosses[b_idx].attack_timer = if phase == 1 { 1.65 } else { 1.25 };
            }
            "sega_cd_time_warp" => {
                self.events.push(SimEvent::BossMessage(
                    "MAJIN SONIC: [TIME_STONE] > WARP_LOOP()".to_string(),
                ));
                self.vfx_sprites.push(VfxSpriteBurst {
                    sprite_path: "assets/svg/effects/majin_time_stone_warp.svg".to_string(),
                    x: bx,
                    y: by,
                    rotation: 0.0,
                    start_scale: 0.6,
                    end_scale: 2.3,
                    color: [235, 214, 255, 242],
                    life: 0.45,
                    max_life: 0.45,
                });
                for i in 0..10 {
                    let a1 = (TAU / 10.0) * (i as f32);
                    let a2 = a1 + 0.31;
                    self.spawn_enemy_projectile(
                        bx,
                        by,
                        a1.cos() * 185.0,
                        a1.sin() * 185.0,
                        dmg * 0.65,
                        "assets/svg/projectiles/majin_ring_saw.svg",
                    );
                    self.spawn_enemy_projectile(
                        bx,
                        by,
                        a2.cos() * 145.0,
                        a2.sin() * 145.0,
                        dmg * 0.60,
                        "assets/svg/projectiles/majin_stare_orb.svg",
                    );
                }
                self.events.push(SimEvent::PlaySfx("explosion"));
                self.bosses[b_idx].attack_timer = if phase == 1 { 1.60 } else { 1.20 };
            }
            "eternal_laugh_ring" => {
                self.vfx_sprites.push(VfxSpriteBurst {
                    sprite_path: "assets/svg/effects/majin_laugh_ring.svg".to_string(),
                    x: saved.target_x,
                    y: saved.target_y,
                    rotation: 0.0,
                    start_scale: 0.5,
                    end_scale: 2.2,
                    color: [235, 214, 255, 242],
                    life: 0.42,
                    max_life: 0.42,
                });
                for i in 0..12 {
                    let ang = (TAU / 12.0) * (i as f32);
                    let spd = if i % 2 == 0 { 165.0 } else { 210.0 };
                    self.spawn_enemy_projectile(
                        bx,
                        by,
                        ang.cos() * spd,
                        ang.sin() * spd,
                        dmg * 0.62,
                        "assets/svg/projectiles/majin_ring_saw.svg",
                    );
                }
                self.events.push(SimEvent::PlaySfx("boss_warn"));
                self.bosses[b_idx].attack_timer = if phase == 1 { 1.55 } else { 1.15 };
            }
            "clone_ambush_ring" => {
                let amb_count = if phase >= 2 { 8 } else { 6 };
                let amb_spd = if phase == 1 { 145.0 } else { 170.0 };
                let clone_svg = self.bosses[b_idx].majin_clone_svg();
                for i in 0..amb_count {
                    let ang = (TAU / amb_count as f32) * (i as f32);
                    let cx = (saved.target_x + ang.cos() * 95.0).clamp(32.0, ARENA_WIDTH - 32.0);
                    let cy = (saved.target_y + ang.sin() * 95.0).clamp(32.0, ARENA_HEIGHT - 32.0);
                    self.spawn_majin_clone(b_idx, cx, cy, clone_svg, 1.25, amb_spd, None);
                }
                self.events.push(SimEvent::PlaySfx("boss_warn"));
                self.bosses[b_idx].attack_timer = if phase == 1 { 1.65 } else { 1.25 };
            }
            "clone_choir_barrage" => {
                let choir_count = if phase >= 2 { 4 } else { 3 };
                let choir_svg = self.bosses[b_idx].majin_choir_svg();
                for i in 0..choir_count {
                    let ang = (TAU / choir_count as f32) * (i as f32);
                    let cx = (bx + ang.cos() * 55.0).clamp(32.0, ARENA_WIDTH - 32.0);
                    let cy = (by + ang.sin() * 55.0).clamp(32.0, ARENA_HEIGHT - 32.0);
                    self.spawn_majin_clone(b_idx, cx, cy, choir_svg, 1.10, 110.0, None);
                    let c_ang = (self.player.y - cy).atan2(self.player.x - cx);
                    self.spawn_enemy_projectile(
                        cx,
                        cy,
                        c_ang.cos() * 205.0,
                        c_ang.sin() * 205.0,
                        dmg * 0.65,
                        "assets/svg/projectiles/majin_note_bolt.svg",
                    );
                }
                self.events.push(SimEvent::PlaySfx("bolt"));
                self.bosses[b_idx].attack_timer = if phase == 1 { 1.45 } else { 1.10 };
            }
            "double_clone_ambush" => {
                self.events.push(SimEvent::BossMessage(
                    "MAJIN SONIC: [DOUBLE_AMBUSH] > FUN IS INFINITE!".to_string(),
                ));
                self.vfx_sprites.push(VfxSpriteBurst {
                    sprite_path: "assets/svg/effects/majin_double_ambush_ring.svg".to_string(),
                    x: saved.target_x,
                    y: saved.target_y,
                    rotation: 0.0,
                    start_scale: 0.55,
                    end_scale: 2.4,
                    color: [235, 214, 255, 242],
                    life: 0.40,
                    max_life: 0.40,
                });
                let clone_svg = self.bosses[b_idx].majin_clone_svg();
                let ring_col = self.bosses[b_idx].majin_ring_color();
                for (cx, cy) in saved.points {
                    self.spawn_majin_clone(b_idx, cx, cy, clone_svg, 1.10, 178.0, Some(ring_col));
                }
                self.events.push(SimEvent::PlaySfx("boss_warn"));
                self.bosses[b_idx].attack_timer = 1.45;
            }
            "rhythm_note_spiral" => {
                self.events.push(SimEvent::BossMessage(
                    "MAJIN SONIC: [RHYTHM_SPIRAL] > ♪ ♫ ♪".to_string(),
                ));
                self.events.push(SimEvent::MajinQuoteSvg(
                    "assets/svg/ui/majin_quote_endless_chart.svg".to_string(),
                ));
                self.vfx_sprites.push(VfxSpriteBurst {
                    sprite_path: "assets/svg/effects/majin_rhythm_spiral.svg".to_string(),
                    x: bx,
                    y: by,
                    rotation: 0.0,
                    start_scale: 0.6,
                    end_scale: 2.3,
                    color: [235, 214, 255, 242],
                    life: 0.45,
                    max_life: 0.45,
                });
                self.fire_majin_spiral_beat(b_idx, 0);
                self.bosses[b_idx].majin_spiral_beats_left = 4;
                self.bosses[b_idx].majin_spiral_beat_idx = 1;
                self.bosses[b_idx].majin_spiral_beat_timer = 0.13;
                self.bosses[b_idx].attack_timer = 1.40;
            }
            "sega_flash_double_ring" => {
                self.events.push(SimEvent::BossMessage(
                    "MAJIN SONIC: [SEGA_DOUBLE_RING] > ∞".to_string(),
                ));
                self.events.push(SimEvent::MajinQuoteSvg(
                    "assets/svg/ui/majin_quote_sega_enterprises.svg".to_string(),
                ));
                let rc_x = saved.target_x;
                let rc_y = saved.target_y;
                for i in 0..10 {
                    let ang = (TAU / 10.0) * (i as f32);
                    let ox = (rc_x + ang.cos() * 155.0).clamp(24.0, ARENA_WIDTH - 24.0);
                    let oy = (rc_y + ang.sin() * 155.0).clamp(24.0, ARENA_HEIGHT - 24.0);
                    let dx = rc_x - ox;
                    let dy = rc_y - oy;
                    let len = (dx * dx + dy * dy).sqrt().max(1e-5);
                    self.spawn_enemy_projectile(
                        ox,
                        oy,
                        (dx / len) * 185.0,
                        (dy / len) * 185.0,
                        dmg * 0.64,
                        "assets/svg/projectiles/majin_stare_orb.svg",
                    );
                    let out_ang = ang + PI / 10.0;
                    self.spawn_enemy_projectile(
                        bx,
                        by,
                        out_ang.cos() * 205.0,
                        out_ang.sin() * 205.0,
                        dmg * 0.64,
                        "assets/svg/projectiles/majin_ring_saw.svg",
                    );
                }
                self.events.push(SimEvent::PlaySfx("boss_warn"));
                self.bosses[b_idx].attack_timer = 1.45;
            }
            "origin_x_singularity" => {
                self.events.push(SimEvent::BossMessage(
                    "ORIGIN X MAJIN: [SINGULARITY_X] > BEYOND INFINITY!".to_string(),
                ));
                self.events.push(SimEvent::MajinQuoteSvg(
                    "assets/svg/ui/majin_quote_origin_x.svg".to_string(),
                ));
                self.vfx_sprites.push(VfxSpriteBurst {
                    sprite_path: "assets/svg/effects/majin_origin_x_cross.svg".to_string(),
                    x: bx,
                    y: by,
                    rotation: 0.0,
                    start_scale: 0.70,
                    end_scale: 2.8,
                    color: [235, 245, 255, 245],
                    life: 0.44,
                    max_life: 0.44,
                });
                self.vfx_sprites.push(VfxSpriteBurst {
                    sprite_path: "assets/svg/effects/majin_origin_flash.svg".to_string(),
                    x: saved.target_x,
                    y: saved.target_y,
                    rotation: 0.0,
                    start_scale: 0.45,
                    end_scale: 2.2,
                    color: [235, 245, 255, 245],
                    life: 0.36,
                    max_life: 0.36,
                });
                for deg in [45.0f32, 135.0, 225.0, 315.0] {
                    let ang = deg.to_radians();
                    for k in 0..3 {
                        let spd = 185.0 + 40.0 * (k as f32);
                        self.spawn_enemy_projectile(
                            bx,
                            by,
                            ang.cos() * spd,
                            ang.sin() * spd,
                            dmg * 0.72,
                            "assets/svg/projectiles/majin_origin_x_shard.svg",
                        );
                    }
                }
                if phase >= 2 {
                    for deg in [0.0f32, 90.0, 180.0, 270.0] {
                        let ang = deg.to_radians();
                        self.spawn_enemy_projectile(
                            bx,
                            by,
                            ang.cos() * 215.0,
                            ang.sin() * 215.0,
                            dmg * 0.68,
                            "assets/svg/projectiles/majin_stare_orb.svg",
                        );
                    }
                }
                let clone_svg = self.bosses[b_idx].majin_clone_svg();
                let ring_col = self.bosses[b_idx].majin_ring_color();
                let clone_spd = if phase == 1 { 165.0 } else { 190.0 };
                for (cx, cy) in saved.points {
                    self.spawn_majin_clone(b_idx, cx, cy, clone_svg, 1.20, clone_spd, Some(ring_col));
                }
                self.spawn_ring(bx, by, 115.0, [89, 230, 255, 242], 0.36);
                self.events.push(SimEvent::ScreenShake {
                    intensity: 7.0,
                    duration: 0.25,
                });
                self.events.push(SimEvent::PlaySfx("explosion"));
                self.bosses[b_idx].attack_timer = if phase == 1 { 1.65 } else { 1.25 };
            }
            "origin_x_void_cross" => {
                self.events.push(SimEvent::BossMessage(
                    "ORIGIN X MAJIN: [VOID_CROSS] > X_MARKED()".to_string(),
                ));
                let tx = saved.target_x;
                let ty = saved.target_y;
                self.vfx_sprites.push(VfxSpriteBurst {
                    sprite_path: "assets/svg/effects/majin_origin_x_cross.svg".to_string(),
                    x: tx,
                    y: ty,
                    rotation: 0.0,
                    start_scale: 0.65,
                    end_scale: 3.1,
                    color: [195, 240, 255, 245],
                    life: 0.42,
                    max_life: 0.42,
                });
                self.spawn_ring(tx, ty, 96.0, [76, 217, 255, 235], 0.34);

                let px = self.player.x;
                let py = self.player.y;
                let center_hit = (px - tx) * (px - tx) + (py - ty) * (py - ty)
                    <= saved.radius * saved.radius;
                let arm_hit = saved.points.iter().any(|&(ax, ay)| {
                    point_to_segment_dist_sq(px, py, tx, ty, ax, ay) <= 22.0 * 22.0
                });
                if center_hit || arm_hit {
                    self.damage_player(dmg * 0.85, save);
                }

                let boss_spd = if phase == 1 { 205.0 } else { 235.0 };
                for deg in [45.0f32, 135.0, 225.0, 315.0] {
                    let ang = deg.to_radians();
                    self.spawn_enemy_projectile(
                        bx,
                        by,
                        ang.cos() * boss_spd,
                        ang.sin() * boss_spd,
                        dmg * 0.68,
                        "assets/svg/projectiles/majin_origin_x_shard.svg",
                    );
                }
                let inward_spd = if phase == 1 { 165.0 } else { 190.0 };
                for &(cx, cy) in &saved.points {
                    let dx = tx - cx;
                    let dy = ty - cy;
                    let len = (dx * dx + dy * dy).sqrt().max(1e-5);
                    self.spawn_enemy_projectile(
                        cx,
                        cy,
                        (dx / len) * inward_spd,
                        (dy / len) * inward_spd,
                        dmg * 0.65,
                        "assets/svg/projectiles/majin_origin_x_shard.svg",
                    );
                }
                self.events.push(SimEvent::ScreenShake {
                    intensity: 6.0,
                    duration: 0.22,
                });
                self.events.push(SimEvent::PlaySfx("explosion"));
                self.bosses[b_idx].attack_timer = if phase == 1 { 1.55 } else { 1.20 };
            }
            "origin_x_crimson_spiral" => {
                self.events.push(SimEvent::BossMessage(
                    "ORIGIN X MAJIN: [CRIMSON_SPIRAL] > NULL_SPACE()".to_string(),
                ));
                for i in 0..14 {
                    let ang = (TAU / 14.0) * (i as f32) + 0.22;
                    let spd = if i % 2 == 0 { 185.0 } else { 235.0 };
                    self.spawn_enemy_projectile(
                        bx,
                        by,
                        ang.cos() * spd,
                        ang.sin() * spd,
                        dmg * 0.64,
                        "assets/svg/projectiles/majin_origin_x_shard.svg",
                    );
                }
                self.events.push(SimEvent::PlaySfx("explosion"));
                self.bosses[b_idx].attack_timer = if phase == 1 { 1.45 } else { 1.10 };
            }
            "origin_x_x_judgment" => {
                self.events.push(SimEvent::BossMessage(
                    "ORIGIN X MAJIN: [X_JUDGMENT] > ERASE_TARGET()".to_string(),
                ));
                let cx = saved.target_x;
                let cy = saved.target_y;
                for deg in [45.0f32, 135.0, 225.0, 315.0] {
                    let rad = deg.to_radians();
                    let sx = (cx + rad.cos() * 145.0).clamp(32.0, ARENA_WIDTH - 32.0);
                    let sy = (cy + rad.sin() * 145.0).clamp(32.0, ARENA_HEIGHT - 32.0);
                    self.spawn_enemy_projectile(
                        sx,
                        sy,
                        -rad.cos() * 240.0,
                        -rad.sin() * 240.0,
                        dmg * 0.72,
                        "assets/svg/projectiles/majin_origin_x_shard.svg",
                    );
                }
                self.events.push(SimEvent::PlaySfx("boss_warn"));
                self.bosses[b_idx].attack_timer = if phase == 1 { 1.50 } else { 1.15 };
            }
            "origin_x_echo_burst" => {
                self.events.push(SimEvent::BossMessage(
                    "ORIGIN X MAJIN: [ECHO_BURST] > INFINITE_RESONANCE()".to_string(),
                ));
                self.vfx_sprites.push(VfxSpriteBurst {
                    sprite_path: "assets/svg/effects/majin_origin_flash.svg".to_string(),
                    x: bx,
                    y: by,
                    rotation: 0.0,
                    start_scale: 0.55,
                    end_scale: 3.0,
                    color: [215, 245, 255, 245],
                    life: 0.38,
                    max_life: 0.38,
                });
                self.vfx_sprites.push(VfxSpriteBurst {
                    sprite_path: "assets/svg/effects/majin_origin_charge.svg".to_string(),
                    x: bx,
                    y: by,
                    rotation: 0.0,
                    start_scale: 0.60,
                    end_scale: 2.2,
                    color: [160, 230, 255, 240],
                    life: 0.32,
                    max_life: 0.32,
                });
                let dx = self.player.x - bx;
                let dy = self.player.y - by;
                if dx * dx + dy * dy <= saved.radius * saved.radius {
                    self.damage_player(dmg * 0.80, save);
                }

                let wave_count = if phase == 1 { 8 } else { 12 };
                for i in 0..wave_count {
                    let ang = (TAU / wave_count as f32) * (i as f32);
                    self.spawn_enemy_projectile(
                        bx,
                        by,
                        ang.cos() * 220.0,
                        ang.sin() * 220.0,
                        dmg * 0.66,
                        "assets/svg/projectiles/majin_origin_x_shard.svg",
                    );
                    let echo_ang = ang + PI / (wave_count as f32);
                    self.spawn_enemy_projectile(
                        bx,
                        by,
                        echo_ang.cos() * 155.0,
                        echo_ang.sin() * 155.0,
                        dmg * 0.62,
                        "assets/svg/projectiles/majin_ring_saw.svg",
                    );
                }

                let clone_svg = self.bosses[b_idx].majin_clone_svg();
                let ring_col = self.bosses[b_idx].majin_ring_color();
                let clone_spd = if phase == 1 { 165.0 } else { 190.0 };
                for (cx, cy) in saved.points {
                    self.spawn_majin_clone(b_idx, cx, cy, clone_svg, 1.25, clone_spd, Some(ring_col));
                    let aim = (self.player.y - cy).atan2(self.player.x - cx);
                    self.spawn_enemy_projectile(
                        cx,
                        cy,
                        aim.cos() * 195.0,
                        aim.sin() * 195.0,
                        dmg * 0.64,
                        "assets/svg/projectiles/majin_origin_x_shard.svg",
                    );
                }
                self.spawn_ring(bx, by, 95.0, [89, 230, 255, 240], 0.32);
                self.spawn_ring(bx, by, 135.0, [31, 82, 235, 220], 0.42);
                self.events.push(SimEvent::ScreenShake {
                    intensity: 6.5,
                    duration: 0.24,
                });
                self.events.push(SimEvent::PlaySfx("explosion"));
                self.bosses[b_idx].attack_timer = if phase == 1 { 1.50 } else { 1.15 };
            }
            "origin_x_rift_blitz" => {
                self.events.push(SimEvent::BossMessage(
                    "ORIGIN X MAJIN: [RIFT_BLITZ] > NO_ESCAPE()".to_string(),
                ));
                let old_x = bx;
                let old_y = by;
                let nx = saved.target_x.clamp(b_rad + 12.0, ARENA_WIDTH - b_rad - 12.0);
                let ny = saved.target_y.clamp(b_rad + 12.0, ARENA_HEIGHT - b_rad - 12.0);
                self.bosses[b_idx].x = nx;
                self.bosses[b_idx].y = ny;
                self.bosses[b_idx].flip_h = (self.player.x - nx) < 0.0;
                let flip = self.bosses[b_idx].flip_h;
                let idle_svg = self.bosses[b_idx].majin_idle_svg().to_string();
                self.bosses[b_idx].majin_afterimages.push(MajinAfterimage {
                    x: old_x,
                    y: old_y,
                    timer: 0.55,
                    max_timer: 0.55,
                    flip_h: flip,
                    sprite_path: idle_svg,
                });
                for i in 0..8 {
                    let ang = (TAU / 8.0) * (i as f32);
                    self.spawn_enemy_projectile(
                        nx,
                        ny,
                        ang.cos() * 210.0,
                        ang.sin() * 210.0,
                        dmg * 0.70,
                        "assets/svg/projectiles/majin_origin_x_shard.svg",
                    );
                }
                let base_ang = (self.player.y - ny).atan2(self.player.x - nx);
                let clone_svg = self.bosses[b_idx].majin_clone_svg();
                let ring_col = self.bosses[b_idx].majin_ring_color();
                for side_deg in [-60.0f32, 60.0] {
                    let ang = base_ang + side_deg.to_radians();
                    let cx = (nx + ang.cos() * 52.0).clamp(32.0, ARENA_WIDTH - 32.0);
                    let cy = (ny + ang.sin() * 52.0).clamp(32.0, ARENA_HEIGHT - 32.0);
                    self.spawn_majin_clone(b_idx, cx, cy, clone_svg, 1.15, 175.0, Some(ring_col));
                }
                self.events.push(SimEvent::PlaySfx("dash"));
                self.bosses[b_idx].attack_timer = 1.25;
            }
            _ => {}
        }
    }

    fn step_hacker_allies(
        &mut self,
        b_idx: usize,
        delta: f32,
        data: &GameData,
        save: &mut SaveData,
    ) {
        if !self.bosses[b_idx].ban_triggered && self.bosses[b_idx].phase == 2 {
            self.bosses[b_idx].ban_triggered = true;
            if self.bosses[b_idx].ally_prince.is_some() {
                self.bosses[b_idx].ally_prince = None;
                self.events.push(SimEvent::BossMessage(
                    "H4CK3R: [BAN HAMMER] > /ban The_Prince".to_string(),
                ));
                self.events.push(SimEvent::ScreenShake {
                    intensity: 9.0,
                    duration: 0.25,
                });
                self.events.push(SimEvent::PlaySfx("explosion"));
                self.bosses[b_idx].pending_king_ally_timer = Some(2.4);
            }
        }

        if let Some(t) = self.bosses[b_idx].pending_king_ally_timer.as_mut() {
            *t -= delta;
            if *t <= 0.0 {
                self.bosses[b_idx].pending_king_ally_timer = None;
                let kx = (self.player.x + 42.0).clamp(24.0, ARENA_WIDTH - 24.0);
                let ky = (self.player.y - 24.0).clamp(24.0, ARENA_HEIGHT - 24.0);
                self.bosses[b_idx].ally_king = Some(AllyNpc {
                    id: "the_king".to_string(),
                    x: kx,
                    y: ky,
                    flip_h: false,
                    hit_flash_timer: 0.0,
                });
                self.events.push(SimEvent::BossMessage(
                    "THE KING: You dare ban my son?! Face the Crown!".to_string(),
                ));
            }
        }

        let bx = self.bosses[b_idx].x;
        let by = self.bosses[b_idx].y;
        let t = self.run_elapsed * 1.8;

        if let Some(ap) = self.bosses[b_idx].ally_prince.as_mut() {
            let tx = bx + t.cos() * 95.0;
            let ty = by + t.sin() * 95.0;
            let blend = (delta * 3.5).clamp(0.0, 1.0);
            ap.x += (tx - ap.x) * blend;
            ap.y += (ty - ap.y) * blend;
            ap.flip_h = bx < ap.x;
        }
        if let Some(ak) = self.bosses[b_idx].ally_king.as_mut() {
            let tx = bx + (t + PI).cos() * 110.0;
            let ty = by + (t + PI).sin() * 110.0;
            let blend = (delta * 3.2).clamp(0.0, 1.0);
            ak.x += (tx - ak.x) * blend;
            ak.y += (ty - ak.y) * blend;
            ak.flip_h = bx < ak.x;
        }

        if self.bosses[b_idx].ally_prince.is_some() || self.bosses[b_idx].ally_king.is_some() {
            self.bosses[b_idx].ally_fire_timer -= delta;
            if self.bosses[b_idx].ally_fire_timer <= 0.0 {
                self.bosses[b_idx].ally_fire_timer = 0.85;
                self.events.push(SimEvent::PlaySfx("bolt"));
                self.damage_boss_idx(b_idx, 85.0, data, save);
            }
        }
    }

    fn step_hacker_passives(&mut self, b_idx: usize, delta: f32) {
        let mut blink_projs = Vec::new();
        let mut dilation: Option<(f32, f32)> = None;
        {
            let b = &mut self.bosses[b_idx];
            // 1. PulseBlink: micro-blink 55..90px + 4 cardinal projectiles
            b.pulse_blink_timer -= delta;
            if b.pulse_blink_timer <= 0.0 {
                b.pulse_blink_timer = if b.phase >= 2 { 0.8 } else { 1.5 };
                let ang = self.rng.gen_range(0.0..TAU);
                let dist = self.rng.gen_range(55.0..=90.0);
                b.x = (b.x + ang.cos() * dist).clamp(b.radius + 12.0, ARENA_WIDTH - b.radius - 12.0);
                b.y = (b.y + ang.sin() * dist).clamp(b.radius + 12.0, ARENA_HEIGHT - b.radius - 12.0);
                let proj_svg = b.proj_sprite();
                for deg in [0.0f32, 90.0, 180.0, 270.0] {
                    let a = deg.to_radians();
                    blink_projs.push((b.x, b.y, a.cos() * 170.0, a.sin() * 170.0, b.damage * 0.45, proj_svg));
                }
            }

            // 2. TimerRange: teleport near player (70..120px), speed up (cap 130), accelerate attack timer, brief time dilation
            b.timer_range_timer -= delta;
            if b.timer_range_timer <= 0.0 {
                b.timer_range_timer = 4.5;
                let ang = self.rng.gen_range(0.0..TAU);
                let dist = self.rng.gen_range(70.0..=120.0);
                b.x = (self.player.x + ang.cos() * dist)
                    .clamp(b.radius + 12.0, ARENA_WIDTH - b.radius - 12.0);
                b.y = (self.player.y + ang.sin() * dist)
                    .clamp(b.radius + 12.0, ARENA_HEIGHT - b.radius - 12.0);
                b.speed = (b.speed * 1.06).min(130.0);
                b.attack_timer = (b.attack_timer - 0.35).max(0.15);
                dilation = Some((0.25, 0.22));
            }

            // 3. LagRange: proximity lag spike within 160px
            b.lag_range_timer -= delta;
            if b.lag_range_timer <= 0.0 {
                b.lag_range_timer = 6.0;
                let dx = b.x - self.player.x;
                let dy = b.y - self.player.y;
                if dx * dx + dy * dy <= 160.0 * 160.0 {
                    self.events.push(SimEvent::BossMessage(
                        "H4CK3R: [LAG_RANGE] > packet_jitter()".to_string(),
                    ));
                    dilation = Some((0.20, 0.28));
                }
            }

            // 4. Backtrack: periodically rewind position and heal 8 HP
            b.backtrack_timer -= delta;
            if b.backtrack_timer <= 0.0 {
                b.backtrack_timer = 7.5;
                if let Some((sx, sy)) = b.backtrack_saved_pos {
                    b.x = sx.clamp(b.radius + 12.0, ARENA_WIDTH - b.radius - 12.0);
                    b.y = sy.clamp(b.radius + 12.0, ARENA_HEIGHT - b.radius - 12.0);
                    b.hp = (b.hp + 8.0).min(b.max_hp);
                    self.events.push(SimEvent::BossMessage(
                        "H4CK3R: [BACKTRACK] > rolling_back_state()".to_string(),
                    ));
                }
                b.backtrack_saved_pos = Some((b.x, b.y));
            }
        }

        if let Some((scale, dur)) = dilation {
            self.trigger_time_dilation(scale, dur);
        }
        for (x, y, vx, vy, dmg, sprite) in blink_projs {
            self.spawn_enemy_projectile(x, y, vx, vy, dmg, sprite);
        }
    }

    fn step_majin_effects(&mut self, b_idx: usize, delta: f32, save: &mut SaveData) {
        if self.bosses[b_idx].majin_note_beats_left > 0 {
            self.bosses[b_idx].majin_note_beat_timer -= delta;
            if self.bosses[b_idx].majin_note_beat_timer <= 0.0 {
                let beat_idx = self.bosses[b_idx].majin_note_beat_idx;
                self.fire_majin_note_beat(b_idx, beat_idx);
                let b = &mut self.bosses[b_idx];
                b.majin_note_beat_idx += 1;
                b.majin_note_beats_left -= 1;
                b.majin_note_beat_timer = if b.phase == 1 { 0.22 } else { 0.17 };
            }
        }
        if self.bosses[b_idx].majin_spiral_beats_left > 0 {
            self.bosses[b_idx].majin_spiral_beat_timer -= delta;
            if self.bosses[b_idx].majin_spiral_beat_timer <= 0.0 {
                let beat_idx = self.bosses[b_idx].majin_spiral_beat_idx;
                self.fire_majin_spiral_beat(b_idx, beat_idx);
                let b = &mut self.bosses[b_idx];
                b.majin_spiral_beat_idx += 1;
                b.majin_spiral_beats_left -= 1;
                b.majin_spiral_beat_timer = 0.13;
            }
        }

        // Clones chase player; on touch or expiry deal damage if <=36px, pop, and heal player +2 HP!
        let px = self.player.x;
        let py = self.player.y;
        let b_dmg = self.bosses[b_idx].damage;
        let pop_col = if self.bosses[b_idx].boss_id == "origin_x_majin" {
            [89, 224, 255, 235]
        } else {
            [158, 122, 255, 230]
        };

        let mut popped_clones = Vec::new();
        {
            let clones = &mut self.bosses[b_idx].majin_clones;
            for i in (0..clones.len()).rev() {
                clones[i].life -= delta;
                let dx = px - clones[i].x;
                let dy = py - clones[i].y;
                let d2 = dx * dx + dy * dy;
                if d2 > 1.0 {
                    let inv = 1.0 / d2.sqrt();
                    clones[i].x = (clones[i].x + dx * inv * clones[i].speed * delta)
                        .clamp(24.0, ARENA_WIDTH - 24.0);
                    clones[i].y = (clones[i].y + dy * inv * clones[i].speed * delta)
                        .clamp(24.0, ARENA_HEIGHT - 24.0);
                    clones[i].flip_h = dx < 0.0;
                }
                let ndx = px - clones[i].x;
                let ndy = py - clones[i].y;
                let nd2 = ndx * ndx + ndy * ndy;
                if clones[i].life <= 0.0 || nd2 <= 22.0 * 22.0 {
                    popped_clones.push((clones[i].x, clones[i].y, nd2 <= 36.0 * 36.0));
                    clones.swap_remove(i);
                }
            }
        }
        for (cx, cy, hit_player) in popped_clones {
            if hit_player {
                self.damage_player(b_dmg * 0.55, save);
            }
            self.spawn_ring(cx, cy, 38.0, pop_col, 0.24);
            self.vfx_sprites.push(VfxSpriteBurst {
                sprite_path: "assets/svg/effects/majin_clone_pop.svg".to_string(),
                x: cx,
                y: cy,
                rotation: 0.0,
                start_scale: 0.75,
                end_scale: 1.85,
                color: [235, 214, 255, 242],
                life: 0.25,
                max_life: 0.25,
            });
            self.events.push(SimEvent::PlaySfx("hit"));
            self.player.heal(2.0);
        }

        // Afterimages explode on timer expiry
        let mut exploded_afterimages = Vec::new();
        {
            let afters = &mut self.bosses[b_idx].majin_afterimages;
            for i in (0..afters.len()).rev() {
                afters[i].timer -= delta;
                if afters[i].timer <= 0.0 {
                    let a = afters.swap_remove(i);
                    exploded_afterimages.push((a.x, a.y));
                }
            }
        }
        for (ax, ay) in exploded_afterimages {
            let dx = self.player.x - ax;
            let dy = self.player.y - ay;
            if dx * dx + dy * dy <= 56.0 * 56.0 {
                self.damage_player(b_dmg * 0.85, save);
            }
            for k in 0..8 {
                let ang = (TAU / 8.0) * (k as f32);
                self.spawn_enemy_projectile(
                    ax,
                    ay,
                    ang.cos() * 165.0,
                    ang.sin() * 165.0,
                    b_dmg * 0.62,
                    "assets/svg/projectiles/majin_stare_orb.svg",
                );
            }
            self.spawn_lavender_shockwave(
                ax,
                ay,
                62.0,
                "assets/svg/effects/majin_vision_burst.svg",
                2.5,
            );
            self.events.push(SimEvent::ScreenShake {
                intensity: 4.5,
                duration: 0.20,
            });
            self.events.push(SimEvent::PlaySfx("explosion"));
        }
    }

    fn spawn_majin_clone(
        &mut self,
        b_idx: usize,
        x: f32,
        y: f32,
        sprite_path: &str,
        life: f32,
        speed: f32,
        ring_color: Option<[u8; 4]>,
    ) {
        self.bosses[b_idx].majin_clones.push(MajinClone {
            x,
            y,
            life,
            max_life: life,
            speed,
            flip_h: self.player.x < x,
            sprite_path: sprite_path.to_string(),
        });
        if let Some(col) = ring_color {
            self.spawn_ring(x, y, 28.0, col, 0.25);
        }
    }

    fn fire_majin_note_beat(&mut self, b_idx: usize, beat_idx: i32) {
        let (bx, by, dmg, phase, ring_col) = {
            let b = &self.bosses[b_idx];
            (b.x, b.y, b.damage, b.phase, b.majin_ring_color())
        };
        let card_spd = if phase == 1 { 190.0 } else { 215.0 };
        let diag_spd = if phase == 1 { 175.0 } else { 200.0 };
        let svg = "assets/svg/projectiles/majin_note_bolt.svg";
        if beat_idx % 2 == 0 || beat_idx >= 3 {
            for k in 0..4 {
                let ang = (TAU / 4.0) * (k as f32);
                self.spawn_enemy_projectile(
                    bx,
                    by,
                    ang.cos() * card_spd,
                    ang.sin() * card_spd,
                    dmg * 0.58,
                    svg,
                );
            }
        }
        if beat_idx % 2 == 1 || beat_idx >= 3 {
            for k in 0..4 {
                let ang = PI * 0.25 + (TAU / 4.0) * (k as f32);
                self.spawn_enemy_projectile(
                    bx,
                    by,
                    ang.cos() * diag_spd,
                    ang.sin() * diag_spd,
                    dmg * 0.58,
                    svg,
                );
            }
        }
        self.spawn_ring(bx, by, 34.0, ring_col, 0.18);
        self.events.push(SimEvent::PlaySfx("bolt"));
    }

    fn fire_majin_spiral_beat(&mut self, b_idx: usize, beat_idx: i32) {
        let (bx, by, dmg) = {
            let b = &self.bosses[b_idx];
            (b.x, b.y, b.damage)
        };
        let base_ang = (beat_idx as f32) * 0.42;
        let spd = 205.0 + (beat_idx as f32) * 10.0;
        for k in 0..4 {
            let ang = base_ang + (TAU / 4.0) * (k as f32);
            self.spawn_enemy_projectile(
                bx,
                by,
                ang.cos() * spd,
                ang.sin() * spd,
                dmg * 0.60,
                "assets/svg/projectiles/majin_treble_note.svg",
            );
        }
        self.spawn_ring(bx, by, 36.0, [173, 133, 255, 209], 0.16);
        self.events.push(SimEvent::PlaySfx("bolt"));
    }

    fn spawn_lavender_shockwave(
        &mut self,
        x: f32,
        y: f32,
        max_rad: f32,
        svg_path: &str,
        end_scale: f32,
    ) {
        self.spawn_ring(x, y, max_rad, [158, 115, 255, 242], 0.40);
        self.spawn_ring(x, y, max_rad * 0.72, [214, 184, 255, 230], 0.30);
        self.vfx_sprites.push(VfxSpriteBurst {
            sprite_path: svg_path.to_string(),
            x,
            y,
            rotation: 0.0,
            start_scale: 0.65,
            end_scale,
            color: [235, 214, 255, 242],
            life: 0.38,
            max_life: 0.38,
        });
    }

    fn spawn_origin_x_flash_burst(&mut self, b_idx: usize, burst_count: usize, proj_speed: f32) {
        let (bx, by, dmg) = {
            let b = &self.bosses[b_idx];
            (b.x, b.y, b.damage)
        };
        self.spawn_ring(bx, by, 120.0, [235, 250, 255, 250], 0.45);
        self.spawn_ring(bx, by, 165.0, [61, 173, 255, 235], 0.52);
        self.spawn_ring(bx, by, 205.0, [25, 56, 217, 217], 0.60);
        self.vfx_sprites.push(VfxSpriteBurst {
            sprite_path: "assets/svg/effects/majin_origin_flash.svg".to_string(),
            x: bx,
            y: by,
            rotation: 0.0,
            start_scale: 0.45,
            end_scale: 4.4,
            color: [255, 255, 255, 250],
            life: 0.42,
            max_life: 0.42,
        });
        self.events.push(SimEvent::ScreenShake {
            intensity: 14.0,
            duration: 0.35,
        });
        self.events.push(SimEvent::PlaySfx("explosion"));
        for i in 0..burst_count {
            let ang = (TAU / burst_count as f32) * (i as f32);
            let svg = if i % 2 == 0 {
                "assets/svg/projectiles/majin_origin_x_shard.svg"
            } else {
                "assets/svg/projectiles/majin_ring_saw.svg"
            };
            self.spawn_enemy_projectile(
                bx,
                by,
                ang.cos() * proj_speed,
                ang.sin() * proj_speed,
                dmg * 0.78,
                svg,
            );
        }
    }

    fn damage_boss_idx(
        &mut self,
        b_idx: usize,
        raw_amount: f32,
        data: &GameData,
        save: &mut SaveData,
    ) {
        if self.bosses[b_idx].is_dead {
            return;
        }
        let block_active = self.bosses[b_idx].block_timer > 0.0;
        let final_amount = raw_amount * if block_active { 0.35 } else { 1.0 };
        if block_active && self.bosses[b_idx].deflect_cd_timer <= 0.0 {
            self.bosses[b_idx].deflect_cd_timer = 0.35;
            let bx = self.bosses[b_idx].x;
            let by = self.bosses[b_idx].y;
            let aim = (self.player.y - by).atan2(self.player.x - bx);
            let dmg = self.bosses[b_idx].damage * 0.45;
            let svg = self.bosses[b_idx].proj_sprite();
            self.spawn_enemy_projectile(bx, by, aim.cos() * 175.0, aim.sin() * 175.0, dmg, svg);
        }

        let (phase_now, hp_now, max_hp, boss_id) = {
            let b = &mut self.bosses[b_idx];
            b.hp = (b.hp - final_amount).max(0.0);
            b.hit_flash_timer = 0.10;
            (b.phase, b.hp, b.max_hp, b.boss_id.clone())
        };

        if phase_now == 1 && hp_now > 0.0 && hp_now <= max_hp * 0.5 {
            self.trigger_boss_phase_2(b_idx, data);
        }
        if boss_id == "h4ck3r"
            && self.bosses[b_idx].phase == 2
            && self.bosses[b_idx].hp > 0.0
            && self.bosses[b_idx].hp <= max_hp * 0.25
        {
            self.trigger_hacker_phase_3(b_idx);
        }

        if self.bosses[b_idx].hp <= 0.0 {
            self.kill_boss_idx(b_idx, data, save);
        }
    }

    fn trigger_boss_phase_2(&mut self, b_idx: usize, data: &GameData) {
        let boss_id = self.bosses[b_idx].boss_id.clone();
        if boss_id == "majin_sonic" {
            let (bx, by, dmg) = {
                let b = &mut self.bosses[b_idx];
                b.phase = 2;
                b.speed *= 1.15;
                b.damage *= 1.10;
                b.hp = b.hp.max(b.max_hp * 0.60);
                b.hit_flash_timer = 0.0;
                b.telegraph = None;
                b.dash_timer = 0.0;
                b.majin_note_beats_left = 0;
                b.majin_spiral_beats_left = 0;
                b.attack_timer = 0.65;
                (b.x, b.y, b.damage)
            };
            self.events.push(SimEvent::BossMessage(
                "MAJIN SONIC: ENCORE ACT! FUN IS INFINITE!".to_string(),
            ));
            self.events.push(SimEvent::MajinQuoteSvg(
                "assets/svg/ui/majin_quote_fun_is_infinite.svg".to_string(),
            ));
            self.events.push(SimEvent::PlaySfx("boss_spawn"));
            self.events.push(SimEvent::ScreenShake {
                intensity: 4.5,
                duration: 0.25,
            });
            self.spawn_lavender_shockwave(
                bx,
                by,
                92.0,
                "assets/svg/effects/majin_infinite_shockwave.svg",
                3.8,
            );
            for i in 0..12 {
                let ang = (TAU / 12.0) * (i as f32);
                self.spawn_enemy_projectile(
                    bx,
                    by,
                    ang.cos() * 175.0,
                    ang.sin() * 175.0,
                    dmg * 0.72,
                    "assets/svg/projectiles/majin_note_bolt.svg",
                );
            }
            return;
        }

        if boss_id == "origin_x_majin" {
            {
                let b = &mut self.bosses[b_idx];
                b.phase = 2;
                b.speed *= 1.15;
                b.damage *= 1.12;
                b.hp = b.hp.max(b.max_hp * 0.60);
                b.hit_flash_timer = 0.0;
                b.telegraph = None;
                b.dash_timer = 0.0;
                b.majin_note_beats_left = 0;
                b.majin_spiral_beats_left = 0;
                b.origin_aura_active = true;
                b.attack_timer = 0.60;
            }
            self.events.push(SimEvent::BossMessage(
                "ORIGIN X MAJIN: [OVERDRIVE] > FUN IS ETERNAL!".to_string(),
            ));
            self.events.push(SimEvent::MajinQuoteSvg(
                "assets/svg/ui/majin_quote_origin_x.svg".to_string(),
            ));
            self.events.push(SimEvent::PlaySfx("boss_spawn"));
            self.spawn_origin_x_flash_burst(b_idx, 16, 205.0);
            return;
        }

        let (bx, by, dmg, proj_svg) = {
            let b = &mut self.bosses[b_idx];
            b.phase = 2;
            b.speed *= 1.15;
            b.damage *= 1.10;
            b.hp = b.hp.max(b.max_hp * 0.60);
            (b.x, b.y, b.damage, b.proj_sprite())
        };
        self.events.push(SimEvent::PlaySfx("boss_spawn"));
        self.events.push(SimEvent::ScreenShake {
            intensity: 3.2,
            duration: 0.25,
        });
        let count = if matches!(boss_id.as_str(), "rune_sovereign" | "crimson_seraph") {
            12
        } else {
            10
        };
        for i in 0..count {
            let ang = (TAU / count as f32) * (i as f32);
            self.spawn_enemy_projectile(
                bx,
                by,
                ang.cos() * 145.0,
                ang.sin() * 145.0,
                dmg * 0.9,
                proj_svg,
            );
        }
        self.summon_boss_troops(b_idx, 6, data);
    }

    fn trigger_hacker_phase_3(&mut self, b_idx: usize) {
        let b = &mut self.bosses[b_idx];
        b.phase = 3;
        if b.ally_king.is_some() {
            b.ally_king = None;
            self.events.push(SimEvent::BossMessage(
                "H4CK3R: [BAN HAMMER] > /ban The_King".to_string(),
            ));
            let max_hp = self.player.max_hp;
            self.player.heal(max_hp);
        }
        b.speed *= 1.05;
        b.damage *= 1.45;
        self.events.push(SimEvent::BossMessage(
            "H4CK3R: [KERNEL_PANIC // PHASE 3] > ALL_HAX_OVERCLOCKED()".to_string(),
        ));
        self.events.push(SimEvent::PlaySfx("boss_spawn"));
        self.events.push(SimEvent::ScreenShake {
            intensity: 14.0,
            duration: 0.35,
        });
    }

    fn summon_boss_troops(&mut self, b_idx: usize, count: usize, data: &GameData) {
        if !self.bosses[b_idx].uses_generic_phase2_minions() || count == 0 {
            return;
        }
        let bx = self.bosses[b_idx].x;
        let by = self.bosses[b_idx].y;
        let troop_id = match self.bosses[b_idx].boss_id.as_str() {
            "thorn_warden" => "thorn_wisp",
            "rune_sovereign" => "rune_sentinel",
            "glacial_monarch" => "frost_wraith",
            "crimson_seraph" => "blood_zealot",
            "the_king" => "mini_prince",
            _ => "ember_imp",
        };
        for i in 0..count {
            let ang = (TAU / count as f32) * (i as f32);
            self.spawn_enemy(
                troop_id,
                bx + ang.cos() * 38.0,
                by + ang.sin() * 38.0,
                1.0,
                1.0,
                data,
            );
        }
    }

    fn kill_boss_idx(&mut self, b_idx: usize, data: &GameData, save: &mut SaveData) {
        let (boss_id, boss_name, bx, by, xp_value) = {
            let b = &mut self.bosses[b_idx];
            b.is_dead = true;
            b.telegraph = None;
            b.majin_clones.clear();
            b.majin_afterimages.clear();
            b.majin_note_beats_left = 0;
            b.majin_spiral_beats_left = 0;
            (
                b.boss_id.clone(),
                b.boss_name.clone(),
                b.x,
                b.y,
                b.xp_value,
            )
        };

        self.time_scale = 1.0;
        self.time_scale_timer = 0.0;
        self.controls_reversed = false;
        self.controls_reversed_timer = 0.0;
        self.run_kills += 1;

        if boss_id == "void_harbinger" && save.unlock_achievement("harbinger_down", data) {
            self.events
                .push(SimEvent::AchievementUnlocked("harbinger_down".to_string()));
        }
        self.events.push(SimEvent::BossDefeated {
            boss_id: boss_id.clone(),
            boss_name,
        });

        self.spawn_xp_pickup(bx, by, xp_value);
        self.spawn_pickup(PickupKind::VoidShard, bx + 12.0, by, 15);
        self.spawn_pickup(PickupKind::HealthOrb, bx - 12.0, by, 25);

        if boss_id == "the_prince" {
            self.spawn_pickup(PickupKind::FullHealBoost, bx, by, 100);
            self.spawn_pickup(PickupKind::Chest, bx + 20.0, by, 25);
            self.events.push(SimEvent::BossMessage(
                "THE PRINCE FALLS — 100% HEALTH BOOST! THE KING DESCENDS...".to_string(),
            ));
            self.pending_king_spawn_timer = Some(1.5);
            return;
        }

        if matches!(
            boss_id.as_str(),
            "archon_of_ashes"
                | "thorn_warden"
                | "rune_sovereign"
                | "glacial_monarch"
                | "crimson_seraph"
                | "the_king"
                | "h4ck3r"
                | "majin_sonic"
                | "origin_x_majin"
        ) {
            self.finish_run(true, save);
        }
    }

    // ------------------------------------------------------------------------
    // VFX, Damage Numbers, Time Dilation & Run End
    // ------------------------------------------------------------------------

    fn trigger_time_dilation(&mut self, scale: f32, real_duration: f32) {
        self.time_scale = scale.clamp(0.05, 1.0);
        self.time_scale_timer = self.time_scale_timer.max(real_duration);
    }

    fn trigger_hitstop(&mut self, duration: f32) {
        self.events.push(SimEvent::Hitstop { duration });
        self.trigger_time_dilation(0.08, duration);
    }

    fn spawn_ring(&mut self, x: f32, y: f32, max_radius: f32, color: [u8; 4], duration: f32) {
        self.vfx_rings.push(VfxRing {
            x,
            y,
            radius: 6.0,
            max_radius,
            color,
            life: duration,
            max_life: duration.max(0.01),
        });
    }

    fn spawn_damage_number(&mut self, x: f32, y: f32, amount: f32, is_crit: bool, save: &SaveData) {
        if !save.settings.damage_numbers {
            return;
        }
        if self.damage_numbers.len() >= MAX_DAMAGE_NUMBERS {
            self.damage_numbers.remove(0);
        }
        let life = if is_crit { 0.62 } else { 0.48 };
        self.damage_numbers.push(DamageNumber {
            x: x - 8.0,
            y: y - 14.0,
            vx: self.rng.gen_range(-10.0..=10.0),
            vy: if is_crit { -38.0 } else { -26.0 },
            amount: if amount > 0.0 {
                (amount.round() as i32).max(1)
            } else {
                0
            },
            is_crit,
            life,
            max_life: life,
        });
    }

    fn step_vfx(&mut self, delta: f32) {
        for i in (0..self.vfx_rings.len()).rev() {
            let r = &mut self.vfx_rings[i];
            r.life -= delta;
            if r.life <= 0.0 {
                self.vfx_rings.swap_remove(i);
            } else {
                let t = 1.0 - (r.life / r.max_life);
                r.radius = 8.0 + (r.max_radius - 8.0) * t;
            }
        }
        self.vfx_slashes.retain_mut(|s| {
            s.life -= delta;
            s.life > 0.0
        });
        self.vfx_chains.retain_mut(|c| {
            c.life -= delta;
            c.life > 0.0
        });
        self.vfx_sprites.retain_mut(|s| {
            s.life -= delta;
            s.life > 0.0
        });
        self.damage_numbers.retain_mut(|d| {
            d.life -= delta;
            d.x += d.vx * delta;
            d.y += d.vy * delta;
            d.life > 0.0
        });
    }

    pub fn get_summary_data(&self) -> (Vec<EquippedWeaponSummary>, Vec<EquippedPassiveSummary>) {
        let weapons = self
            .weapons
            .iter()
            .map(|w| EquippedWeaponSummary {
                id: w.id.clone(),
                name: w.name.clone(),
                level: w.level,
                evolved: w.is_evolved,
            })
            .collect();
        let mut passives: Vec<EquippedPassiveSummary> = self
            .passives
            .iter()
            .map(|(id, &level)| EquippedPassiveSummary {
                id: id.clone(),
                level,
            })
            .collect();
        passives.sort_by(|a, b| a.id.cmp(&b.id));
        (weapons, passives)
    }

    pub fn finish_run(&mut self, victory: bool, save: &mut SaveData) {
        if !self.is_run_active {
            return;
        }
        self.is_run_active = false;
        self.controls_reversed = false;
        self.time_scale = 1.0;

        // Note: shards_earned formula from game_state.gd
        let base_shards = self.run_shards_earned
            + (self.run_kills as i64 / 8)
            + (self.run_elapsed / 15.0) as i64
            + if victory { 100 } else { 0 };
        let greed_rank = save.get_meta_rank("meta_greed") as f32;
        let shard_mult = 1.0 + greed_rank * 0.15;
        let total_shards = ((base_shards as f32) * shard_mult).round() as i64;

        let (weapons, passives) = self.get_summary_data();
        let summary = RunSummary {
            victory,
            character_id: self.player.character_id.clone(),
            stage_id: self.stage_id.clone(),
            elapsed: self.run_elapsed,
            kills: self.run_kills,
            level: self.player_level,
            damage_dealt: self.run_damage_dealt,
            shards_earned: total_shards,
            weapons,
            passives,
        };
        self.last_summary = Some(summary.clone());
        self.events.push(SimEvent::RunEnded { victory, summary });
    }

    /// Commits the finished run summary to `SaveData` using loaded `GameData`.
    pub fn commit_summary_to_save(&self, data: &GameData, save: &mut SaveData) {
        if let Some(summary) = &self.last_summary {
            save.record_run(summary, data);
        }
    }

    // ------------------------------------------------------------------------
    // Dev Console Helpers
    // ------------------------------------------------------------------------

    pub fn dev_skip_time(&mut self, target_elapsed: f32) {
        self.run_elapsed = target_elapsed.max(0.0);
    }

    pub fn dev_grant_level(&mut self, data: &GameData) {
        let threshold = self.next_xp_threshold;
        self.add_xp(threshold, data);
    }

    pub fn dev_full_heal(&mut self) {
        let max_hp = self.player.max_hp;
        self.player.heal(max_hp.max(9999.0));
    }

    pub fn dev_toggle_god_mode(&mut self) -> bool {
        self.player.god_mode = !self.player.god_mode;
        self.player.god_mode
    }
}

fn point_to_segment_dist_sq(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let abx = bx - ax;
    let aby = by - ay;
    let len2 = abx * abx + aby * aby;
    if len2 <= 1e-6 {
        let dx = px - ax;
        let dy = py - ay;
        return dx * dx + dy * dy;
    }
    let t = (((px - ax) * abx + (py - ay) * aby) / len2).clamp(0.0, 1.0);
    let proj_x = ax + abx * t;
    let proj_y = ay + aby * t;
    let dx = px - proj_x;
    let dy = py - proj_y;
    dx * dx + dy * dy
}

fn desired_direction(e: &EnemyUnit, player_x: f32, player_y: f32) -> (f32, f32) {
    let dx = player_x - e.x;
    let dy = player_y - e.y;
    let d2 = dx * dx + dy * dy;
    if d2 < 1e-6 {
        return (0.0, 0.0);
    }
    let dist = d2.sqrt();
    let nx = dx / dist;
    let ny = dy / dist;
    let perp_x = -ny;
    let perp_y = nx;
    let flank_sign = if e.sim_id % 2 == 0 { 1.0 } else { -1.0 };

    let (raw_x, raw_y) = match e.ai_type {
        1 | 5 => {
            let w = if dist > 48.0 { 0.45 * flank_sign } else { 0.0 };
            (nx + perp_x * w, ny + perp_y * w)
        }
        2 | 4 => {
            let (min_r, max_r) = if e.ai_type == 4 {
                (130.0, 175.0)
            } else {
                (95.0, 135.0)
            };
            if dist < min_r {
                (
                    -nx * 0.8 + perp_x * 0.4 * flank_sign,
                    -ny * 0.8 + perp_y * 0.4 * flank_sign,
                )
            } else if dist <= max_r {
                (perp_x * flank_sign, perp_y * flank_sign)
            } else {
                (nx, ny)
            }
        }
        6 | 7 => {
            let lateral = if dist > 60.0 { 0.2 * flank_sign } else { 0.0 };
            (nx + perp_x * lateral, ny + perp_y * lateral)
        }
        _ => (nx, ny),
    };

    let mag2 = raw_x * raw_x + raw_y * raw_y;
    if mag2 > 1e-6 {
        let inv = 1.0 / mag2.sqrt();
        (raw_x * inv, raw_y * inv)
    } else {
        (0.0, 0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn load_data() -> GameData {
        GameData::load_from_dir(".").unwrap()
    }

    #[test]
    fn arena_dimensions_and_safe_spawn_zone() {
        let data = load_data();
        let save = SaveData::default();
        let arena = ArenaState::new(&data, &save, "vael", "forgotten_forest", 42);
        assert_eq!(arena.layout.tiles.len(), TILES_X * TILES_Y);
        assert!(!arena.layout.obstacles.is_empty());
        assert!(!arena.layout.hazards.is_empty());
        assert!((arena.player.x - 800.0).abs() < 1e-3);
        assert!((arena.player.y - 800.0).abs() < 1e-3);
        for obs in &arena.layout.obstacles {
            let d = ((obs.x - 800.0).powi(2) + (obs.y - 800.0).powi(2)).sqrt();
            assert!(d >= 64.0);
        }
    }

    #[test]
    fn majin_and_hacker_player_hp_and_regen() {
        let data = load_data();
        let mut save = SaveData::default();

        // Majin stage: 600 HP + 0.5 HP / 0.5s regen + Majin Sonic spawn
        let mut majin = ArenaState::new(&data, &save, "vael", "endless_majin", 99);
        assert!((majin.player.max_hp - 600.0).abs() < 1e-3);
        while majin.is_awaiting_upgrade() {
            assert!(majin.apply_upgrade_index(0, &data, &mut save));
        }
        majin.step(0.016, PlayerInput::default(), &data, &mut save);
        assert!(majin.bosses.iter().any(|b| b.boss_id == "majin_sonic"));

        majin.player.current_hp = 500.0;
        majin.player.regen_timer = 0.0;
        majin.step(0.016, PlayerInput::default(), &data, &mut save);
        // Step 0.5s total for 0.5 HP regen
        for _ in 0..5 {
            majin.step(0.1, PlayerInput::default(), &data, &mut save);
        }
        assert!(majin.player.current_hp >= 500.5);

        // H4ck3r fight: 700 HP + 2.0 HP / 1.0s regen
        let mut hacker = ArenaState::new_hacker_encounter(&data, &save, "vael", 77);
        assert!((hacker.player.max_hp - 700.0).abs() < 1e-3);
        while hacker.is_awaiting_upgrade() {
            assert!(hacker.apply_upgrade_index(0, &data, &mut save));
        }
        for _ in 0..4 {
            hacker.step(0.1, PlayerInput::default(), &data, &mut save);
        }
        assert!(hacker.bosses.iter().any(|b| b.boss_id == "h4ck3r"));
        hacker.player.current_hp = 600.0;
        hacker.player.regen_timer = 0.0;
        for _ in 0..11 {
            hacker.step(0.1, PlayerInput::default(), &data, &mut save);
        }
        assert!(hacker.player.current_hp >= 602.0);
    }

    #[test]
    fn prince_spawns_king_and_hacker_phase2_bans_prince() {
        let data = load_data();
        let mut save = SaveData::default();
        let mut arena = ArenaState::new(&data, &save, "kael", "the_kingdom", 123);
        arena.simulation_no_autospawn = true;

        let bid = arena.spawn_boss("the_prince", 1.0, &data).unwrap();
        let prince_hp = arena.bosses[0].hp;
        arena.damage_target(bid, prince_hp + 100.0, 0.0, 800.0, 800.0, 0.0, None, &data, &mut save);
        assert!(arena.is_run_active);
        assert!(arena.pending_king_spawn_timer.is_some());
        assert!(arena
            .pickups
            .iter()
            .any(|p| p.kind == PickupKind::FullHealBoost));

        for _ in 0..20 {
            arena.step(0.1, PlayerInput::default(), &data, &mut save);
        }
        assert!(arena.bosses.iter().any(|b| b.boss_id == "the_king"));
    }

    #[test]
    fn ban_gem_triggers_player_banned() {
        let data = load_data();
        let mut save = SaveData::default();
        let mut arena = ArenaState::new(&data, &save, "vael", "the_kingdom", 7);
        arena.simulation_no_autospawn = true;
        arena.spawn_pickup(PickupKind::BanGem, arena.player.x, arena.player.y, 1);
        arena.step(0.016, PlayerInput::default(), &data, &mut save);
        assert!(arena.player_banned);
        assert!(!arena.is_run_active);
    }

    #[test]
    fn majin_clone_heals_player_2_hp() {
        let data = load_data();
        let mut save = SaveData::default();
        let mut arena = ArenaState::new(&data, &save, "vael", "endless_majin", 55);
        while arena.is_awaiting_upgrade() {
            arena.apply_upgrade_index(0, &data, &mut save);
        }
        arena.step(0.016, PlayerInput::default(), &data, &mut save);
        assert!(!arena.bosses.is_empty());
        arena.player.current_hp = 400.0;
        arena.player.god_mode = true;
        let clone_svg = arena.bosses[0].majin_clone_svg();
        let px = arena.player.x;
        let py = arena.player.y;
        arena.spawn_majin_clone(0, px, py, clone_svg, 1.0, 120.0, None);
        arena.step(0.016, PlayerInput::default(), &data, &mut save);
        assert!((arena.player.current_hp - 402.0).abs() < 1e-3);
    }

    #[test]
    fn player_abilities_weapons_and_level_up_choices() {
        let data = load_data();
        let mut save = SaveData::default();

        for (cid, expected_ab) in [
            ("vael", "phase_dash"),
            ("lyra", "nova_pulse"),
            ("kael", "aegis_slam"),
        ] {
            let mut arena = ArenaState::new(&data, &save, cid, "forgotten_forest", 10);
            arena.simulation_no_autospawn = true;
            assert_eq!(arena.player.ability_id, expected_ab);
            let eid = arena.spawn_enemy("void_mite", arena.player.x + 25.0, arena.player.y, 1.0, 1.0, &data).unwrap();
            arena.step(
                0.016,
                PlayerInput {
                    move_x: 1.0,
                    move_y: 0.0,
                    activate_ability: true,
                },
                &data,
                &mut save,
            );
            assert!(arena.player.ability_cd_remaining > 0.0);
            if expected_ab == "phase_dash" {
                assert!(arena.player.dash_timer > 0.0);
            } else if expected_ab == "aegis_slam" {
                assert!(arena.player.ward_timer > 0.0);
            }
            let _ = eid;
        }

        let mut arena = ArenaState::new(&data, &save, "vael", "forgotten_forest", 11);
        arena.simulation_no_autospawn = true;
        arena.add_xp(50, &data);
        assert!(arena.player_level >= 2);
        assert!(arena.is_awaiting_upgrade());
        assert_eq!(arena.pending_choices.len(), 3);
        while arena.is_awaiting_upgrade() {
            assert!(arena.apply_upgrade_index(0, &data, &mut save));
        }
    }

    #[test]
    fn hacker_phases_passives_and_origin_x_phase2() {
        let data = load_data();
        let mut save = SaveData::default();

        let mut hacker = ArenaState::new_hacker_encounter(&data, &save, "vael", 77);
        while hacker.is_awaiting_upgrade() {
            hacker.apply_upgrade_index(0, &data, &mut save);
        }
        for _ in 0..4 {
            hacker.step(0.1, PlayerInput::default(), &data, &mut save);
        }
        assert!(hacker.bosses[0].ally_prince.is_some());

        // Trigger Phase 2 (<= 50% HP) -> bans Prince, spawns King after 2.4s
        let bid = hacker.bosses[0].sim_id;
        let max_hp = hacker.bosses[0].max_hp;
        hacker.damage_target(bid, max_hp * 0.55, 0.0, 800.0, 800.0, 0.0, None, &data, &mut save);
        assert_eq!(hacker.bosses[0].phase, 2);
        hacker.step(0.05, PlayerInput::default(), &data, &mut save);
        assert!(hacker.bosses[0].ally_prince.is_none());
        for _ in 0..25 {
            hacker.step(0.1, PlayerInput::default(), &data, &mut save);
        }
        assert!(hacker.bosses[0].ally_king.is_some());

        // Step 8s so PulseBlink, TimerRange, LagRange, Backtrack all trigger
        hacker.player.god_mode = true;
        for _ in 0..80 {
            hacker.step(0.1, PlayerInput::default(), &data, &mut save);
        }
        assert!(hacker.bosses[0].backtrack_saved_pos.is_some());

        // Trigger Phase 3 (<= 25% HP) -> bans King & exposes kernel_panic
        let cur_hp = hacker.bosses[0].hp;
        hacker.damage_target(bid, cur_hp - max_hp * 0.15, 0.0, 800.0, 800.0, 0.0, None, &data, &mut save);
        assert_eq!(hacker.bosses[0].phase, 3);
        assert!(hacker.bosses[0].get_attack_patterns().contains(&"kernel_panic"));

        // Origin X Majin intro + Phase 2
        let mut ox = ArenaState::new(&data, &save, "vael", "origin_x", 88);
        while ox.is_awaiting_upgrade() {
            ox.apply_upgrade_index(0, &data, &mut save);
        }
        for _ in 0..10 {
            ox.step(0.1, PlayerInput::default(), &data, &mut save);
        }
        assert!(!ox.bosses.is_empty());
        assert!(!ox.bosses[0].origin_intro_playing);
        let obid = ox.bosses[0].sim_id;
        let omax = ox.bosses[0].max_hp;
        ox.damage_target(obid, omax * 0.55, 0.0, 800.0, 800.0, 0.0, None, &data, &mut save);
        assert_eq!(ox.bosses[0].phase, 2);
        assert!(ox.bosses[0].get_attack_patterns().contains(&"origin_x_rift_blitz"));
        assert!(ox.bosses[0].get_attack_patterns().contains(&"origin_x_void_cross"));
        assert!(ox.bosses[0].get_attack_patterns().contains(&"origin_x_echo_burst"));
    }

    #[test]
    fn majin_sonic_spawns_two_mini_80hp_majins_every_20s() {
        let data = load_data();
        let mut save = SaveData::default();
        let mut majin = ArenaState::new(&data, &save, "vael", "endless_majin", 101);
        assert_eq!(majin.secret_boss_id.as_deref(), Some("majin_sonic"));
        assert!(majin.simulation_no_autospawn);
        while majin.is_awaiting_upgrade() {
            assert!(majin.apply_upgrade_index(0, &data, &mut save));
        }
        majin.player.god_mode = true;
        majin.step(0.05, PlayerInput::default(), &data, &mut save);
        assert!(majin.bosses.iter().any(|b| b.boss_id == "majin_sonic"));
        assert!(majin.enemies.is_empty());

        // Move player near a corner to verify off-screen/corner dist >= 360px holds even near edges.
        majin.player.x = 60.0;
        majin.player.y = 60.0;
        majin.weapons.clear();

        // Advance 19.5s -> still no mini Majin Sonics
        for _ in 0..195 {
            majin.step(0.1, PlayerInput::default(), &data, &mut save);
        }
        assert_eq!(
            majin.enemies.iter().filter(|e| e.archetype_id == "mini_majin").count(),
            0
        );

        // Advance past 20.0s -> 2 mini 80 HP Majin Sonics spawn at dist >= 360px
        for _ in 0..5 {
            majin.step(0.1, PlayerInput::default(), &data, &mut save);
        }
        let minis: Vec<&EnemyUnit> = majin
            .enemies
            .iter()
            .filter(|e| e.archetype_id == "mini_majin")
            .collect();
        assert_eq!(minis.len(), 2);
        for m in &minis {
            assert!((m.max_hp - 80.0).abs() < 1e-3);
            assert!((m.hp - 80.0).abs() < 1e-3);
            let dist = (m.x - majin.player.x).hypot(m.y - majin.player.y);
            assert!(dist >= 360.0, "expected offscreen spawn >= 360px (got {dist})");
        }
        let prev_dists: Vec<f32> = minis
            .iter()
            .map(|m| (m.x - majin.player.x).hypot(m.y - majin.player.y))
            .collect();

        // Verify they chase the player
        majin.step(0.5, PlayerInput::default(), &data, &mut save);
        for (idx, m) in majin
            .enemies
            .iter()
            .filter(|e| e.archetype_id == "mini_majin")
            .enumerate()
        {
            let new_dist = (m.x - majin.player.x).hypot(m.y - majin.player.y);
            assert!(new_dist < prev_dists[idx], "mini majin should chase player");
        }

        // Advance another 20s -> 2 more spawn (total 4)
        for _ in 0..200 {
            majin.step(0.1, PlayerInput::default(), &data, &mut save);
        }
        assert_eq!(
            majin.enemies.iter().filter(|e| e.archetype_id == "mini_majin").count(),
            4
        );
    }

    #[test]
    fn origin_x_new_abilities_execute_and_secret_boss_ids_set() {
        let data = load_data();
        let mut save = SaveData::default();

        let hacker = ArenaState::new_hacker_encounter(&data, &save, "vael", 77);
        assert!(hacker.simulation_no_autospawn);
        assert_eq!(hacker.secret_boss_id.as_deref(), Some("h4ck3r"));

        let mut ox = ArenaState::new(&data, &save, "vael", "origin_x", 88);
        assert!(ox.simulation_no_autospawn);
        assert_eq!(ox.secret_boss_id.as_deref(), Some("origin_x_majin"));
        while ox.is_awaiting_upgrade() {
            ox.apply_upgrade_index(0, &data, &mut save);
        }
        for _ in 0..10 {
            ox.step(0.1, PlayerInput::default(), &data, &mut save);
        }
        assert!(!ox.bosses[0].origin_intro_playing);

        // Execute origin_x_void_cross
        ox.start_telegraph_for_pattern(0, "origin_x_void_cross");
        assert_eq!(
            ox.bosses[0].telegraph.as_ref().map(|t| t.pattern.as_str()),
            Some("origin_x_void_cross")
        );
        let tel_vc = ox.bosses[0].telegraph.take().unwrap();
        let before_projs = ox.enemy_projectiles.len();
        let hp_before = ox.player.current_hp;
        ox.execute_telegraph_pattern(0, tel_vc, &data, &mut save);
        assert!(ox.enemy_projectiles.len() > before_projs);
        assert!(ox.player.current_hp < hp_before);

        // Reset invuln and execute origin_x_echo_burst
        ox.player.invuln_timer = 0.0;
        ox.start_telegraph_for_pattern(0, "origin_x_echo_burst");
        assert_eq!(
            ox.bosses[0].telegraph.as_ref().map(|t| t.pattern.as_str()),
            Some("origin_x_echo_burst")
        );
        let tel_eb = ox.bosses[0].telegraph.take().unwrap();
        let before_projs2 = ox.enemy_projectiles.len();
        let before_clones = ox.bosses[0].majin_clones.len();
        ox.execute_telegraph_pattern(0, tel_eb, &data, &mut save);
        assert!(ox.enemy_projectiles.len() > before_projs2);
        assert!(ox.bosses[0].majin_clones.len() > before_clones);
    }
}
