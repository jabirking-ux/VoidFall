use crate::spatial::SpatialGrid;

/// Simulation state for a single enemy entity.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnemyState {
    pub id: i32,
    pub x: f32,
    pub y: f32,
    pub speed: f32,
    pub radius: f32,
    pub hp: f32,
    pub armor: f32,
    pub ai_type: i32,
    pub facing_x: f32,
    pub active: bool,
}

impl EnemyState {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: i32,
        x: f32,
        y: f32,
        speed: f32,
        radius: f32,
        hp: f32,
        armor: f32,
        ai_type: i32,
    ) -> Self {
        Self {
            id,
            x,
            y,
            speed,
            radius: radius.max(1.0),
            hp,
            armor,
            ai_type,
            facing_x: 1.0,
            active: true,
        }
    }
}

/// Steps all active enemies for `delta` seconds, updating `grid` for separation steering
/// and clamping positions within `[radius, arena_width - radius] x [radius, arena_height - radius]`.
///
/// Returns a flat stride-4 `Vec<f32>`: `[id, x, y, facing_x, ...]`.
pub fn step_enemies(
    enemies: &mut [EnemyState],
    grid: &mut SpatialGrid,
    delta: f32,
    player_x: f32,
    player_y: f32,
    arena_width: f32,
    arena_height: f32,
) -> Vec<f32> {
    let mut result = Vec::with_capacity(enemies.len() * 4);
    let mut next_positions = Vec::with_capacity(enemies.len());
    step_enemies_into(
        enemies,
        grid,
        delta,
        player_x,
        player_y,
        arena_width,
        arena_height,
        &mut result,
        &mut next_positions,
    );
    result
}

/// Steps all active enemies into caller-provided scratch buffers to avoid per-frame allocations.
#[allow(clippy::too_many_arguments)]
pub fn step_enemies_into(
    enemies: &mut [EnemyState],
    grid: &mut SpatialGrid,
    delta: f32,
    player_x: f32,
    player_y: f32,
    arena_width: f32,
    arena_height: f32,
    result: &mut Vec<f32>,
    next_positions: &mut Vec<(f32, f32, f32)>,
) {
    result.clear();
    next_positions.clear();
    grid.clear();

    for e in enemies.iter() {
        if e.active {
            grid.insert(e.id, e.x, e.y, e.radius);
        }
    }

    if delta <= 0.0 {
        for e in enemies.iter() {
            if e.active {
                result.push(e.id as f32);
                result.push(e.x);
                result.push(e.y);
                result.push(e.facing_x);
            }
        }
        return;
    }

    // Compute new positions first from the snapshot in `grid` so update order is symmetric.

    for e in enemies.iter() {
        if !e.active {
            next_positions.push((e.x, e.y, e.facing_x));
            continue;
        }

        let (dir_x, dir_y) = desired_direction(e, player_x, player_y);

        // Soft separation steering using SpatialGrid neighbors.
        let sep_query_r = e.radius * 2.5 + 10.0;
        let neighbors = grid.query_entries_in_radius(e.x, e.y, sep_query_r);
        let mut sep_x = 0.0f32;
        let mut sep_y = 0.0f32;

        for n in neighbors {
            if n.id == e.id {
                continue;
            }
            let dx = e.x - n.x;
            let dy = e.y - n.y;
            let dist_sq = dx * dx + dy * dy;
            let desired_sep = e.radius + n.radius + 2.0;
            if dist_sq < desired_sep * desired_sep {
                if dist_sq > 1e-6 {
                    let dist = dist_sq.sqrt();
                    let weight = (desired_sep - dist) / desired_sep;
                    sep_x += (dx / dist) * weight;
                    sep_y += (dy / dist) * weight;
                } else {
                    // Deterministic tie-breaker for exact overlap.
                    let angle = (e.id as f32) * 1.618_034;
                    sep_x += angle.cos();
                    sep_y += angle.sin();
                }
            }
        }

        let mut vx = dir_x * e.speed + sep_x * (e.speed * 1.6);
        let mut vy = dir_y * e.speed + sep_y * (e.speed * 1.6);

        let mag_sq = vx * vx + vy * vy;
        if mag_sq > e.speed * e.speed && mag_sq > 1e-6 {
            let scale = e.speed / mag_sq.sqrt();
            vx *= scale;
            vy *= scale;
        }

        let mut nx = e.x + vx * delta;
        let mut ny = e.y + vy * delta;

        // Clamp within arena boundaries.
        let min_x = e.radius;
        let max_x = (arena_width - e.radius).max(min_x);
        let min_y = e.radius;
        let max_y = (arena_height - e.radius).max(min_y);
        nx = nx.clamp(min_x, max_x);
        ny = ny.clamp(min_y, max_y);

        let to_player_x = player_x - nx;
        let facing_x = if to_player_x.abs() > 0.5 {
            if to_player_x >= 0.0 {
                1.0
            } else {
                -1.0
            }
        } else {
            e.facing_x
        };

        next_positions.push((nx, ny, facing_x));
    }

    for (e, &(nx, ny, facing_x)) in enemies.iter_mut().zip(next_positions.iter()) {
        if e.active {
            e.x = nx;
            e.y = ny;
            e.facing_x = facing_x;

            result.push(e.id as f32);
            result.push(e.x);
            result.push(e.y);
            result.push(e.facing_x);
        }
    }
}

