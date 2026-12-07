use std::collections::HashMap;

/// Entry stored in the 2D uniform spatial hash grid.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpatialEntry {
    pub id: i32,
    pub x: f32,
    pub y: f32,
    pub radius: f32,
}

/// Uniform 2D spatial hash grid for fast proximity queries and collision broadphase.
#[derive(Debug, Clone)]
pub struct SpatialGrid {
    cell_size: f32,
    inv_cell_size: f32,
    entries: Vec<SpatialEntry>,
    buckets: HashMap<(i32, i32), Vec<usize>>,
}

impl SpatialGrid {
    /// Creates a new `SpatialGrid` with the given cell size (clamped to >= 1.0).
    pub fn new(cell_size: f32) -> Self {
        let clamped = cell_size.max(1.0);
        Self {
            cell_size: clamped,
            inv_cell_size: 1.0 / clamped,
            entries: Vec::new(),
            buckets: HashMap::new(),
        }
    }

    /// Returns the configured cell size.
    pub fn cell_size(&self) -> f32 {
        self.cell_size
    }

    /// Clears all entries and bucket indices while retaining allocated memory.
    pub fn clear(&mut self) {
        self.entries.clear();
        for bucket in self.buckets.values_mut() {
            bucket.clear();
        }
    }

    /// Inserts an entity into the spatial grid at `(x, y)` with `radius`.
    pub fn insert(&mut self, id: i32, x: f32, y: f32, radius: f32) {
        let idx = self.entries.len();
        self.entries.push(SpatialEntry { id, x, y, radius });
        let cell = self.cell_coords(x, y);
        self.buckets.entry(cell).or_default().push(idx);
    }

    /// Returns the IDs of all entries whose center is within `radius` of `(x, y)`.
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

    /// Returns all entries whose circle (`entry.radius`) overlaps a circle at `(x, y)` with `radius`.
    pub fn query_circle_entries(&self, x: f32, y: f32, radius: f32, max_entity_radius: f32) -> Vec<SpatialEntry> {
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

    /// Returns full `SpatialEntry` records whose centers are within `radius` of `(x, y)`.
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

    /// Returns the ID of the nearest entry to `(x, y)` within `max_radius`, or `None`.
    pub fn query_nearest(&self, x: f32, y: f32, max_radius: f32) -> Option<i32> {
        if max_radius < 0.0 || self.entries.is_empty() {
            return None;
        }
        let (min_cx, min_cy) = self.cell_coords(x - max_radius, y - max_radius);
        let (max_cx, max_cy) = self.cell_coords(x + max_radius, y + max_radius);

        let mut best_id: Option<i32> = None;
        let mut best_dist_sq = max_radius * max_radius;

        for cy in min_cy..=max_cy {
            for cx in min_cx..=max_cx {
                if let Some(indices) = self.buckets.get(&(cx, cy)) {
                    for &idx in indices {
                        let e = self.entries[idx];
                        let dx = e.x - x;
                        let dy = e.y - y;
                        let d_sq = dx * dx + dy * dy;
                        if d_sq <= best_dist_sq {
                            best_dist_sq = d_sq;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn insert_and_query_radius() {
        let mut grid = SpatialGrid::new(32.0);
        grid.insert(1, 10.0, 10.0, 5.0);
        grid.insert(2, 25.0, 10.0, 5.0);
        grid.insert(3, 100.0, 100.0, 5.0);

        let mut found = grid.query_radius(15.0, 10.0, 15.0);
        found.sort_unstable();
        assert_eq!(found, vec![1, 2]);
    }

    #[test]
    fn query_nearest_picks_closest_and_respects_max_radius() {
        let mut grid = SpatialGrid::new(32.0);
        grid.insert(10, 50.0, 50.0, 6.0);
        grid.insert(20, 20.0, 20.0, 6.0);
        grid.insert(30, -10.0, -5.0, 6.0);

        assert_eq!(grid.query_nearest(0.0, 0.0, 20.0), Some(30));
        assert_eq!(grid.query_nearest(0.0, 0.0, 5.0), None);
    }

    #[test]
    fn clear_removes_previous_entries() {
        let mut grid = SpatialGrid::new(16.0);
        grid.insert(1, 0.0, 0.0, 4.0);
        assert_eq!(grid.query_nearest(0.0, 0.0, 10.0), Some(1));
        grid.clear();
        assert_eq!(grid.query_nearest(0.0, 0.0, 10.0), None);
        assert!(grid.query_radius(0.0, 0.0, 100.0).is_empty());
    }
}
