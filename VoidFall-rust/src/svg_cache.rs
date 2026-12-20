use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use eframe::egui;
use resvg::tiny_skia;
use resvg::usvg;
use voidfall::data::GameData;

/// A rasterized SVG texture paired with its original logical SVG size.
#[derive(Clone)]
pub struct CachedSvg {
    pub texture: egui::TextureHandle,
    pub logical_size: egui::Vec2,
}

#[derive(Clone, Hash, PartialEq, Eq)]
struct CacheKey {
    path: String,
    scale_pct: u32,
    tiled: bool,
}

/// Loads and caches `assets/svg/**/*.svg` files into `egui::TextureHandle`s using `resvg` + `tiny-skia`.
pub struct SvgCache {
    entries: HashMap<CacheKey, CachedSvg>,
    failed: HashSet<String>,
    fallbacks: HashMap<[u8; 4], egui::TextureHandle>,
    fontdb: Arc<usvg::fontdb::Database>,
    asset_root: PathBuf,
}

impl Default for SvgCache {
    fn default() -> Self {
        Self::new()
    }
}

impl SvgCache {
    pub fn new() -> Self {
        let asset_root = GameData::resolve_project_root();
        let mut db = usvg::fontdb::Database::new();
        let silkscreen = asset_root.join("assets/fonts/Silkscreen-Regular.ttf");
        if silkscreen.is_file() {
            let _ = db.load_font_file(silkscreen);
        }
        db.load_system_fonts();
        db.set_monospace_family("Consolas");
        db.set_sans_serif_family("Segoe UI");

        Self {
            entries: HashMap::new(),
            failed: HashSet::new(),
            fallbacks: HashMap::new(),
            fontdb: Arc::new(db),
            asset_root,
        }
    }

    #[allow(dead_code)]
    pub fn asset_root(&self) -> &Path {
        &self.asset_root
    }

    /// Normalizes a Godot `res://...` or relative SVG path to a forward-slash relative path.
    pub fn normalize_path(path: &str) -> String {
        path.trim()
            .strip_prefix("res://")
            .unwrap_or(path.trim())
            .replace('\\', "/")
    }

    fn resolve_disk_path(&self, norm: &str) -> Option<PathBuf> {
        let mut candidates = vec![norm.to_string()];
        if !norm.starts_with("assets/") {
            candidates.push(format!("assets/svg/{norm}"));
        }

        for cand in &candidates {
            let direct = self.asset_root.join(cand);
            if direct.is_file() {
                return Some(direct);
            }
            if let Some(stem) = cand.strip_suffix(".svg") {
                for suffix in ["_idle_0.svg", "_walk_0.svg"] {
                    let candidate = self.asset_root.join(format!("{stem}{suffix}"));
                    if candidate.is_file() {
                        return Some(candidate);
                    }
                }
            } else {
                for suffix in [".svg", "_idle_0.svg", "_walk_0.svg"] {
                    let candidate = self.asset_root.join(format!("{cand}{suffix}"));
                    if candidate.is_file() {
                        return Some(candidate);
                    }
                }
            }
        }
        None
    }

    /// Gets or rasterizes an SVG with automatic pixel-art/vector scaling.
    pub fn get(&mut self, ctx: &egui::Context, path: &str) -> Option<CachedSvg> {
        self.get_internal(ctx, path, None, false)
    }

    /// Gets or rasterizes an SVG with `TextureOptions::NEAREST_REPEAT` for arena ground tiling.
    pub fn get_tiled(&mut self, ctx: &egui::Context, path: &str) -> Option<CachedSvg> {
        self.get_internal(ctx, path, Some(2.0), true)
    }

    /// Gets or rasterizes an SVG at an explicit rasterization scale.
    #[allow(dead_code)]
    pub fn get_scaled(&mut self, ctx: &egui::Context, path: &str, scale: f32) -> Option<CachedSvg> {
        self.get_internal(ctx, path, Some(scale), false)
    }