/// Computes normalized desired movement vector `(dir_x, dir_y)` based on `ai_type`.
fn desired_direction(e: &EnemyState, player_x: f32, player_y: f32) -> (f32, f32) {
    let dx = player_x - e.x;
    let dy = player_y - e.y;
    let dist_sq = dx * dx + dy * dy;
    if dist_sq < 1e-6 {
        return (0.0, 0.0);
    }
    let dist = dist_sq.sqrt();
    let nx = dx / dist;
    let ny = dy / dist;
    let perp_x = -ny;
    let perp_y = nx;
    let flank_sign = if e.id % 2 == 0 { 1.0 } else { -1.0 };

    let (raw_x, raw_y) = match e.ai_type {
        // Flanker / fast stalker: weaves laterally when at medium distance.
        1 | 5 => {
            let flank_weight = if dist > 48.0 { 0.45 * flank_sign } else { 0.0 };
            (nx + perp_x * flank_weight, ny + perp_y * flank_weight)
        }
        // Ranged (ai_type 2) & Summoner (ai_type 4): maintain preferred standoff distance.
        2 | 4 => {
            let (min_range, max_range) = if e.ai_type == 4 { (130.0, 175.0) } else { (95.0, 135.0) };
            if dist < min_range {
                // Retreat + slight strafe
                (-nx * 0.8 + perp_x * 0.4 * flank_sign, -ny * 0.8 + perp_y * 0.4 * flank_sign)
            } else if dist <= max_range {
                // Orbit/strafe around preferred range
                (perp_x * flank_sign, perp_y * flank_sign)
            } else {
                (nx, ny)
            }
        }
        // Bosses (6 = mini_boss, 7 = major_boss): steady relentless advance with slight lateral pressure.
        6 | 7 => {
            let lateral = if dist > 60.0 { 0.2 * flank_sign } else { 0.0 };
            (nx + perp_x * lateral, ny + perp_y * lateral)
        }
        // Default (0 = swarm/heavy/explosive, 3 = shielded): direct seek.
        _ => (nx, ny),
    };

    let mag_sq = raw_x * raw_x + raw_y * raw_y;
    if mag_sq > 1e-6 {
        let inv = 1.0 / mag_sq.sqrt();
        (raw_x * inv, raw_y * inv)
    } else {
        (0.0, 0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enemy_seeks_player_and_clamps_to_arena() {
        let mut grid = SpatialGrid::new(32.0);
        let mut enemies = vec![EnemyState::new(1, 10.0, 10.0, 100.0, 8.0, 20.0, 0.0, 0)];
        let out = step_enemies(&mut enemies, &mut grid, 0.5, 200.0, 10.0, 100.0, 100.0);
        assert_eq!(out.len(), 4);
        assert_eq!(out[0], 1.0);
        assert!((enemies[0].x - 60.0).abs() < 1e-4);

        // Step further so it hits arena boundary (100 - radius = 92)
        step_enemies(&mut enemies, &mut grid, 1.0, 500.0, 10.0, 100.0, 100.0);
        assert!((enemies[0].x - 92.0).abs() < 1e-4);
    }

    #[test]
    fn overlapping_enemies_separate() {
        let mut grid = SpatialGrid::new(32.0);
        let mut enemies = vec![
            EnemyState::new(1, 100.0, 100.0, 60.0, 10.0, 20.0, 0.0, 0),
            EnemyState::new(2, 102.0, 100.0, 60.0, 10.0, 20.0, 0.0, 0),
        ];
        // Player is at same spot so desired seek is minimal; separation dominates.
        step_enemies(&mut enemies, &mut grid, 0.1, 101.0, 100.0, 500.0, 500.0);
        let dist = ((enemies[0].x - enemies[1].x).powi(2) + (enemies[0].y - enemies[1].y).powi(2)).sqrt();
        assert!(dist > 2.0, "Expected enemies to separate, got dist={dist}");
    }

    #[test]
    fn ranged_enemy_backs_away_when_too_close() {
        let mut grid = SpatialGrid::new(32.0);
        let mut enemies = vec![EnemyState::new(1, 120.0, 100.0, 50.0, 8.0, 30.0, 0.0, 2)];
        // Player at (100, 100) -> dist = 20 < 95, should move away (x increases)
        step_enemies(&mut enemies, &mut grid, 0.2, 100.0, 100.0, 500.0, 500.0);
        assert!(enemies[0].x > 120.0, "Ranged enemy should retreat when too close");
    }
}
