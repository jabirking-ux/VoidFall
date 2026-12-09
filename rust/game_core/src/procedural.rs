/// Tile size in pixels (matches 16x16 SVG tile viewBox).
pub const TILE_SIZE: f32 = 16.0;

/// Placed obstacle, hazard, or decoration prop in the arena.
#[derive(Debug, Clone, PartialEq)]
pub struct ArenaProp {
    pub id: String,
    pub x: f32,
    pub y: f32,
    pub radius: f32,
}

/// Generated arena layout returned by `generate_arena`.
#[derive(Debug, Clone, PartialEq)]
pub struct ArenaData {
    pub tiles: Vec<i32>,
    pub obstacles: Vec<ArenaProp>,
    pub hazards: Vec<ArenaProp>,
    pub decorations: Vec<ArenaProp>,
    pub spawn_points: Vec<(f32, f32)>,
}

/// Deterministic SplitMix64 PRNG for reproducible arena generation.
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

fn biome_spec(biome_id: &str) -> BiomeSpec {
    match biome_id {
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
            obstacle_id: "ice_monolith",
            hazard_id: "frost_fissure",
            deco_ids: ["snow_drift", "frozen_pillar_shard"],
        },
        "corrupted_temple" => BiomeSpec {
            base_tile: 40,
            obstacle_id: "corrupted_obelisk",
            hazard_id: "void_corruption_pool",
            deco_ids: ["temple_brazier", "eldritch_rune"],
        },
        "the_kingdom" | "kingdom" => BiomeSpec {
            base_tile: 50,
            obstacle_id: "castle_pillar",
            hazard_id: "royal_spike_trap",
            deco_ids: ["royal_banner", "marble_cobble"],
        },
        // "forgotten_forest" and default fallback
        _ => BiomeSpec {
            base_tile: 0,
            obstacle_id: "forest_tree",
            hazard_id: "void_bramble",
            deco_ids: ["forest_fern", "moss_stone"],
        },
    }
}

/// Deterministically generates an arena layout for the given `seed`, `biome_id`, and tile dimensions.
pub fn generate_arena(seed: u64, biome_id: &str, width_tiles: i32, height_tiles: i32) -> ArenaData {
    let w = width_tiles.max(4) as usize;
    let h = height_tiles.max(4) as usize;
    let spec = biome_spec(biome_id);
    let mut rng = SplitMix64::new(seed ^ fnv1a_hash(biome_id));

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

    // Place obstacles outside the center safe zone and away from existing obstacles.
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
            radius: 12.0,
        });
    }

    // Place hazards outside center safe zone and avoiding obstacles.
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
        });
    }

    // Place decorative ground props.
    for i in 0..deco_target {
        let x = TILE_SIZE + rng.next_f32() * (world_w - 2.0 * TILE_SIZE).max(1.0);
        let y = TILE_SIZE + rng.next_f32() * (world_h - 2.0 * TILE_SIZE).max(1.0);
        decorations.push(ArenaProp {
            id: spec.deco_ids[i % spec.deco_ids.len()].to_string(),
            x,
            y,
            radius: 6.0,
        });
    }

    // Perimeter spawn points along the 4 edges (inset by 16px).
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

    ArenaData {
        tiles,
        obstacles,
        hazards,
        decorations,
        spawn_points,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generation_is_deterministic_for_same_seed_and_biome() {
        let a = generate_arena(42, "forgotten_forest", 60, 40);
        let b = generate_arena(42, "forgotten_forest", 60, 40);
        assert_eq!(a, b);
        assert_eq!(a.tiles.len(), 60 * 40);
        assert!(!a.obstacles.is_empty());
        assert!(!a.hazards.is_empty());
        assert!(!a.decorations.is_empty());
        assert!(!a.spawn_points.is_empty());
    }

    #[test]
    fn different_biomes_produce_distinct_props_and_tiles() {
        let forest = generate_arena(100, "forgotten_forest", 40, 30);
        let ruins = generate_arena(100, "ancient_ruins", 40, 30);
        let volcanic = generate_arena(100, "volcanic_wasteland", 40, 30);

        assert_eq!(forest.obstacles[0].id, "forest_tree");
        assert_eq!(ruins.obstacles[0].id, "ruins_pillar");
        assert_eq!(volcanic.obstacles[0].id, "volcanic_crag");
        assert_ne!(forest.tiles, ruins.tiles);
    }

    #[test]
    fn center_spawn_zone_is_clear_of_obstacles() {
        let arena = generate_arena(777, "ancient_ruins", 50, 50);
        let cx = 50.0 * TILE_SIZE * 0.5;
        let cy = 50.0 * TILE_SIZE * 0.5;
        for obs in &arena.obstacles {
            let d = ((obs.x - cx).powi(2) + (obs.y - cy).powi(2)).sqrt();
            assert!(d >= 64.0, "Obstacle too close to center spawn: {d}");
        }
    }

    #[test]
    fn frozen_ruins_and_corrupted_temple_biomes_are_distinct() {
        let frozen = generate_arena(202, "frozen_ruins", 40, 30);
        let temple = generate_arena(202, "corrupted_temple", 40, 30);
        let forest = generate_arena(202, "forgotten_forest", 40, 30);

        assert_eq!(frozen.obstacles[0].id, "ice_monolith");
        assert_eq!(frozen.hazards[0].id, "frost_fissure");
        assert!(frozen
            .decorations
            .iter()
            .any(|d| d.id == "snow_drift" || d.id == "frozen_pillar_shard"));

        assert_eq!(temple.obstacles[0].id, "corrupted_obelisk");
        assert_eq!(temple.hazards[0].id, "void_corruption_pool");
        assert!(temple
            .decorations
            .iter()
            .any(|d| d.id == "temple_brazier" || d.id == "eldritch_rune"));

        assert_ne!(frozen.tiles, temple.tiles);
        assert_ne!(frozen.tiles, forest.tiles);
        assert_ne!(temple.tiles, forest.tiles);
    }

    #[test]
    fn the_kingdom_biome_generates_distinct_tiles_and_props() {
        let kingdom = generate_arena(303, "the_kingdom", 40, 30);
        let forest = generate_arena(303, "forgotten_forest", 40, 30);
        let temple = generate_arena(303, "corrupted_temple", 40, 30);

        assert!(kingdom.tiles.iter().all(|&t| (50..54).contains(&t)));
        assert_eq!(kingdom.obstacles[0].id, "castle_pillar");
        assert_eq!(kingdom.hazards[0].id, "royal_spike_trap");
        assert!(kingdom
            .decorations
            .iter()
            .any(|d| d.id == "royal_banner" || d.id == "marble_cobble"));

        assert_ne!(kingdom.tiles, forest.tiles);
        assert_ne!(kingdom.tiles, temple.tiles);
        assert_ne!(kingdom.obstacles, forest.obstacles);
    }
}
