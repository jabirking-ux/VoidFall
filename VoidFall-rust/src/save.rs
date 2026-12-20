use crate::data::GameData;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

pub const SAVE_VERSION: u32 = 1;
pub const DEFAULT_SAVE_FILENAME: &str = "voidfall_save.json";

#[derive(Debug)]
pub enum SaveError {
    Io { path: PathBuf, source: std::io::Error },
    Json { path: PathBuf, source: serde_json::Error },
}

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SaveError::Io { path, source } => {
                write!(f, "Save I/O error at {}: {}", path.display(), source)
            }
            SaveError::Json { path, source } => {
                write!(f, "Save JSON error at {}: {}", path.display(), source)
            }
        }
    }
}

impl std::error::Error for SaveError {}

fn default_save_version() -> u32 {
    SAVE_VERSION
}

fn default_unlocked_characters() -> Vec<String> {
    vec!["vael".to_string(), "lyra".to_string()]
}

fn default_unlocked_stages() -> Vec<String> {
    vec![
        "forgotten_forest".to_string(),
        "frozen_ruins".to_string(),
        "corrupted_temple".to_string(),
    ]
}

fn default_highest_level() -> i32 {
    1
}

fn default_master_vol() -> f32 {
    0.85
}

fn default_music_vol() -> f32 {
    0.65
}