    /// Returns the SVG texture or a solid-color fallback `CachedSvg` of `fallback_size`.
    pub fn get_or_fallback(
        &mut self,
        ctx: &egui::Context,
        path: &str,
        fallback_color: egui::Color32,
        fallback_size: egui::Vec2,
    ) -> CachedSvg {
        if let Some(hit) = self.get(ctx, path) {
            return hit;
        }
        CachedSvg {
            texture: self.fallback_texture(ctx, fallback_color),
            logical_size: fallback_size,
        }
    }

    pub fn fallback_texture(
        &mut self,
        ctx: &egui::Context,
        color: egui::Color32,
    ) -> egui::TextureHandle {
        let key = color.to_array();
        if let Some(tex) = self.fallbacks.get(&key) {
            return tex.clone();
        }
        let img = egui::ColorImage::new([4, 4], color);
        let tex = ctx.load_texture(
            format!("fallback_{:02x}{:02x}{:02x}{:02x}", key[0], key[1], key[2], key[3]),
            img,
            egui::TextureOptions::NEAREST,
        );
        self.fallbacks.insert(key, tex.clone());
        tex
    }

    /// Eagerly scans and rasterizes all `assets/svg/**/*.svg` files on startup.
    pub fn preload_all(&mut self, ctx: &egui::Context) {
        let svg_dir = self.asset_root.join("assets/svg");
        if !svg_dir.is_dir() {
            return;
        }
        let mut files = Vec::new();
        collect_svg_files(&svg_dir, &mut files);
        for path in files {
            if let Ok(rel) = path.strip_prefix(&self.asset_root) {
                let rel_str = rel.to_string_lossy().replace('\\', "/");
                // Defer full-screen splash SVGs until actually needed.
                if rel_str.ends_with("player_banned_screen.svg")
                    || rel_str.ends_with("endless_act_card.svg")
                {
                    continue;
                }
                let _ = self.get(ctx, &rel_str);
            }
        }
    }

    fn get_internal(
        &mut self,
        ctx: &egui::Context,
        path: &str,
        explicit_scale: Option<f32>,
        tiled: bool,
    ) -> Option<CachedSvg> {
        let norm = Self::normalize_path(path);
        if norm.is_empty() || self.failed.contains(&norm) {
            return None;
        }

        if let Some(scale) = explicit_scale {
            let key = CacheKey {
                path: norm.clone(),
                scale_pct: (scale * 100.0).round().max(10.0) as u32,
                tiled,
            };
            if let Some(hit) = self.entries.get(&key) {
                return Some(hit.clone());
            }
        } else {
            // Fast path: check either default 2.0x or 1.0x entry already cached.
            for pct in [200u32, 100u32] {
                let key = CacheKey {
                    path: norm.clone(),
                    scale_pct: pct,
                    tiled,
                };
                if let Some(hit) = self.entries.get(&key) {
                    return Some(hit.clone());
                }
            }
        }

        let Some(disk_path) = self.resolve_disk_path(&norm) else {
            self.failed.insert(norm);
            return None;
        };

        let Ok(bytes) = fs::read(&disk_path) else {
            self.failed.insert(norm);
            return None;
        };

        let mut opts = usvg::Options::default();
        opts.resources_dir = disk_path.parent().map(|p| p.to_path_buf());
        opts.font_family = "monospace".to_string();
        opts.fontdb = Arc::clone(&self.fontdb);

        let Ok(tree) = usvg::Tree::from_data(&bytes, &opts) else {
            self.failed.insert(norm);
            return None;
        };

        let svg_size = tree.size();
        let logical_w = svg_size.width().max(1.0);
        let logical_h = svg_size.height().max(1.0);
        let is_small_pixel_art = logical_w <= 64.0 && logical_h <= 64.0;

        let scale = explicit_scale.unwrap_or(if is_small_pixel_art { 2.0 } else { 1.0 });
        let px_w = ((logical_w * scale).round() as u32).clamp(1, 2048);
        let px_h = ((logical_h * scale).round() as u32).clamp(1, 2048);

        let Some(mut pixmap) = tiny_skia::Pixmap::new(px_w, px_h) else {
            self.failed.insert(norm);
            return None;
        };

        let sx = px_w as f32 / logical_w;
        let sy = px_h as f32 / logical_h;
        resvg::render(
            &tree,
            tiny_skia::Transform::from_scale(sx, sy),
            &mut pixmap.as_mut(),
        );

        let color_image = egui::ColorImage::from_rgba_premultiplied(
            [px_w as usize, px_h as usize],
            pixmap.data(),
        );

        let tex_opts = if tiled {
            egui::TextureOptions::NEAREST_REPEAT
        } else if is_small_pixel_art {
            egui::TextureOptions::NEAREST
        } else {
            egui::TextureOptions::LINEAR
        };

        let scale_pct = (scale * 100.0).round().max(10.0) as u32;
        let tex_name = format!("svg:{norm}@{scale_pct}");
        let texture = ctx.load_texture(tex_name, color_image, tex_opts);
        let cached = CachedSvg {
            texture,
            logical_size: egui::vec2(logical_w, logical_h),
        };

        self.entries.insert(
            CacheKey {
                path: norm,
                scale_pct,
                tiled,
            },
            cached.clone(),
        );

        Some(cached)
    }
}

