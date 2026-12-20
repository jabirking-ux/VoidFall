use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

/// Errors returned while loading VoidFall JSON definitions.
#[derive(Debug)]
pub enum DataError {
    Io { path: PathBuf, source: std::io::Error },
    Json { path: PathBuf, source: serde_json::Error },
    MissingDirectory(PathBuf),
}

impl fmt::Display for DataError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DataError::Io { path, source } => {
                write!(f, "Failed to read {}: {}", path.display(), source)
            }
            DataError::Json { path, source } => {
                write!(f, "Failed to parse JSON in {}: {}", path.display(), source)
            }
            DataError::MissingDirectory(path) => {
                write!(f, "Data directory not found: {}", path.display())
            }
        }
    }
}

impl std::error::Error for DataError {}

fn default_one_i32() -> i32 {
    1
}

fn default_five_i32() -> i32 {
    5
}

fn default_one_f32() -> f32 {
    1.0
}

/// Strips Godot's `res://` prefix from asset paths defined in data JSONs.
pub fn strip_res_prefix(path: &str) -> &str {
    path.strip_prefix("res://").unwrap_or(path)
}

/// Parses `#RRGGBB` or `#RRGGBBAA` hex color strings into `[r, g, b, a]`.
pub fn parse_hex_color(hex: &str) -> Option<[u8; 4]> {
    let s = hex.trim().strip_prefix('#')?;
    if !s.is_ascii() {
        return None;
    }
    match s.len() {
        6 => {
            let r = u8::from_str_radix(&s[0..2], 16).ok()?;
            let g = u8::from_str_radix(&s[2..4], 16).ok()?;
            let b = u8::from_str_radix(&s[4..6], 16).ok()?;
            Some([r, g, b, 255])
        }
        8 => {
            let r = u8::from_str_radix(&s[0..2], 16).ok()?;
            let g = u8::from_str_radix(&s[2..4], 16).ok()?;
            let b = u8::from_str_radix(&s[4..6], 16).ok()?;
            let a = u8::from_str_radix(&s[6..8], 16).ok()?;
            Some([r, g, b, a])
        }
        _ => None,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActiveAbilityDef {
    pub id: String,
    pub name: String,
    pub cooldown: f32,
    #[serde(default)]
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharacterStatsDef {
    pub max_hp: f32,
    pub move_speed: f32,
    #[serde(default)]
    pub armor: f32,
    #[serde(default = "default_one_f32")]
    pub might: f32,
    #[serde(default = "default_one_f32")]
    pub area: f32,
    #[serde(default = "default_one_f32")]
    pub cooldown_mult: f32,
    #[serde(default)]
    pub pickup_radius: f32,
    #[serde(default)]
    pub crit_chance: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharacterDef {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub description: String,
    pub starting_weapon: String,
    pub active_ability: ActiveAbilityDef,
    pub stats: CharacterStatsDef,
    #[serde(default)]
    pub unlocked_by_default: bool,
    #[serde(default)]
    pub unlock_cost: i64,
    #[serde(default)]
    pub sprite_base: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WeaponDef {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_five_i32")]
    pub max_level: i32,
    pub base_damage: f32,
    pub cooldown: f32,
    pub range: f32,
    #[serde(default = "default_one_i32")]
    pub pierce: i32,
    #[serde(default = "default_one_i32", alias = "projectile_count")]
    pub projectiles: i32,
    #[serde(default)]
    pub speed: f32,
    #[serde(default)]
    pub homing: f32,
    #[serde(default = "default_one_f32")]
    pub area: f32,
    #[serde(default)]
    pub rarity: String,
    #[serde(default)]
    pub element: String,
    #[serde(default)]
    pub evolution_id: String,
    #[serde(default)]
    pub evolution_passive: String,
    #[serde(default)]
    pub icon: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvolutionDef {
    pub id: String,
    pub name: String,
    pub source_weapon: String,
    #[serde(default)]
    pub required_passive: String,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_one_i32")]
    pub max_level: i32,
    pub base_damage: f32,
    pub cooldown: f32,
    pub range: f32,
    #[serde(default = "default_one_i32")]
    pub pierce: i32,
    #[serde(default = "default_one_i32", alias = "projectile_count")]
    pub projectiles: i32,
    #[serde(default)]
    pub speed: f32,
    #[serde(default)]
    pub homing: f32,
    #[serde(default)]
    pub element: String,
    #[serde(default)]
    pub icon: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PassiveDef {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_five_i32")]
    pub max_level: i32,
    #[serde(default)]
    pub rarity: String,
    pub stat: String,
    pub per_level: f32,
    #[serde(default)]
    pub icon: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnemyDef {
    pub id: String,
    pub name: String,
    pub archetype: String,
    #[serde(default)]
    pub boss_only: bool,
    #[serde(default)]
    pub ai_type: i32,
    pub hp: f32,
    pub speed: f32,
    pub damage: f32,
    #[serde(default)]
    pub armor: f32,
    pub radius: f32,
    #[serde(default = "default_one_i32")]
    pub xp_value: i32,
    #[serde(default)]
    pub sprite: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StageDef {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub biome_palette: String,
    pub boss_id: String,
    pub duration_sec: f32,
    #[serde(default)]
    pub unlocked_by_default: bool,
    #[serde(default)]
    pub ground_tile: String,
    #[serde(default)]
    pub obstacle_sprite: String,
    #[serde(default)]
    pub hazard_sprite: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetaUpgradeDef {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_five_i32")]
    pub max_rank: i32,
    pub base_cost: i64,
    pub cost_step: i64,
    pub stat: String,
    pub per_rank: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AchievementDef {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub reward_shards: i64,
}

#[derive(Debug, Deserialize)]
struct CharactersFile {
    #[serde(default)]
    characters: Vec<CharacterDef>,
}

#[derive(Debug, Deserialize)]
struct WeaponsFile {
    #[serde(default)]
    weapons: Vec<WeaponDef>,
    #[serde(default)]
    evolutions: Vec<EvolutionDef>,
}

#[derive(Debug, Deserialize)]
struct EvolutionsFile {
    #[serde(default)]
    evolutions: Vec<EvolutionDef>,
}

#[derive(Debug, Deserialize)]
struct PassivesFile {
    #[serde(default)]
    passives: Vec<PassiveDef>,
}

#[derive(Debug, Deserialize)]
struct EnemiesFile {
    #[serde(default)]
    enemies: Vec<EnemyDef>,
}

#[derive(Debug, Deserialize)]
struct StagesFile {
    #[serde(default)]
    stages: Vec<StageDef>,
}

#[derive(Debug, Deserialize)]
struct ProgressionFile {
    #[serde(default)]
    meta_upgrades: Vec<MetaUpgradeDef>,
    #[serde(default)]
    achievements: Vec<AchievementDef>,
}

#[derive(Debug, Deserialize)]
struct PaletteFile {
    #[serde(default)]
    colors: HashMap<String, String>,
}

/// Centralized game definitions loaded from `data/` and `assets/palettes/`.
#[derive(Debug, Clone, Default)]
pub struct GameData {
    pub characters: HashMap<String, CharacterDef>,
    pub character_order: Vec<String>,
    pub weapons: HashMap<String, WeaponDef>,
    pub weapon_order: Vec<String>,
    pub evolutions: HashMap<String, EvolutionDef>,
    pub evolution_order: Vec<String>,
    pub passives: HashMap<String, PassiveDef>,
    pub passive_order: Vec<String>,
    pub enemies: HashMap<String, EnemyDef>,
    pub enemy_order: Vec<String>,
    pub stages: HashMap<String, StageDef>,
    pub stage_order: Vec<String>,
    pub meta_upgrades: HashMap<String, MetaUpgradeDef>,
    pub meta_upgrade_order: Vec<String>,
    pub achievements: HashMap<String, AchievementDef>,
    pub achievement_order: Vec<String>,
    pub palette: HashMap<String, String>,
}

impl GameData {
    /// Resolves the root directory containing `assets/` and `data/`.
    /// Checks next to the executable, current working directory, executable ancestor directories
    /// (so `target/release/voidfall.exe` finds the workspace root), and compile-time manifest dir.
    pub fn resolve_project_root() -> PathBuf {
        let has_both = |p: &Path| p.join("assets").is_dir() && p.join("data").is_dir();

        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                if has_both(dir) {
                    return dir.to_path_buf();
                }
            }
        }

        let cwd = Path::new(".");
        if has_both(cwd) {
            return cwd.to_path_buf();
        }

        if let Ok(exe) = std::env::current_exe() {
            for ancestor in exe.ancestors().skip(1) {
                if has_both(ancestor) {
                    return ancestor.to_path_buf();
                }
            }
        }

        if let Some(manifest_dir) = option_env!("CARGO_MANIFEST_DIR") {
            let p = Path::new(manifest_dir);
            if has_both(p) {
                return p.to_path_buf();
            }
        }

        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                if dir.join("data").is_dir() || dir.join("assets").is_dir() {
                    return dir.to_path_buf();
                }
            }
        }

        PathBuf::from(".")
    }

    /// Loads data from the resolved project root (`assets/` + `data/`).
    pub fn load_default() -> Result<Self, DataError> {
        let root = Self::resolve_project_root();
        if root.join("data").is_dir() {
            return Self::load_from_dir(root);
        }
        Err(DataError::MissingDirectory(PathBuf::from("data")))
    }

    /// Loads all VoidFall JSON data files under `<root>/data/` and `<root>/assets/palettes/`.
    pub fn load_from_dir(root: impl AsRef<Path>) -> Result<Self, DataError> {
        let root = root.as_ref();
        let data_dir = root.join("data");
        if !data_dir.is_dir() {
            return Err(DataError::MissingDirectory(data_dir));
        }

        let mut gd = Self::default();

        // 1. data/characters/*.json
        for file in collect_json_files(&data_dir.join("characters"))? {
            let text = read_file_string(&file)?;
            if let Ok(wrapped) = serde_json::from_str::<CharactersFile>(&text) {
                for c in wrapped.characters {
                    gd.insert_character(c);
                }
            } else if let Ok(list) = serde_json::from_str::<Vec<CharacterDef>>(&text) {
                for c in list {
                    gd.insert_character(c);
                }
            } else {
                let single: CharacterDef =
                    serde_json::from_str(&text).map_err(|source| DataError::Json {
                        path: file.clone(),
                        source,
                    })?;
                gd.insert_character(single);
            }
        }

        // 2. data/weapons/*.json (also carries "evolutions")
        for file in collect_json_files(&data_dir.join("weapons"))? {
            let text = read_file_string(&file)?;
            if let Ok(wrapped) = serde_json::from_str::<WeaponsFile>(&text) {
                for w in wrapped.weapons {
                    gd.insert_weapon(w);
                }
                for e in wrapped.evolutions {
                    gd.insert_evolution(e);
                }
            } else if let Ok(list) = serde_json::from_str::<Vec<WeaponDef>>(&text) {
                for w in list {
                    gd.insert_weapon(w);
                }
            } else {
                let single: WeaponDef =
                    serde_json::from_str(&text).map_err(|source| DataError::Json {
                        path: file.clone(),
                        source,
                    })?;
                gd.insert_weapon(single);
            }
        }

        // 3. Optional standalone data/evolutions/*.json
        for file in collect_json_files(&data_dir.join("evolutions"))? {
            let text = read_file_string(&file)?;
            if let Ok(wrapped) = serde_json::from_str::<EvolutionsFile>(&text) {
                for e in wrapped.evolutions {
                    gd.insert_evolution(e);
                }
            } else if let Ok(list) = serde_json::from_str::<Vec<EvolutionDef>>(&text) {
                for e in list {
                    gd.insert_evolution(e);
                }
            } else {
                let single: EvolutionDef =
                    serde_json::from_str(&text).map_err(|source| DataError::Json {
                        path: file.clone(),
                        source,
                    })?;
                gd.insert_evolution(single);
            }
        }

        // 4. data/upgrades/*.json and optional data/passives/*.json
        let mut passive_files = collect_json_files(&data_dir.join("upgrades"))?;
        passive_files.extend(collect_json_files(&data_dir.join("passives"))?);
        for file in passive_files {
            let text = read_file_string(&file)?;
            if let Ok(wrapped) = serde_json::from_str::<PassivesFile>(&text) {
                for p in wrapped.passives {
                    gd.insert_passive(p);
                }
            } else if let Ok(list) = serde_json::from_str::<Vec<PassiveDef>>(&text) {
                for p in list {
                    gd.insert_passive(p);
                }
            } else {
                let single: PassiveDef =
                    serde_json::from_str(&text).map_err(|source| DataError::Json {
                        path: file.clone(),
                        source,
                    })?;
                gd.insert_passive(single);
            }
        }

        // 5. data/enemies/enemies.json (and any additional *.json in data/enemies/)
        let enemies_dir = data_dir.join("enemies");
        let mut enemy_files = collect_json_files(&enemies_dir)?;
        if enemy_files.is_empty() && enemies_dir.join("enemies.json").is_file() {
            enemy_files.push(enemies_dir.join("enemies.json"));
        }
        for file in enemy_files {
            let text = read_file_string(&file)?;
            let wrapped: EnemiesFile =
                serde_json::from_str(&text).map_err(|source| DataError::Json {
                    path: file.clone(),
                    source,
                })?;
            for e in wrapped.enemies {
                gd.insert_enemy(e);
            }
        }

        // 6. data/stages/stages.json (and any additional *.json in data/stages/)
        let stages_dir = data_dir.join("stages");
        let mut stage_files = collect_json_files(&stages_dir)?;
        if stage_files.is_empty() && stages_dir.join("stages.json").is_file() {
            stage_files.push(stages_dir.join("stages.json"));
        }
        for file in stage_files {
            let text = read_file_string(&file)?;
            let wrapped: StagesFile =
                serde_json::from_str(&text).map_err(|source| DataError::Json {
                    path: file.clone(),
                    source,
                })?;
            for s in wrapped.stages {
                gd.insert_stage(s);
            }
        }

        // 7. data/progression/*.json
        for file in collect_json_files(&data_dir.join("progression"))? {
            let text = read_file_string(&file)?;
            let wrapped: ProgressionFile =
                serde_json::from_str(&text).map_err(|source| DataError::Json {
                    path: file.clone(),
                    source,
                })?;
            for m in wrapped.meta_upgrades {
                gd.insert_meta_upgrade(m);
            }
            for a in wrapped.achievements {
                gd.insert_achievement(a);
            }
        }

        // 8. Optional palette
        let palette_path = root.join("assets/palettes/voidfall_palette.json");
        if palette_path.is_file() {
            let text = read_file_string(&palette_path)?;
            let pf: PaletteFile =
                serde_json::from_str(&text).map_err(|source| DataError::Json {
                    path: palette_path,
                    source,
                })?;
            gd.palette = pf.colors;
        }

        Ok(gd)
    }

    fn insert_character(&mut self, c: CharacterDef) {
        if !self.characters.contains_key(&c.id) {
            self.character_order.push(c.id.clone());
        }
        self.characters.insert(c.id.clone(), c);
    }

    fn insert_weapon(&mut self, w: WeaponDef) {
        if !self.weapons.contains_key(&w.id) {
            self.weapon_order.push(w.id.clone());
        }
        self.weapons.insert(w.id.clone(), w);
    }

    fn insert_evolution(&mut self, e: EvolutionDef) {
        if !self.evolutions.contains_key(&e.id) {
            self.evolution_order.push(e.id.clone());
        }
        self.evolutions.insert(e.id.clone(), e);
    }

    fn insert_passive(&mut self, p: PassiveDef) {
        if !self.passives.contains_key(&p.id) {
            self.passive_order.push(p.id.clone());
        }
        self.passives.insert(p.id.clone(), p);
    }

    fn insert_enemy(&mut self, e: EnemyDef) {
        if !self.enemies.contains_key(&e.id) {
            self.enemy_order.push(e.id.clone());
        }
        self.enemies.insert(e.id.clone(), e);
    }

    fn insert_stage(&mut self, s: StageDef) {
        if !self.stages.contains_key(&s.id) {
            self.stage_order.push(s.id.clone());
        }
        self.stages.insert(s.id.clone(), s);
    }

    fn insert_meta_upgrade(&mut self, m: MetaUpgradeDef) {
        if !self.meta_upgrades.contains_key(&m.id) {
            self.meta_upgrade_order.push(m.id.clone());
        }
        self.meta_upgrades.insert(m.id.clone(), m);
    }

    fn insert_achievement(&mut self, a: AchievementDef) {
        if !self.achievements.contains_key(&a.id) {
            self.achievement_order.push(a.id.clone());
        }
        self.achievements.insert(a.id.clone(), a);
    }

    /// Looks up a palette color by key, returning `[r, g, b, a]` or `fallback`.
    pub fn palette_rgba(&self, key: &str, fallback: [u8; 4]) -> [u8; 4] {
        self.palette
            .get(key)
            .and_then(|hex| parse_hex_color(hex))
            .unwrap_or(fallback)
    }

    /// Looks up an icon path (stripped of `res://`) for a weapon, evolution, or passive.
    pub fn item_icon_path(&self, id: &str) -> Option<&str> {
        if let Some(e) = self.evolutions.get(id) {
            if !e.icon.is_empty() {
                return Some(strip_res_prefix(&e.icon));
            }
        }
        if let Some(w) = self.weapons.get(id) {
            if !w.icon.is_empty() {
                return Some(strip_res_prefix(&w.icon));
            }
        }
        if let Some(p) = self.passives.get(id) {
            if !p.icon.is_empty() {
                return Some(strip_res_prefix(&p.icon));
            }
        }
        None
    }
}

fn read_file_string(path: &Path) -> Result<String, DataError> {
    fs::read_to_string(path).map_err(|source| DataError::Io {
        path: path.to_path_buf(),
        source,
    })
}

fn collect_json_files(dir: &Path) -> Result<Vec<PathBuf>, DataError> {
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let entries = fs::read_dir(dir).map_err(|source| DataError::Io {
        path: dir.to_path_buf(),
        source,
    })?;
    let mut paths = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|source| DataError::Io {
            path: dir.to_path_buf(),
            source,
        })?;
        let path = entry.path();
        if path.is_file() && path.extension().and_then(|e| e.to_str()) == Some("json") {
            paths.push(path);
        }
    }
    paths.sort();
    Ok(paths)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_all_project_data_files() {
        let gd = GameData::load_from_dir(".").expect("should load data directory");
        assert!(gd.characters.len() >= 3);
        assert!(gd.weapons.len() >= 10);
        assert!(gd.evolutions.len() >= 5);
        assert!(gd.passives.len() >= 13);
        assert!(gd.enemies.len() >= 25);
        assert!(gd.stages.len() >= 8);
        assert!(gd.meta_upgrades.len() >= 5);
        assert!(gd.achievements.len() >= 5);
        assert!(gd.weapons["void_revolver"].projectiles >= 2);
        assert!(gd.weapons["photon_shotgun"].projectiles >= 5);
        assert!(gd.enemies.contains_key("h4ck3r"));
        assert!(gd.enemies.contains_key("majin_sonic"));
        assert!(gd.enemies.contains_key("origin_x_majin"));
        assert!(gd.enemies.contains_key("the_prince"));
        assert!(gd.enemies.contains_key("the_king"));
        assert!(!gd.palette.is_empty());
    }

    #[test]
    fn parse_hex_color_handles_unicode_safely() {
        assert_eq!(parse_hex_color("#ff00aa"), Some([255, 0, 170, 255]));
        assert_eq!(parse_hex_color(" #11223344 "), Some([0x11, 0x22, 0x33, 0x44]));
        // 8-byte UTF-8 string that would panic if sliced without is_ascii()
        assert_eq!(parse_hex_color("#🦀🦀"), None);
        assert_eq!(parse_hex_color("#éééé"), None);
    }
}