fn default_sfx_vol() -> f32 {
    0.85
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SaveStats {
    #[serde(default)]
    pub total_runs: u64,
    #[serde(default)]
    pub victories: u64,
    #[serde(default)]
    pub total_kills: u64,
    #[serde(default)]
    pub total_time_sec: f64,
    #[serde(default)]
    pub best_time_sec: f64,
    #[serde(default = "default_highest_level")]
    pub highest_level: i32,
}

impl Default for SaveStats {
    fn default() -> Self {
        Self {
            total_runs: 0,
            victories: 0,
            total_kills: 0,
            total_time_sec: 0.0,
            best_time_sec: 0.0,
            highest_level: 1,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SaveSettings {
    #[serde(default = "default_master_vol")]
    pub master_volume: f32,
    #[serde(default = "default_music_vol")]
    pub music_volume: f32,
    #[serde(default = "default_sfx_vol")]
    pub sfx_volume: f32,
    #[serde(default)]
    pub fullscreen: bool,
    #[serde(default = "default_true")]
    pub screen_shake: bool,
    #[serde(default = "default_true")]
    pub damage_numbers: bool,
}

impl Default for SaveSettings {
    fn default() -> Self {
        Self {
            master_volume: 0.85,
            music_volume: 0.65,
            sfx_volume: 0.85,
            fullscreen: false,
            screen_shake: true,
            damage_numbers: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct EquippedWeaponSummary {
    pub id: String,
    pub name: String,
    pub level: i32,
    pub evolved: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct EquippedPassiveSummary {
    pub id: String,
    pub level: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RunSummary {
    pub victory: bool,
    pub character_id: String,
    pub stage_id: String,
    pub elapsed: f32,
    pub kills: u64,
    pub level: i32,
    pub damage_dealt: f32,
    pub shards_earned: i64,
    pub weapons: Vec<EquippedWeaponSummary>,
    pub passives: Vec<EquippedPassiveSummary>,
}

/// Persistent player progression, unlocks, statistics, and audio/display settings.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SaveData {
    #[serde(default = "default_save_version")]
    pub version: u32,
    #[serde(default)]
    pub void_shards: i64,
    #[serde(default)]
    pub cleared_stages: Vec<String>,
    #[serde(default = "default_unlocked_characters")]
    pub unlocked_characters: Vec<String>,
    #[serde(default = "default_unlocked_stages")]
    pub unlocked_stages: Vec<String>,
    #[serde(default)]
    pub meta_ranks: HashMap<String, i32>,
    #[serde(default)]
    pub achievements: Vec<String>,
    #[serde(default)]
    pub stats: SaveStats,
    #[serde(default)]
    pub settings: SaveSettings,
}

impl Default for SaveData {
    fn default() -> Self {
        Self {
            version: SAVE_VERSION,
            void_shards: 0,
            cleared_stages: Vec::new(),
            unlocked_characters: default_unlocked_characters(),
            unlocked_stages: default_unlocked_stages(),
            meta_ranks: HashMap::new(),
            achievements: Vec::new(),
            stats: SaveStats::default(),
            settings: SaveSettings::default(),
        }
    }
}

impl SaveData {
    /// Returns the default save path (`voidfall_save.json` in the current working directory).
    pub fn default_path() -> PathBuf {
        PathBuf::from(DEFAULT_SAVE_FILENAME)
    }

    /// Returns the save file path for instance slot `1..=5`.
    pub fn instance_path(slot: usize) -> PathBuf {
        let clamped = slot.clamp(1, 5);
        if clamped == 1 {
            Self::default_path()
        } else {
            PathBuf::from(format!("voidfall_save_slot_{clamped}.json"))
        }
    }

    /// Returns true if a save file exists for instance slot `1..=5`.
    pub fn instance_exists(slot: usize) -> bool {
        Self::instance_path(slot).is_file()
    }

    /// Deletes the save file and its backup for instance slot `1..=5`.
    pub fn delete_instance(slot: usize) {
        let p = Self::instance_path(slot);
        let _ = fs::remove_file(&p);
        let _ = fs::remove_file(Self::backup_path(&p));
    }

    /// Computes the backup path (`*.bak.json`) alongside `path`.
    pub fn backup_path(path: &Path) -> PathBuf {
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("voidfall_save");
        path.with_file_name(format!("{stem}.bak.json"))
    }

    /// Serializes this save to pretty-printed JSON, writing a backup of any valid existing file first.
    pub fn save_json(&self, path: impl AsRef<Path>) -> Result<(), SaveError> {
        let path = path.as_ref();
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent).map_err(|source| SaveError::Io {
                    path: parent.to_path_buf(),
                    source,
                })?;
            }
        }

        if path.is_file() {
            if let Ok(existing_text) = fs::read_to_string(path) {
                if serde_json::from_str::<SaveData>(&existing_text).is_ok() {
                    let bak = Self::backup_path(path);
                    let _ = fs::write(&bak, existing_text);
                }
            }
        }

        let json = serde_json::to_string_pretty(self).map_err(|source| SaveError::Json {
            path: path.to_path_buf(),
            source,
        })?;
        let tmp_path = path.with_extension("json.tmp");
        fs::write(&tmp_path, &json).map_err(|source| SaveError::Io {
            path: tmp_path.clone(),
            source,
        })?;
        if let Err(err) = fs::rename(&tmp_path, path) {
            let _ = fs::remove_file(&tmp_path);
            return Err(SaveError::Io {
                path: path.to_path_buf(),
                source: err,
            });
        }
        Ok(())
    }

    /// Loads save data from JSON at `path`, falling back to `.bak.json` if the primary file is corrupted.
    pub fn load_json(path: impl AsRef<Path>) -> Result<Self, SaveError> {
        let path = path.as_ref();
        match Self::try_read_file(path) {
            Ok(mut save) => {
                save.migrate_and_validate();
                Ok(save)
            }
            Err(primary_err) => {
                let bak = Self::backup_path(path);
                if bak.is_file() {
                    if let Ok(mut recovered) = Self::try_read_file(&bak) {
                        recovered.migrate_and_validate();
                        return Ok(recovered);
                    }
                }
                Err(primary_err)
            }
        }
    }

    /// Loads save data from `path`, or creates and saves a fresh default save if missing/unreadable.
    pub fn load_or_create(path: impl AsRef<Path>) -> Self {
        let path = path.as_ref();
        match Self::load_json(path) {
            Ok(save) => save,
            Err(_) => {
                let def = Self::default();
                let _ = def.save_json(path);
                def
            }
        }
    }

    fn try_read_file(path: &Path) -> Result<Self, SaveError> {
        let text = fs::read_to_string(path).map_err(|source| SaveError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        serde_json::from_str::<Self>(&text).map_err(|source| SaveError::Json {
            path: path.to_path_buf(),
            source,
        })
    }

    /// Ensures required defaults and schema migrations are applied.
    pub fn migrate_and_validate(&mut self) {
        self.version = SAVE_VERSION;
        for ch in ["vael", "lyra"] {
            if !self.unlocked_characters.iter().any(|c| c == ch) {
                self.unlocked_characters.push(ch.to_string());
            }
        }
        for sid in ["forgotten_forest", "frozen_ruins", "corrupted_temple"] {
            if !self.unlocked_stages.iter().any(|s| s == sid) {
                self.unlocked_stages.push(sid.to_string());
            }
        }
        dedup_non_empty(&mut self.unlocked_characters);
        dedup_non_empty(&mut self.unlocked_stages);
        dedup_non_empty(&mut self.cleared_stages);
        dedup_non_empty(&mut self.achievements);
        self.meta_ranks.retain(|k, rank| !k.is_empty() && *rank > 0);

        self.void_shards = self.void_shards.max(0);
        self.stats.highest_level = self.stats.highest_level.max(1);
        if !self.stats.total_time_sec.is_finite() || self.stats.total_time_sec < 0.0 {
            self.stats.total_time_sec = 0.0;
        }
        if !self.stats.best_time_sec.is_finite() || self.stats.best_time_sec < 0.0 {
            self.stats.best_time_sec = 0.0;
        }

        self.settings.master_volume = sanitize_unit_f32(self.settings.master_volume, default_master_vol());
        self.settings.music_volume = sanitize_unit_f32(self.settings.music_volume, default_music_vol());
        self.settings.sfx_volume = sanitize_unit_f32(self.settings.sfx_volume, default_sfx_vol());
    }

    pub fn is_character_unlocked(&self, char_id: &str) -> bool {
        self.unlocked_characters.iter().any(|c| c == char_id)
    }

    pub fn unlock_character(&mut self, char_id: &str, cost: i64) -> bool {
        if char_id.is_empty() || cost < 0 {
            return false;
        }
        if self.is_character_unlocked(char_id) {
            return true;
        }
        if self.void_shards < cost {
            return false;
        }
        self.void_shards -= cost;
        self.unlocked_characters.push(char_id.to_string());
        true
    }

    pub fn is_stage_unlocked(&self, stage_id: &str) -> bool {
        self.unlocked_stages.iter().any(|s| s == stage_id)
    }

    pub fn is_stage_cleared(&self, stage_id: &str) -> bool {
        self.cleared_stages.iter().any(|s| s == stage_id)
    }

    pub fn get_meta_rank(&self, upgrade_id: &str) -> i32 {
        *self.meta_ranks.get(upgrade_id).unwrap_or(&0)
    }

    pub fn get_meta_cost(&self, upgrade_id: &str, data: &GameData) -> i64 {
        let Some(cfg) = data.meta_upgrades.get(upgrade_id) else {
            return 999_999;
        };
        let rank = self.get_meta_rank(upgrade_id).max(0) as i64;
        cfg.base_cost
            .saturating_add(rank.saturating_mul(cfg.cost_step))
            .max(0)
    }

    pub fn purchase_meta_upgrade(&mut self, upgrade_id: &str, data: &GameData) -> bool {
        let Some(cfg) = data.meta_upgrades.get(upgrade_id) else {
            return false;
        };
        let rank = self.get_meta_rank(upgrade_id).max(0);
        if cfg.max_rank <= 0 || rank >= cfg.max_rank {
            return false;
        }
        let cost = self.get_meta_cost(upgrade_id, data);
        if self.void_shards < cost {
            return false;
        }
        self.void_shards -= cost;
        self.meta_ranks.insert(upgrade_id.to_string(), rank + 1);
        true
    }

    pub fn get_meta_bonus(&self, stat_name: &str, data: &GameData) -> f32 {
        let mut total = 0.0f32;
        for (uid, &rank) in &self.meta_ranks {
            if let Some(cfg) = data.meta_upgrades.get(uid) {
                if cfg.stat == stat_name {
                    total += (rank as f32) * cfg.per_rank;
                }
            }
        }
        total
    }

    pub fn unlock_achievement(&mut self, ach_id: &str, data: &GameData) -> bool {
        if ach_id.is_empty() || self.achievements.iter().any(|a| a == ach_id) {
            return false;
        }
        self.achievements.push(ach_id.to_string());
        if let Some(cfg) = data.achievements.get(ach_id) {
            self.void_shards = self.void_shards.saturating_add(cfg.reward_shards.max(0));
        }
        true
    }

    pub fn record_run(&mut self, summary: &RunSummary, data: &GameData) {
        self.void_shards = self.void_shards.saturating_add(summary.shards_earned.max(0));
        self.stats.total_runs += 1;

        if summary.victory {
            self.stats.victories += 1;
            if !summary.stage_id.is_empty()
                && !self.cleared_stages.iter().any(|s| s == &summary.stage_id)
            {
                self.cleared_stages.push(summary.stage_id.clone());
            }

            let order = [
                "forgotten_forest",
                "ancient_ruins",
                "volcanic_wasteland",
                "frozen_ruins",
                "corrupted_temple",
                "the_kingdom",
            ];
            if let Some(idx) = order.iter().position(|&s| s == summary.stage_id) {
                if idx + 1 < order.len() {
                    let next_stage = order[idx + 1];
                    if !self.is_stage_unlocked(next_stage) {
                        self.unlocked_stages.push(next_stage.to_string());
                    }
                }
            }
        }

        self.stats.total_kills += summary.kills;
        let elapsed = if summary.elapsed.is_finite() {
            (summary.elapsed as f64).max(0.0)
        } else {
            0.0
        };
        self.stats.total_time_sec += elapsed;
        self.stats.best_time_sec = self.stats.best_time_sec.max(elapsed);
        self.stats.highest_level = self.stats.highest_level.max(summary.level.max(1));

        if summary.kills >= 100 {
            self.unlock_achievement("first_blood", data);
        }
        if self.stats.total_kills >= 1000 {
            self.unlock_achievement("slayer_1000", data);
        }
        if summary.victory {
            self.unlock_achievement("archon_slain", data);
        }
    }
}

fn sanitize_unit_f32(val: f32, default: f32) -> f32 {
    if val.is_finite() {
        val.clamp(0.0, 1.0)
    } else {
        default
    }
}

fn dedup_non_empty(list: &mut Vec<String>) {
    let mut seen = std::collections::HashSet::with_capacity(list.len());
    list.retain(|item| !item.is_empty() && seen.insert(item.clone()));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_and_load_roundtrip_and_backup_recovery() {
        let dir = std::env::temp_dir().join("voidfall_save_test");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("test_save.json");

        let mut save = SaveData::default();
        save.void_shards = 250;
        save.cleared_stages.push("the_kingdom".to_string());
        save.unlock_character("kael", 150);
        assert_eq!(save.void_shards, 100);
        assert!(save.is_character_unlocked("kael"));

        save.save_json(&path).unwrap();
        // Save a second time so .bak.json is created.
        save.void_shards = 175;
        save.save_json(&path).unwrap();

        let loaded = SaveData::load_json(&path).unwrap();
        assert_eq!(loaded.void_shards, 175);
        assert!(loaded.is_stage_cleared("the_kingdom"));

        // Corrupt primary save and verify backup recovery works.
        fs::write(&path, "{not valid json").unwrap();
        let recovered = SaveData::load_json(&path).unwrap();
        assert_eq!(recovered.void_shards, 100);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn migrate_and_validate_sanitizes_corrupt_fields() {
        let mut save = SaveData::default();
        save.void_shards = -50;
        save.stats.highest_level = -3;
        save.stats.total_time_sec = f64::NAN;
        save.stats.best_time_sec = -12.0;
        save.settings.master_volume = f32::NAN;
        save.settings.music_volume = 2.5;
        save.settings.sfx_volume = -0.5;
        save.unlocked_characters.push("vael".to_string());
        save.unlocked_characters.push(String::new());
        save.meta_ranks.insert("might".to_string(), -2);
        save.meta_ranks.insert(String::new(), 3);

        save.migrate_and_validate();

        assert_eq!(save.void_shards, 0);
        assert_eq!(save.stats.highest_level, 1);
        assert_eq!(save.stats.total_time_sec, 0.0);
        assert_eq!(save.stats.best_time_sec, 0.0);
        assert_eq!(save.settings.master_volume, 0.85);
        assert_eq!(save.settings.music_volume, 1.0);
        assert_eq!(save.settings.sfx_volume, 0.0);
        assert_eq!(
            save.unlocked_characters.iter().filter(|c| *c == "vael").count(),
            1
        );
        assert!(!save.unlocked_characters.iter().any(|c| c.is_empty()));
        assert!(!save.meta_ranks.contains_key("might"));
        assert!(!save.meta_ranks.contains_key(""));
        assert!(!save.unlock_character("kael", -10));
    }
}