/// Draws a cached sprite texture onto an `egui::Painter` with optional rotation, horizontal flip, and tint.
pub fn draw_sprite(
    painter: &egui::Painter,
    rect: egui::Rect,
    tex_id: egui::TextureId,
    tint: egui::Color32,
    rotation: f32,
    flip_h: bool,
) {
    let u0 = if flip_h { 1.0 } else { 0.0 };
    let u1 = if flip_h { 0.0 } else { 1.0 };

    if rotation.abs() < 0.0001 {
        painter.image(
            tex_id,
            rect,
            egui::Rect::from_min_max(egui::pos2(u0, 0.0), egui::pos2(u1, 1.0)),
            tint,
        );
        return;
    }

    let center = rect.center();
    let half = rect.size() * 0.5;
    let (sin_a, cos_a) = rotation.sin_cos();

    let rot = |dx: f32, dy: f32| -> egui::Pos2 {
        egui::pos2(
            center.x + dx * cos_a - dy * sin_a,
            center.y + dx * sin_a + dy * cos_a,
        )
    };

    let mut mesh = egui::Mesh::with_texture(tex_id);
    mesh.vertices.push(egui::epaint::Vertex {
        pos: rot(-half.x, -half.y),
        uv: egui::pos2(u0, 0.0),
        color: tint,
    });
    mesh.vertices.push(egui::epaint::Vertex {
        pos: rot(half.x, -half.y),
        uv: egui::pos2(u1, 0.0),
        color: tint,
    });
    mesh.vertices.push(egui::epaint::Vertex {
        pos: rot(half.x, half.y),
        uv: egui::pos2(u1, 1.0),
        color: tint,
    });
    mesh.vertices.push(egui::epaint::Vertex {
        pos: rot(-half.x, half.y),
        uv: egui::pos2(u0, 1.0),
        color: tint,
    });
    mesh.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
    painter.add(egui::Shape::mesh(mesh));
}

