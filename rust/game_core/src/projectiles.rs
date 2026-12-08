use crate::spatial::SpatialGrid;

/// Simulation state for an active projectile.
#[derive(Debug, Clone)]
pub struct ProjectileState {
    pub id: i32,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub radius: f32,
    pub damage: f32,
    pub pierce: i32,
    pub lifetime: f32,
    pub homing_strength: f32,
    pub hit_enemies: Vec<i32>,
}

impl ProjectileState {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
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
    ) -> Self {
        Self {
            id,
            x,
            y,
            vx,
            vy,
            radius: radius.max(0.5),
            damage,
            pierce,
            lifetime,
            homing_strength,
            hit_enemies: Vec::new(),
        }
    }
}

/// Output of stepping all projectiles for one frame.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct ProjectileStepResult {
    /// Flat stride-3 array `[id, x, y, ...]` for remaining active projectiles.
    pub positions: Vec<f32>,
    /// Flat stride-2 array `[proj_id, enemy_id, ...]` for hits detected this step.
    pub hits: Vec<i32>,
    /// IDs of projectiles that expired (lifetime <= 0 or pierce exhausted).
    pub expired: Vec<i32>,
}

/// Steps all projectiles, applies homing steering, detects hits against `enemy_grid`,
/// and removes expired projectiles.
pub fn step_projectiles(
    projectiles: &mut Vec<ProjectileState>,
    enemy_grid: &SpatialGrid,
    delta: f32,
    max_enemy_radius: f32,
) -> ProjectileStepResult {
    let mut result = ProjectileStepResult::default();
    let mut expired_indices = Vec::new();
    step_projectiles_into(
        projectiles,
        enemy_grid,
        delta,
        max_enemy_radius,
        &mut result,
        &mut expired_indices,
    );
    result
}

/// Steps all projectiles into caller-provided scratch buffers to avoid per-frame allocations.
pub fn step_projectiles_into(
    projectiles: &mut Vec<ProjectileState>,
    enemy_grid: &SpatialGrid,
    delta: f32,
    max_enemy_radius: f32,
    result: &mut ProjectileStepResult,
    expired_indices: &mut Vec<usize>,
) {
    result.positions.clear();
    result.hits.clear();
    result.expired.clear();
    expired_indices.clear();

    if projectiles.is_empty() {
        return;
    }

    let homing_range = 180.0f32;

    for (idx, p) in projectiles.iter_mut().enumerate() {
        if delta > 0.0 {
            if p.homing_strength > 0.0 {
                // Find nearest enemy not yet hit by this projectile.
                let candidates = enemy_grid.query_entries_in_radius(p.x, p.y, homing_range);
                let mut best: Option<(f32, f32, f32)> = None;
                for c in candidates {
                    if p.hit_enemies.contains(&c.id) {
                        continue;
                    }
                    let dx = c.x - p.x;
                    let dy = c.y - p.y;
                    let d_sq = dx * dx + dy * dy;
                    if best.map_or(true, |(bd, _, _)| d_sq < bd) {
                        best = Some((d_sq, dx, dy));
                    }
                }

                if let Some((d_sq, dx, dy)) = best {
                    if d_sq > 1e-6 {
                        let speed = (p.vx * p.vx + p.vy * p.vy).sqrt();
                        if speed > 1e-4 {
                            let inv_d = 1.0 / d_sq.sqrt();
                            let target_vx = dx * inv_d * speed;
                            let target_vy = dy * inv_d * speed;
                            let blend = (p.homing_strength * delta).clamp(0.0, 1.0);
                            let nvx = p.vx + (target_vx - p.vx) * blend;
                            let nvy = p.vy + (target_vy - p.vy) * blend;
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
        }

        let mut is_expired = p.lifetime <= 0.0;

        // Check spatial collisions against enemies.
        let overlaps = enemy_grid.query_circle_entries(p.x, p.y, p.radius, max_enemy_radius);
        for target in overlaps {
            if p.hit_enemies.contains(&target.id) {
                continue;
            }
            p.hit_enemies.push(target.id);
            result.hits.push(p.id);
            result.hits.push(target.id);
            p.pierce -= 1;
            if p.pierce <= 0 {
                is_expired = true;
                break;
            }
        }

        if is_expired {
            result.expired.push(p.id);
            expired_indices.push(idx);
        } else {
            result.positions.push(p.id as f32);
            result.positions.push(p.x);
            result.positions.push(p.y);
        }
    }

    // Remove expired projectiles in reverse index order.
    for &idx in expired_indices.iter().rev() {
        projectiles.swap_remove(idx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projectile_hits_once_and_expires_when_pierce_exhausted() {
        let mut grid = SpatialGrid::new(32.0);
        grid.insert(10, 50.0, 0.0, 8.0);

        let mut projs = vec![ProjectileState::new(1, 45.0, 0.0, 100.0, 0.0, 4.0, 15.0, 1, 2.0, 0.0)];
        let res = step_projectiles(&mut projs, &grid, 0.05, 8.0);
        assert_eq!(res.hits, vec![1, 10]);
        assert_eq!(res.expired, vec![1]);
        assert!(projs.is_empty());
    }

    #[test]
    fn piercing_projectile_does_not_hit_same_enemy_twice() {
        let mut grid = SpatialGrid::new(32.0);
        grid.insert(10, 50.0, 0.0, 10.0);

        let mut projs = vec![ProjectileState::new(1, 48.0, 0.0, 10.0, 0.0, 4.0, 15.0, 3, 2.0, 0.0)];
        let res1 = step_projectiles(&mut projs, &grid, 0.1, 10.0);
        assert_eq!(res1.hits, vec![1, 10]);
        assert!(res1.expired.is_empty());
        assert_eq!(projs.len(), 1);

        // Next frame still overlapping enemy 10 -> should NOT hit enemy 10 again.
        let res2 = step_projectiles(&mut projs, &grid, 0.1, 10.0);
        assert!(res2.hits.is_empty());
        assert_eq!(projs[0].pierce, 2);
    }

    #[test]
    fn projectile_expires_on_lifetime() {
        let grid = SpatialGrid::new(32.0);
        let mut projs = vec![ProjectileState::new(7, 0.0, 0.0, 50.0, 0.0, 3.0, 10.0, 1, 0.1, 0.0)];
        let res = step_projectiles(&mut projs, &grid, 0.2, 10.0);
        assert_eq!(res.expired, vec![7]);
        assert!(projs.is_empty());
    }

    #[test]
    fn homing_projectile_steers_toward_nearest_enemy() {
        let mut grid = SpatialGrid::new(32.0);
        grid.insert(99, 0.0, 100.0, 6.0);

        let mut projs = vec![ProjectileState::new(2, 0.0, 0.0, 100.0, 0.0, 3.0, 10.0, 1, 2.0, 10.0)];
        step_projectiles(&mut projs, &grid, 0.1, 6.0);
        assert!(projs[0].vy > 0.0, "Homing should steer velocity toward +Y target");
    }
}