fn collect_svg_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            collect_svg_files(&p, out);
        } else if p.is_file() && p.extension().and_then(|e| e.to_str()) == Some("svg") {
            out.push(p);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_svgs_parse_and_render_with_non_empty_pixels() {
        let root = GameData::resolve_project_root();
        let svg_dir = root.join("assets/svg");
        assert!(svg_dir.is_dir(), "assets/svg directory missing");
        let mut files = Vec::new();
        collect_svg_files(&svg_dir, &mut files);
        assert!(!files.is_empty());

        let mut db = usvg::fontdb::Database::new();
        let silkscreen = root.join("assets/fonts/Silkscreen-Regular.ttf");
        if silkscreen.is_file() {
            let _ = db.load_font_file(silkscreen);
        }
        db.load_system_fonts();
        db.set_monospace_family("Consolas");
        db.set_sans_serif_family("Segoe UI");
        let fontdb = Arc::new(db);

        let mut failures = Vec::new();
        for path in &files {
            let bytes = fs::read(path).unwrap();
            let mut opts = usvg::Options::default();
            opts.resources_dir = path.parent().map(|p| p.to_path_buf());
            opts.font_family = "monospace".to_string();
            opts.fontdb = Arc::clone(&fontdb);
            match usvg::Tree::from_data(&bytes, &opts) {
                Ok(tree) => {
                    let sz = tree.size();
                    let w = (sz.width().round() as u32).clamp(1, 2048);
                    let h = (sz.height().round() as u32).clamp(1, 2048);
                    let mut pixmap = tiny_skia::Pixmap::new(w, h).unwrap();
                    resvg::render(&tree, tiny_skia::Transform::identity(), &mut pixmap.as_mut());
                    let has_visible = pixmap.data().chunks_exact(4).any(|px| px[3] > 0);
                    if !has_visible {
                        failures.push(format!("{}: rendered completely transparent", path.display()));
                    }
                }
                Err(e) => {
                    failures.push(format!("{}: usvg parse error: {e}", path.display()));
                }
            }
        }
        assert!(failures.is_empty(), "SVG failures:\n{}", failures.join("\n"));
    }

    #[test]
    fn all_game_data_svg_paths_resolve() {
        let cache = SvgCache::new();
        let data = GameData::load_default().expect("should load game data");
        for (id, ch) in &data.characters {
            let p = SvgCache::normalize_path(&ch.sprite_base);
            assert!(
                cache.resolve_disk_path(&p).is_some(),
                "character {id} sprite_base missing: {}",
                ch.sprite_base
            );
        }
        for (id, w) in &data.weapons {
            let p = SvgCache::normalize_path(&w.icon);
            assert!(
                cache.resolve_disk_path(&p).is_some(),
                "weapon {id} icon missing: {}",
                w.icon
            );
        }
        for (id, evo) in &data.evolutions {
            let p = SvgCache::normalize_path(&evo.icon);
            assert!(
                cache.resolve_disk_path(&p).is_some(),
                "evolution {id} icon missing: {}",
                evo.icon
            );
        }
        for (id, pas) in &data.passives {
            let p = SvgCache::normalize_path(&pas.icon);
            assert!(
                cache.resolve_disk_path(&p).is_some(),
                "passive {id} icon missing: {}",
                pas.icon
            );
        }
        for (id, en) in &data.enemies {
            let p = SvgCache::normalize_path(&en.sprite);
            assert!(
                cache.resolve_disk_path(&p).is_some(),
                "enemy {id} sprite missing: {}",
                en.sprite
            );
        }
        for (id, st) in &data.stages {
            for (kind, raw) in [
                ("ground_tile", &st.ground_tile),
                ("obstacle_sprite", &st.obstacle_sprite),
                ("hazard_sprite", &st.hazard_sprite),
            ] {
                let p = SvgCache::normalize_path(raw);
                assert!(
                    cache.resolve_disk_path(&p).is_some(),
                    "stage {id} {kind} missing: {raw}"
                );
            }
        }
        for extra in [
            "assets/svg/effects/void_shard.svg",
            "assets/svg/ui/title_emblem.svg",
            "assets/svg/ui/endless_act_card.svg",
            "assets/svg/ui/player_banned_screen.svg",
            "assets/svg/effects/plague_pool.svg",
            "assets/svg/effects/void_slash.svg",
            "assets/svg/effects/frost_ring.svg",
            "assets/svg/pickups/ban_gem.svg",
            "assets/svg/pickups/full_heal_boost.svg",
            "assets/svg/pickups/treasure_chest.svg",
        ] {
            assert!(
                cache.resolve_disk_path(extra).is_some(),
                "extra asset missing: {extra}"
            );
        }
    }
}
