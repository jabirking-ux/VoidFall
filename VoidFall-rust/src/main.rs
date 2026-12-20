mod audio;
mod process_guard;
mod svg_cache;

use std::fs;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use eframe::egui::{
    self, Align, Align2, Color32, FontData, FontDefinitions, FontFamily, FontId, Key, Layout,
    Margin, Pos2, Rect, Rounding, Sense, Stroke, TextStyle, Vec2, ViewportCommand,
};
use rand::Rng;
use voidfall::data::{strip_res_prefix, GameData, StageDef};
use voidfall::save::SaveData;
use voidfall::sim::{
    ArenaState, BossState, PickupKind, PlayerInput, SimEvent, UpgradeChoice, UpgradeKind,
    ARENA_HEIGHT, ARENA_WIDTH, TILE_SIZE,
};

use audio::AudioEngine;
use svg_cache::{draw_sprite, SvgCache};

// ============================================================================
// Palette & Theme Constants (1:1 with VOIDFALL Master Palette / UITheme)
// ============================================================================

const COL_CLEAR: Color32 = Color32::from_rgb(11, 9, 20); // #0b0914
const COL_BG_DARK: Color32 = Color32::from_rgb(15, 12, 26); // #0f0c1a
const COL_BG_PANEL: Color32 = Color32::from_rgb(26, 21, 43); // #1a152b
const COL_BORDER: Color32 = Color32::from_rgb(74, 59, 117); // #4a3b75
const COL_BORDER_HI: Color32 = Color32::from_rgb(157, 78, 221); // #9d4edd
const COL_VOID_DARK: Color32 = Color32::from_rgb(44, 22, 77); // #2c164d
const COL_VOID_MID: Color32 = Color32::from_rgb(92, 39, 153); // #5c2799
const COL_VOID_GLOW: Color32 = Color32::from_rgb(224, 170, 255); // #e0aaff
const COL_ASTRAL_BRIGHT: Color32 = Color32::from_rgb(76, 201, 240); // #4cc9f0
const COL_CRIMSON_BRIGHT: Color32 = Color32::from_rgb(247, 37, 78); // #f7254e
const COL_CRIMSON_MID: Color32 = Color32::from_rgb(164, 22, 35); // #a41623
const COL_CRIMSON_GLOW: Color32 = Color32::from_rgb(255, 143, 163); // #ff8fa3
const COL_GOLD_BRIGHT: Color32 = Color32::from_rgb(244, 196, 48); // #f4c430
const COL_TOXIC_BRIGHT: Color32 = Color32::from_rgb(100, 223, 107); // #64df6b
const COL_TEXT_PRI: Color32 = Color32::from_rgb(241, 236, 248); // #f1ecf8
const COL_TEXT_MUT: Color32 = Color32::from_rgb(163, 152, 191); // #a398bf
const COL_STEEL_BRIGHT: Color32 = Color32::from_rgb(154, 163, 184); // #9aa3b8
const COL_BTN_DISABLED_BORDER: Color32 = Color32::from_rgb(38, 29, 61); // #261d3d
const COL_TEXT_SHADOW: Color32 = Color32::from_rgba_premultiplied(9, 7, 17, 217);
const COL_PANEL_SHADOW: Color32 = Color32::from_rgba_premultiplied(4, 2, 10, 199);

const LOGICAL_WIDTH: f32 = 480.0;
const LOGICAL_HEIGHT: f32 = 270.0;

// UITheme font sizes in 480x270 logical space
const FONT_XS: f32 = 6.0;
const FONT_SM: f32 = 7.0;
const FONT_MD: f32 = 9.0;
const FONT_LG: f32 = 13.0;
const FONT_TITLE: f32 = 20.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Screen {
    MainMenu,
    CharacterSelect,
    Armory,
    Settings,
    Instances,
    Gameplay,
    Results,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ArmoryTab {
    MetaUpgrades,
    Stats,
    Achievements,
}

struct ChatLine {
    text: String,
    remaining: f32,
    color: Color32,
}

struct ToastBanner {
    text: String,
    color: Color32,
    elapsed: f32,
    duration: f32,
}

struct MajinQuoteBanner {
    svg_path: String,
    elapsed: f32,
    duration: f32,
}

struct AmbientParticle {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    size: f32,
    life: f32,
    max_life: f32,
}

struct VoidFallApp {
    data: GameData,
    save: SaveData,
    active_save_slot: usize,
    svg_cache: SvgCache,
    audio: AudioEngine,
    preloaded_svgs: bool,

    screen: Screen,
    armory_tab: ArmoryTab,
    selected_char_id: String,
    selected_stage_id: String,

    save_feedback: Option<(String, Instant)>,
    load_feedback: Option<(String, Instant)>,

    sound_test_code: String,
    sound_test_status: String,

    dev_unlocked: bool,
    dev_console_open: bool,
    dev_password: String,
    dev_password_err: String,
    dev_world_idx: usize,
    dev_boss_idx: usize,
    dev_time_input: String,
    dev_break_timer: Option<f32>,

    arena: Option<ArenaState>,
    paused: bool,
    pause_settings_open: bool,

    last_frame_time: Instant,
    shake_timer: f32,
    shake_intensity: f32,
    level_flash_timer: f32,
    majin_intro_started: bool,
    majin_hp_bar_scale: f32,
    majin_close_primed: bool,
    majin_close_unlocked: bool,
    endless_intro_timer: Option<f32>,
    kingdom_teaser_timer: Option<f32>,

    chat_lines: Vec<ChatLine>,
    toast: Option<ToastBanner>,
    majin_quote: Option<MajinQuoteBanner>,
    ambient_particles: Vec<AmbientParticle>,

    last_ui_scale: f32,
    menu_col_h: f32,
    settings_panel_h: f32,
    results_panel_h: f32,
    upgrade_modal_h: f32,
    pause_panel_h: f32,
}

impl VoidFallApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let initial_scale = 1280.0 / LOGICAL_WIDTH;
        install_fonts(&cc.egui_ctx);
        apply_egui_style(&cc.egui_ctx, initial_scale);

        let data = GameData::load_default().unwrap_or_default();
        let save = SaveData::load_or_create(SaveData::default_path());
        let svg_cache = SvgCache::new();
        let mut audio = AudioEngine::new();
        audio.set_volumes(
            save.settings.master_volume,
            save.settings.music_volume,
            save.settings.sfx_volume,
        );
        audio.start_ambient_music("");

        if save.settings.fullscreen {
            cc.egui_ctx
                .send_viewport_cmd(ViewportCommand::Fullscreen(true));
        }

        let ambient_particles = make_ambient_particles(ARENA_WIDTH * 0.5, ARENA_HEIGHT * 0.5);

        let mut app = Self {
            data,
            save,
            active_save_slot: 1,
            svg_cache,
            audio,
            preloaded_svgs: false,
            screen: Screen::MainMenu,
            armory_tab: ArmoryTab::MetaUpgrades,
            selected_char_id: "vael".to_string(),
            selected_stage_id: "forgotten_forest".to_string(),
            save_feedback: None,
            load_feedback: None,
            sound_test_code: String::new(),
            sound_test_status: String::new(),
            dev_unlocked: false,
            dev_console_open: false,
            dev_password: String::new(),
            dev_password_err: String::new(),
            dev_world_idx: 0,
            dev_boss_idx: 0,
            dev_time_input: String::new(),
            dev_break_timer: None,
            arena: None,
            paused: false,
            pause_settings_open: false,
            last_frame_time: Instant::now(),
            shake_timer: 0.0,
            shake_intensity: 0.0,
            level_flash_timer: 0.0,
            majin_intro_started: false,
            majin_hp_bar_scale: 3.0,
            majin_close_primed: false,
            majin_close_unlocked: false,
            endless_intro_timer: None,
            kingdom_teaser_timer: None,
            chat_lines: Vec::new(),
            toast: None,
            majin_quote: None,
            ambient_particles,
            last_ui_scale: initial_scale,
            menu_col_h: 235.0 * initial_scale,
            settings_panel_h: 175.0 * initial_scale,
            results_panel_h: 145.0 * initial_scale,
            upgrade_modal_h: 215.0 * initial_scale,
            pause_panel_h: 130.0 * initial_scale,
        };
        if std::env::args().any(|a| a == "--majin-resume") {
            let char_id = app.selected_char_id.clone();
            app.start_standard_run(&char_id, "endless_majin", true);
        }
        app
    }

    fn seed_now() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(42)
    }

    fn persist_save(&self) {
        let _ = self.save.save_json(SaveData::instance_path(self.active_save_slot));
    }

    fn apply_audio_and_display_settings(&mut self, ctx: &egui::Context) {
        self.audio.set_volumes(
            self.save.settings.master_volume,
            self.save.settings.music_volume,
            self.save.settings.sfx_volume,
        );
        ctx.send_viewport_cmd(ViewportCommand::Fullscreen(self.save.settings.fullscreen));
        self.persist_save();
    }

    fn start_standard_run(&mut self, char_id: &str, stage_id: &str, no_autospawn: bool) {
        self.selected_char_id = char_id.to_string();
        self.selected_stage_id = stage_id.to_string();
        let mut arena = ArenaState::new(
            &self.data,
            &self.save,
            &self.selected_char_id,
            &self.selected_stage_id,
            Self::seed_now(),
        );
        arena.simulation_no_autospawn = no_autospawn || arena.is_majin_stage();
        if stage_id == "endless_majin" {
            process_guard::install_process_guard(true);
        } else {
            process_guard::release_for_victory();
        }
        self.prepare_gameplay_state(arena);
    }

    fn start_hacker_run(&mut self) {
        self.selected_stage_id = "the_kingdom".to_string();
        let arena = ArenaState::new_hacker_encounter(
            &self.data,
            &self.save,
            &self.selected_char_id,
            Self::seed_now(),
        );
        self.prepare_gameplay_state(arena);
    }

    fn retry_last_run(&mut self, char_id: &str, stage_id: &str) {
        let (prev_no_auto, prev_hacker, prev_secret_boss) = self
            .arena
            .as_ref()
            .map(|a| {
                (
                    a.simulation_no_autospawn,
                    a.is_hacker_fight,
                    a.secret_boss_id.clone(),
                )
            })
            .unwrap_or((false, false, None));

        if prev_secret_boss.as_deref() == Some("h4ck3r") || prev_hacker {
            self.selected_char_id = char_id.to_string();
            self.start_hacker_run();
        } else if stage_id == "endless_majin" || stage_id == "origin_x" {
            self.start_standard_run(char_id, stage_id, true);
        } else if let Some(boss_id) = prev_secret_boss {
            self.selected_char_id = char_id.to_string();
            self.selected_stage_id = stage_id.to_string();
            let mut arena = ArenaState::new(
                &self.data,
                &self.save,
                &self.selected_char_id,
                &self.selected_stage_id,
                Self::seed_now(),
            );
            arena.simulation_no_autospawn = true;
            arena.trigger_secret_boss(&self.data, &self.save, &boss_id);
            self.prepare_gameplay_state(arena);
        } else {
            self.start_standard_run(char_id, stage_id, prev_no_auto);
        }
    }

    fn prepare_gameplay_state(&mut self, arena: ArenaState) {
        let is_majin = arena.is_majin_stage();
        let stage_id = arena.stage_id.clone();
        let px = arena.player.x;
        let py = arena.player.y;
        self.arena = Some(arena);
        self.screen = Screen::Gameplay;
        self.paused = false;
        self.pause_settings_open = false;
        self.dev_console_open = false;
        self.shake_timer = 0.0;
        self.shake_intensity = 0.0;
        self.level_flash_timer = 0.0;
        self.majin_intro_started = false;
        self.majin_hp_bar_scale = 3.0;
        self.majin_close_primed = false;
        self.majin_close_unlocked = false;
        self.endless_intro_timer = None;
        self.kingdom_teaser_timer = None;
        self.chat_lines.clear();
        self.toast = None;
        self.majin_quote = None;
        self.ambient_particles = make_ambient_particles(px, py);

        if is_majin {
            self.audio.stop_music();
        } else {
            self.audio.start_ambient_music(&stage_id);
        }
    }

    fn go_to_main_menu(&mut self) {
        self.screen = Screen::MainMenu;
        self.paused = false;
        self.pause_settings_open = false;
        self.dev_console_open = false;
        self.majin_close_primed = false;
        self.majin_close_unlocked = false;
        self.arena = None;
        self.audio.set_music_paused(false);
        self.audio.start_ambient_music("");
    }

    fn is_kingdom_cleared_or_dev(&mut self) -> bool {
        if self.save.is_stage_cleared("the_kingdom") || self.dev_unlocked {
            return true;
        }
        self.sound_test_status = "Beat The Kingdom first!".to_string();
        false
    }

    fn submit_sound_test(&mut self) {
        let code = self.sound_test_code.trim().to_string();
        let lower = code.to_lowercase();
        if code == "11 11" {
            if self.is_kingdom_cleared_or_dev() {
                self.sound_test_status.clear();
                self.start_hacker_run();
            }
        } else if code == "∞" || lower == "fun is infinite" {
            if self.is_kingdom_cleared_or_dev() {
                self.sound_test_status.clear();
                let char_id = self.selected_char_id.clone();
                self.start_standard_run(&char_id, "endless_majin", true);
            }
        } else if lower == "originx" || lower == "origin x" {
            if self.is_kingdom_cleared_or_dev() {
                self.sound_test_status.clear();
                let char_id = self.selected_char_id.clone();
                self.start_standard_run(&char_id, "origin_x", true);
            }
        } else {
            self.audio.play_sfx("ui_click", 0.05);
            self.sound_test_status = "OK".to_string();
        }
    }

    fn drain_sim_events(&mut self) {
        let events = match self.arena.as_mut() {
            Some(a) => a.drain_events(),
            None => return,
        };
        if events.is_empty() {
            return;
        }

        let mut rng = rand::thread_rng();
        for ev in events {
            match ev {
                SimEvent::PlaySfx(name) => {
                    self.audio.play_sfx(name, 0.08);
                }
                SimEvent::ScreenShake {
                    intensity,
                    duration,
                } => {
                    if self.save.settings.screen_shake {
                        self.shake_intensity = self.shake_intensity.max(intensity);
                        self.shake_timer = self.shake_timer.max(duration);
                    }
                }
                SimEvent::Hitstop { .. } => {}
                SimEvent::LevelUp { .. } => {
                    self.level_flash_timer = 0.45;
                }
                SimEvent::BossSpawned {
                    boss_id, boss_name, ..
                } => {
                    self.toast = Some(ToastBanner {
                        text: format!("BOSS APPROACHES: {}", boss_name.to_uppercase()),
                        color: COL_CRIMSON_GLOW,
                        elapsed: 0.0,
                        duration: 2.7,
                    });
                    if boss_id == "majin_sonic" || boss_id == "origin_x_majin" {
                        self.majin_hp_bar_scale = rng.gen_range(2.6..=3.4);
                    } else {
                        self.audio.start_ambient_music("boss");
                    }
                }
                SimEvent::BossMessage(msg) => {
                    let color = if msg.contains("BAN HAMMER") {
                        COL_CRIMSON_BRIGHT
                    } else if msg.starts_with("THE ") {
                        COL_GOLD_BRIGHT
                    } else {
                        COL_ASTRAL_BRIGHT
                    };
                    self.chat_lines.push(ChatLine {
                        text: msg,
                        remaining: 7.0,
                        color,
                    });
                    if self.chat_lines.len() > 4 {
                        let excess = self.chat_lines.len() - 4;
                        self.chat_lines.drain(0..excess);
                    }
                }
                SimEvent::BossDefeated { boss_id, .. } => {
                    self.toast = Some(ToastBanner {
                        text: "BOSS VANQUISHED!".to_string(),
                        color: COL_GOLD_BRIGHT,
                        elapsed: 0.0,
                        duration: 2.5,
                    });
                    if let Some(a) = &self.arena {
                        if !a.is_majin_stage()
                            && boss_id != "majin_sonic"
                            && boss_id != "origin_x_majin"
                            && a.bosses.iter().all(|b| b.is_dead)
                        {
                            self.audio.start_ambient_music(&a.stage_id);
                        }
                    }
                }
                SimEvent::MajinQuoteSvg(path) => {
                    self.majin_quote = Some(MajinQuoteBanner {
                        svg_path: path,
                        elapsed: 0.0,
                        duration: 1.5,
                    });
                }
                SimEvent::AchievementUnlocked(ach_id) => {
                    let name = self
                        .data
                        .achievements
                        .get(&ach_id)
                        .map(|a| a.name.clone())
                        .unwrap_or(ach_id);
                    self.toast = Some(ToastBanner {
                        text: format!("ACHIEVEMENT: {name}"),
                        color: COL_TOXIC_BRIGHT,
                        elapsed: 0.0,
                        duration: 2.6,
                    });
                }
                SimEvent::PlayerBanned => {
                    if let Some(a) = &self.arena {
                        a.commit_summary_to_save(&self.data, &mut self.save);
                    }
                    self.persist_save();
                    self.audio.stop_music();
                    self.audio.play_sfx("player_hurt", 0.0);
                    self.paused = false;
                    self.pause_settings_open = false;
                    self.dev_console_open = false;
                }
                SimEvent::RunEnded { .. } => {
                    if let Some(a) = &self.arena {
                        if !a.player_banned {
                            a.commit_summary_to_save(&self.data, &mut self.save);
                            self.persist_save();
                        }
                        self.audio.stop_music();
                        if !a.player_banned {
                            if (a.stage_id == "endless_majin" || a.stage_id == "origin_x")
                                && a.last_summary.as_ref().is_some_and(|s| s.victory)
                            {
                                process_guard::release_for_victory();
                            }
                            self.screen = Screen::Results;
                            self.paused = false;
                            self.pause_settings_open = false;
                        }
                    }
                }
            }
        }
    }

    fn step_ui_timers(&mut self, raw_dt: f32) {
        if self.shake_timer > 0.0 {
            self.shake_timer = (self.shake_timer - raw_dt).max(0.0);
        }
        if self.level_flash_timer > 0.0 {
            self.level_flash_timer = (self.level_flash_timer - raw_dt).max(0.0);
        }
        if let Some(t) = &mut self.toast {
            t.elapsed += raw_dt;
            if t.elapsed >= t.duration {
                self.toast = None;
            }
        }
        if let Some(q) = &mut self.majin_quote {
            q.elapsed += raw_dt;
            if q.elapsed >= q.duration {
                self.majin_quote = None;
            }
        }
        for line in &mut self.chat_lines {
            line.remaining -= raw_dt;
        }
        self.chat_lines.retain(|l| l.remaining > 0.0);

        if let Some(t) = self.endless_intro_timer.as_mut() {
            *t += raw_dt;
            if *t >= 1.55 {
                self.endless_intro_timer = None;
            }
        }
        if let Some(t) = self.dev_break_timer.as_mut() {
            *t += raw_dt;
            if *t >= 1.50 {
                self.dev_break_timer = None;
            }
        }
        if let Some(t) = self.kingdom_teaser_timer.as_mut() {
            *t += raw_dt;
            if *t >= 1.55 {
                self.kingdom_teaser_timer = None;
                self.go_to_main_menu();
            }
        }
    }

    fn step_ambient_particles(&mut self, dt: f32, stage_id: &str, player_x: f32, player_y: f32) {
        let mut rng = rand::thread_rng();
        let (gv_x, gv_y) = match stage_id {
            "ancient_ruins" => (0.0f32, -4.0f32),
            "volcanic_wasteland" => (6.0, -28.0),
            _ => (4.0, -8.0),
        };
        for p in &mut self.ambient_particles {
            p.life -= dt;
            p.vx += gv_x * dt * 0.4;
            p.vy += gv_y * dt * 0.4;
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            if p.life <= 0.0
                || (p.x - player_x).abs() > 280.0
                || (p.y - player_y).abs() > 170.0
            {
                p.max_life = rng.gen_range(2.2..=4.0);
                p.life = p.max_life;
                p.x = player_x + rng.gen_range(-260.0..=260.0);
                p.y = player_y + rng.gen_range(-160.0..=160.0);
                p.vx = rng.gen_range(-8.0..=8.0);
                p.vy = if stage_id == "volcanic_wasteland" {
                    rng.gen_range(-24.0..=-10.0)
                } else {
                    rng.gen_range(-12.0..=-3.0)
                };
            }
        }
    }

    fn on_majin_stage_for_lock(&self) -> bool {
        self.arena.as_ref().is_some_and(|a| {
            a.is_majin_stage()
                && !a.player_banned
                && (a.is_run_active
                    || (self.screen == Screen::Results
                        && a.last_summary.as_ref().is_some_and(|s| !s.victory)))
        })
    }

    fn is_majin_close_locked(&self) -> bool {
        !self.majin_close_unlocked && self.on_majin_stage_for_lock()
    }

    /// Processes `Ctrl+Alt+D` (dev console / prime Majin close unlock) and `Ctrl+Alt+O` (complete Majin close unlock).
    /// Returns `true` if a shortcut consumed the frame's hotkey handling.
    fn process_majin_and_dev_shortcuts(&mut self, dev_shortcut: bool, unlock_shortcut: bool) -> bool {
        if dev_shortcut {
            if self.on_majin_stage_for_lock() && !self.dev_console_open {
                self.majin_close_primed = true;
                if self.arena.as_ref().is_some_and(|a| a.is_run_active) {
                    self.dev_break_timer = Some(0.0);
                }
                return true;
            }
            self.dev_console_open = !self.dev_console_open;
            if self.dev_console_open && !self.dev_unlocked {
                self.dev_password.clear();
                self.dev_password_err.clear();
            }
            return true;
        }

        if unlock_shortcut && self.on_majin_stage_for_lock() {
            if self.majin_close_primed {
                self.majin_close_unlocked = true;
                self.majin_close_primed = false;
                self.toast = Some(ToastBanner {
                    text: "EXIT UNLOCKED".to_string(),
                    color: COL_ASTRAL_BRIGHT,
                    elapsed: 0.0,
                    duration: 1.8,
                });
            }
            return true;
        }

        false
    }

    fn handle_global_shortcuts(&mut self, ctx: &egui::Context) {
        // Ctrl + Alt + D -> Developer Console (or prime Majin exit unlock);
        // Ctrl + Alt + O -> complete Majin exit unlock when primed.
        let (dev_shortcut, unlock_shortcut, close_requested) = ctx.input(|i| {
            (
                i.modifiers.ctrl && i.modifiers.alt && i.key_pressed(Key::D),
                i.modifiers.ctrl && i.modifiers.alt && i.key_pressed(Key::O),
                i.viewport().close_requested(),
            )
        });
        let consumed = self.process_majin_and_dev_shortcuts(dev_shortcut, unlock_shortcut);

        // Block OS window close during Majin / Origin X stages unless unlocked via Ctrl+Alt+D -> Ctrl+Alt+O.
        if close_requested && self.is_majin_close_locked() {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
        }

        if consumed {
            return;
        }

        let esc_pressed = ctx.input(|i| i.key_pressed(Key::Escape));
        if !esc_pressed {
            return;
        }

        if self.dev_console_open {
            self.dev_console_open = false;
            return;
        }

        match self.screen {
            Screen::MainMenu | Screen::Instances => {}
            Screen::CharacterSelect | Screen::Armory | Screen::Settings => {
                self.audio.play_sfx("ui_click", 0.05);
                if self.screen == Screen::Settings {
                    self.persist_save();
                }
                self.screen = Screen::MainMenu;
            }
            Screen::Gameplay => {
                let Some(a) = &self.arena else {
                    return;
                };
                if a.player_banned || !a.is_run_active {
                    return;
                }
                if self.pause_settings_open {
                    self.audio.play_sfx("ui_click", 0.05);
                    self.persist_save();
                    self.pause_settings_open = false;
                } else if !a.is_awaiting_upgrade() {
                    self.audio.play_sfx("ui_click", 0.05);
                    self.paused = !self.paused;
                    let keep_music = self
                        .arena
                        .as_ref()
                        .map(|a| a.is_majin_stage() || a.stage_id == "origin_x")
                        .unwrap_or(false);
                    if !keep_music {
                        self.audio.set_music_paused(self.paused);
                    }
                }
            }
            Screen::Results => {}
        }
    }
}

impl eframe::App for VoidFallApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if !self.preloaded_svgs {
            self.svg_cache.preload_all(ctx);
            self.preloaded_svgs = true;
        }

        let now = Instant::now();
        let raw_dt = now
            .duration_since(self.last_frame_time)
            .as_secs_f32()
            .clamp(0.0, 0.1);
        self.last_frame_time = now;

        self.handle_global_shortcuts(ctx);
        self.step_ui_timers(raw_dt);

        if self.screen == Screen::Gameplay {
            let mut input = PlayerInput::default();
            let can_control = !self.paused
                && !self.pause_settings_open
                && !self.dev_console_open
                && self.arena.as_ref().is_some_and(|a| {
                    a.is_run_active && !a.is_awaiting_upgrade() && !a.player_banned
                });

            if can_control {
                ctx.input(|i| {
                    if i.key_down(Key::A) || i.key_down(Key::ArrowLeft) {
                        input.move_x -= 1.0;
                    }
                    if i.key_down(Key::D) || i.key_down(Key::ArrowRight) {
                        input.move_x += 1.0;
                    }
                    if i.key_down(Key::W) || i.key_down(Key::ArrowUp) {
                        input.move_y -= 1.0;
                    }
                    if i.key_down(Key::S) || i.key_down(Key::ArrowDown) {
                        input.move_y += 1.0;
                    }
                    input.activate_ability = i.key_pressed(Key::Space);
                });
            }

            if !self.paused && !self.pause_settings_open && !self.dev_console_open {
                let (stage_id_copy, px, py) = self
                    .arena
                    .as_ref()
                    .map(|a| (a.stage_id.clone(), a.player.x, a.player.y))
                    .unwrap_or_else(|| (String::new(), ARENA_WIDTH * 0.5, ARENA_HEIGHT * 0.5));
                self.step_ambient_particles(raw_dt, &stage_id_copy, px, py);

                if let Some(arena) = &mut self.arena {
                    arena.step(raw_dt, input, &self.data, &mut self.save);
                }
                self.drain_sim_events();

                // Trigger Endless Act ∞ card + OGG soundtrack right as Majin spawns after bonus levels.
                if !self.majin_intro_started {
                    let majin_stage_id = self
                        .arena
                        .as_ref()
                        .filter(|a| {
                            a.is_run_active
                                && a.is_majin_stage()
                                && !a.bosses.is_empty()
                                && !a.is_awaiting_upgrade()
                        })
                        .map(|a| a.stage_id.clone());
                    if let Some(sid) = majin_stage_id {
                        self.majin_intro_started = true;
                        self.endless_intro_timer = Some(0.0);
                        process_guard::install_process_guard(true);
                        self.audio.start_majin_stage_music(&sid);
                    }
                }
                if self.arena.as_ref().is_some_and(|a| a.stage_id == "endless_majin") {
                    if let Ok(pd) = std::env::var("PROGRAMDATA") {
                        let ts = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map(|d| d.as_secs())
                            .unwrap_or(0);
                        let _ = std::fs::write(
                            std::path::Path::new(&pd).join("MajinSonic\\majin_heartbeat"),
                            ts.to_string(),
                        );
                    }
                }
            }
            ctx.request_repaint();
        } else if self.kingdom_teaser_timer.is_some()
            || self.dev_break_timer.is_some()
            || self.save_feedback.is_some()
            || self.load_feedback.is_some()
        {
            ctx.request_repaint();
        }

        let (canvas, ui_scale) = compute_canvas(ctx.screen_rect());
        if (ui_scale - self.last_ui_scale).abs() > 0.002 {
            apply_egui_style(ctx, ui_scale);
            self.last_ui_scale = ui_scale;
        }

        let panel_frame = egui::Frame::none().fill(COL_CLEAR);
        egui::CentralPanel::default()
            .frame(panel_frame)
            .show(ctx, |ui| {
                if self.screen != Screen::Gameplay {
                    ui.painter().rect_filled(canvas, 0.0, COL_BG_DARK);
                }
                match self.screen {
                    Screen::MainMenu => self.ui_main_menu(ctx, ui, canvas, ui_scale),
                    Screen::Instances => self.ui_instances(ctx, ui, canvas, ui_scale),
                    Screen::CharacterSelect => self.ui_character_select(ctx, ui, canvas, ui_scale),
                    Screen::Armory => self.ui_armory(ui, canvas, ui_scale),
                    Screen::Settings => self.ui_settings_screen(ctx, ui, canvas, ui_scale),
                    Screen::Gameplay => self.ui_gameplay(ctx, ui, ui_scale),
                    Screen::Results => self.ui_results(ctx, ui, canvas, ui_scale),
                }
            });

        if self.dev_console_open {
            self.ui_dev_console(ctx, ui_scale);
        }
        if self.dev_break_timer.is_some() {
            self.ui_dev_break_overlay(ctx);
        }
        if self.kingdom_teaser_timer.is_some() {
            self.ui_kingdom_teaser_overlay(ctx, ui_scale);
        }
    }
}

// ============================================================================
// Main Menu, Character Select, Armory, Settings, Results Screens
// ============================================================================

impl VoidFallApp {
    fn ui_instances(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, canvas: Rect, s: f32) {
        let panel_w = (460.0 * s).min(canvas.width() - 40.0 * s);
        let panel_h = (360.0 * s).min(canvas.height() - 40.0 * s);
        let panel_rect = Rect::from_center_size(canvas.center(), egui::vec2(panel_w, panel_h));
        let painter = ui.painter();
        painter.rect_filled(panel_rect, 8.0 * s, egui::Color32::from_rgba_unmultiplied(14, 14, 24, 240));
        painter.rect_stroke(panel_rect, 8.0 * s, egui::Stroke::new(1.5 * s, egui::Color32::from_rgb(110, 80, 185)));

        let mut child_ui = ui.new_child(egui::UiBuilder::new().max_rect(panel_rect.shrink(18.0 * s)));
        child_ui.vertical_centered(|ui| {
            ui.label(egui::RichText::new("SAVE INSTANCES").size(22.0 * s).strong().color(egui::Color32::from_rgb(235, 225, 255)));
            ui.add_space(10.0 * s);
            for slot in 1..=5usize {
                let active = self.active_save_slot == slot;
                let exists = SaveData::instance_exists(slot);
                let info = if active {
                    format!("Slot {} (ACTIVE) — Shards: {} | Runs: {} | Kills: {}", slot, self.save.void_shards, self.save.stats.total_runs, self.save.stats.total_kills)
                } else if exists {
                    let preview = SaveData::load_or_create(SaveData::instance_path(slot));
                    format!("Slot {} — Shards: {} | Runs: {} | Kills: {}", slot, preview.void_shards, preview.stats.total_runs, preview.stats.total_kills)
                } else {
                    format!("Slot {} — Empty", slot)
                };
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(info).size(12.0 * s));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if exists && ui.button(egui::RichText::new("Delete").size(11.0 * s)).clicked() {
                            SaveData::delete_instance(slot);
                            if active {
                                self.save = SaveData::load_or_create(SaveData::instance_path(slot));
                                self.apply_audio_and_display_settings(ctx);
                            }
                        }
                        if !active {
                            let act_lbl = if exists { "Load" } else { "Create" };
                            if ui.button(egui::RichText::new(act_lbl).size(11.0 * s)).clicked() {
                                self.persist_save();
                                self.active_save_slot = slot;
                                self.save = SaveData::load_or_create(SaveData::instance_path(slot));
                                self.apply_audio_and_display_settings(ctx);
                            }
                        }
                    });
                });
                ui.add_space(6.0 * s);
            }
            ui.add_space(12.0 * s);
            if ui.button(egui::RichText::new("Back to Main Menu").size(14.0 * s)).clicked() {
                self.screen = Screen::MainMenu;
            }
        });
    }

    fn ui_main_menu(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, canvas: Rect, s: f32) {
        let painter = ui.painter();

        egui::Area::new(egui::Id::new("save_instances_btn"))
            .anchor(egui::Align2::LEFT_BOTTOM, egui::vec2(14.0 * s, -14.0 * s))
            .show(ctx, |ui| {
                let label = format!("INSTANCES (Slot {})", self.active_save_slot);
                if ui.button(egui::RichText::new(label).size(12.0 * s)).clicked() {
                    self.screen = Screen::Instances;
                }
            });

        // Top and bottom arcane accent bars matching main_menu.tscn (2px logical = 2*s)
        painter.rect_filled(
            Rect::from_min_max(canvas.min, Pos2::new(canvas.max.x, canvas.min.y + 2.0 * s)),
            0.0,
            Color32::from_rgba_unmultiplied(157, 78, 221, 166),
        );
        painter.rect_filled(
            Rect::from_min_max(Pos2::new(canvas.min.x, canvas.max.y - 2.0 * s), canvas.max),
            0.0,
            Color32::from_rgba_unmultiplied(74, 59, 117, 166),
        );

        // Top-right Shards badge (main_menu.tscn: offset -98..-8, 8..28)
        let shards_rect = Rect::from_min_max(
            Pos2::new(canvas.max.x - 98.0 * s, canvas.min.y + 8.0 * s),
            Pos2::new(canvas.max.x - 8.0 * s, canvas.min.y + 28.0 * s),
        );
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(shards_rect), |ui| {
            arcane_frame(s)
                .inner_margin(Margin::symmetric(6.0 * s, 3.0 * s))
                .show(ui, |ui| {
                    ui.set_min_size(ui.available_size());
                    ui.centered_and_justified(|ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0 * s;
                            if let Some(icon) =
                                self.svg_cache.get(ctx, "assets/svg/effects/void_shard.svg")
                            {
                                let sz = Vec2::splat(12.0 * s);
                                ui.add(egui::Image::new((icon.texture.id(), sz)).fit_to_exact_size(sz));
                            }
                            ui.colored_label(
                                COL_GOLD_BRIGHT,
                                egui::RichText::new(format!("{} SHARDS", self.save.void_shards))
                                    .size(FONT_MD * s),
                            );
                        });
                    });
                });
        });

        // Clear timed button feedback after 2.0s
        if let Some((_, ts)) = &self.save_feedback {
            if ts.elapsed().as_secs_f32() >= 2.0 {
                self.save_feedback = None;
            }
        }
        if let Some((_, ts)) = &self.load_feedback {
            if ts.elapsed().as_secs_f32() >= 2.0 {
                self.load_feedback = None;
            }
        }

        // True centered VBox matching main_menu.tscn CenterBox -> VBox
        let top_pad = ((canvas.height() - self.menu_col_h) * 0.5).max(4.0 * s);
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(canvas), |ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(4.0 * s);
            ui.vertical_centered(|ui| {
                ui.add_space(top_pad);
                let start_y = ui.cursor().min.y;

                if let Some(emblem) = self.svg_cache.get(ctx, "assets/svg/ui/title_emblem.svg") {
                    let sz = Vec2::splat(44.0 * s);
                    ui.add(egui::Image::new((emblem.texture.id(), sz)).fit_to_exact_size(sz));
                }
                ui.colored_label(
                    COL_TEXT_PRI,
                    egui::RichText::new("VOIDFALL").size(FONT_TITLE * s),
                );
                ui.colored_label(
                    COL_TEXT_MUT,
                    egui::RichText::new("SURVIVE THE RIFT").size(FONT_SM * s),
                );
                ui.add_space(4.0 * s);

                let btn_size = Vec2::new(140.0 * s, 20.0 * s);
                if arcane_button(ui, "Play", btn_size, s).clicked() {
                    self.audio.play_sfx("ui_click", 0.05);
                    if !self.save.is_character_unlocked(&self.selected_char_id) {
                        self.selected_char_id = "vael".to_string();
                    }
                    if !self.save.is_stage_unlocked(&self.selected_stage_id) {
                        self.selected_stage_id = "forgotten_forest".to_string();
                    }
                    self.screen = Screen::CharacterSelect;
                }

                if arcane_button(ui, "Armory & Upgrades", btn_size, s).clicked() {
                    self.audio.play_sfx("ui_click", 0.05);
                    self.screen = Screen::Armory;
                }

                if arcane_button(ui, "Settings", btn_size, s).clicked() {
                    self.audio.play_sfx("ui_click", 0.05);
                    self.sound_test_status.clear();
                    self.screen = Screen::Settings;
                }

                let save_label = self
                    .save_feedback
                    .as_ref()
                    .map(|(lbl, _)| lbl.as_str())
                    .unwrap_or("Save Data (.json)");
                if arcane_button(ui, save_label, btn_size, s).clicked() {
                    self.audio.play_sfx("ui_click", 0.05);
                    match self.save.save_json(SaveData::default_path()) {
                        Ok(()) => {
                            self.save_feedback = Some((
                                "Saved! (voidfall_save.json)".to_string(),
                                Instant::now(),
                            ));
                        }
                        Err(_) => {
                            self.save_feedback =
                                Some(("Save failed!".to_string(), Instant::now()));
                        }
                    }
                }

                let load_label = self
                    .load_feedback
                    .as_ref()
                    .map(|(lbl, _)| lbl.as_str())
                    .unwrap_or("Load Data (.json)");
                if arcane_button(ui, load_label, btn_size, s).clicked() {
                    self.audio.play_sfx("ui_click", 0.05);
                    let path = SaveData::default_path();
                    if !path.is_file() {
                        self.load_feedback =
                            Some(("No .json found!".to_string(), Instant::now()));
                    } else {
                        match SaveData::load_json(&path) {
                            Ok(loaded) => {
                                self.save = loaded;
                                self.apply_audio_and_display_settings(ctx);
                                self.load_feedback = Some((
                                    "Loaded! (voidfall_save.json)".to_string(),
                                    Instant::now(),
                                ));
                            }
                            Err(_) => {
                                self.load_feedback =
                                    Some(("Invalid .json!".to_string(), Instant::now()));
                            }
                        }
                    }
                }

                if arcane_button(ui, "Quit", btn_size, s).clicked() {
                    self.audio.play_sfx("ui_click", 0.05);
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }

                let end_y = ui.cursor().min.y;
                self.menu_col_h = (end_y - start_y).max(20.0 * s);
            });
        });
    }

    fn ui_character_select(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, canvas: Rect, s: f32) {
        let margin_rect = Rect::from_min_max(
            canvas.min + Vec2::new(10.0 * s, 8.0 * s),
            canvas.max - Vec2::new(10.0 * s, 8.0 * s),
        );
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(margin_rect), |ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(6.0 * s);

            // TopBar (Back 46x18, Header, Shards right-aligned)
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0 * s;
                if arcane_button(ui, "Back", Vec2::new(46.0 * s, 18.0 * s), s).clicked() {
                    self.audio.play_sfx("ui_click", 0.05);
                    self.screen = Screen::MainMenu;
                }
                ui.colored_label(
                    COL_TEXT_PRI,
                    egui::RichText::new("PREPARE FOR THE RIFT").size(FONT_MD * s),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.colored_label(
                        COL_GOLD_BRIGHT,
                        egui::RichText::new(format!("{} SHARDS", self.save.void_shards))
                            .size(FONT_MD * s),
                    );
                });
            });

            let avail = ui.available_size();
            let sep_cols = 8.0 * s;
            let body_w = (avail.x - sep_cols).max(100.0 * s);
            let left_w = body_w * 0.60; // stretch_ratio 1.5 / 2.5
            let right_w = body_w * 0.40; // stretch_ratio 1.0 / 2.5

            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = sep_cols;

                // Left Column: Character Cards (h=74*s) + Detail Panel
                ui.allocate_ui_with_layout(
                    Vec2::new(left_w, avail.y),
                    Layout::top_down(Align::Min),
                    |ui| {
                        ui.spacing_mut().item_spacing = Vec2::splat(6.0 * s);
                        let char_ids: Vec<String> = self.data.character_order.clone();
                        let card_sep = 6.0 * s;
                        let card_w = (left_w
                            - card_sep * (char_ids.len().saturating_sub(1) as f32))
                            / char_ids.len().max(1) as f32;
                        let card_h = 74.0 * s;

                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = card_sep;
                            for cid in &char_ids {
                                let Some(cfg) = self.data.characters.get(cid) else {
                                    continue;
                                };
                                let unlocked = self.save.is_character_unlocked(cid);
                                let selected = &self.selected_char_id == cid;
                                let border = if selected {
                                    COL_GOLD_BRIGHT
                                } else {
                                    COL_BORDER
                                };
                                let fill = if selected {
                                    COL_VOID_DARK
                                } else {
                                    COL_BG_PANEL
                                };

                                let (card_rect, resp) = ui.allocate_exact_size(
                                    Vec2::new(card_w, card_h),
                                    Sense::click(),
                                );
                                let p = ui.painter();
                                p.rect_filled(
                                    card_rect.translate(Vec2::splat(1.0 * s)),
                                    4.0 * s,
                                    COL_PANEL_SHADOW,
                                );
                                p.rect_filled(card_rect, 4.0 * s, fill);
                                p.rect_stroke(
                                    card_rect,
                                    4.0 * s,
                                    Stroke::new(
                                        1.0 * s,
                                        if resp.hovered() && !selected {
                                            COL_BORDER_HI
                                        } else {
                                            border
                                        },
                                    ),
                                );

                                let portrait_sz = 28.0 * s;
                                let content_h = portrait_sz + 2.0 * s + 9.0 * s + 2.0 * s + 8.0 * s;
                                let top_y = card_rect.center().y - content_h * 0.5;
                                let sprite_path = format!(
                                    "{}_idle_0.svg",
                                    strip_res_prefix(&cfg.sprite_base)
                                );
                                if let Some(svg) = self.svg_cache.get(ctx, &sprite_path) {
                                    let icon_rect = Rect::from_center_size(
                                        Pos2::new(
                                            card_rect.center().x,
                                            top_y + portrait_sz * 0.5,
                                        ),
                                        Vec2::splat(portrait_sz),
                                    );
                                    draw_sprite(
                                        p,
                                        icon_rect,
                                        svg.texture.id(),
                                        Color32::WHITE,
                                        0.0,
                                        false,
                                    );
                                }

                                let short_name = cfg.name.split(',').next().unwrap_or(&cfg.name);
                                draw_shadowed_text(
                                    p,
                                    Pos2::new(
                                        card_rect.center().x,
                                        top_y + portrait_sz + 6.5 * s,
                                    ),
                                    Align2::CENTER_CENTER,
                                    short_name,
                                    FontId::proportional(FONT_SM * s),
                                    COL_TEXT_PRI,
                                    s,
                                );

                                let (status_txt, status_col) = if unlocked {
                                    (cfg.title.clone(), COL_TEXT_MUT)
                                } else {
                                    (format!("LOCKED ({})", cfg.unlock_cost), COL_GOLD_BRIGHT)
                                };
                                draw_shadowed_text(
                                    p,
                                    Pos2::new(
                                        card_rect.center().x,
                                        top_y + portrait_sz + 16.5 * s,
                                    ),
                                    Align2::CENTER_CENTER,
                                    &status_txt,
                                    FontId::proportional(FONT_XS * s),
                                    status_col,
                                    s,
                                );

                                if resp.clicked() {
                                    if &self.selected_char_id != cid {
                                        self.audio.play_sfx("ui_click", 0.05);
                                    }
                                    self.selected_char_id = cid.clone();
                                }
                            }
                        });

                        // Selected character detail panel filling remaining height
                        let detail_h = (avail.y - card_h - 6.0 * s).max(60.0 * s);
                        if let Some(cfg) = self.data.characters.get(&self.selected_char_id).cloned()
                        {
                            let unlocked = self.save.is_character_unlocked(&cfg.id);
                            arcane_frame(s).show(ui, |ui| {
                                let inner_w = (left_w - 12.0 * s).max(40.0);
                                let inner_h = (detail_h - 10.0 * s).max(40.0);
                                ui.allocate_ui_with_layout(
                                    Vec2::new(inner_w, inner_h),
                                    Layout::top_down(Align::Min),
                                    |ui| {
                                        ui.spacing_mut().item_spacing = Vec2::splat(3.0 * s);
                                        ui.horizontal(|ui| {
                                            ui.colored_label(
                                                COL_TEXT_PRI,
                                                egui::RichText::new(&cfg.name).size(FONT_MD * s),
                                            );
                                            ui.with_layout(
                                                Layout::right_to_left(Align::Center),
                                                |ui| {
                                                    ui.colored_label(
                                                        COL_VOID_GLOW,
                                                        egui::RichText::new(&cfg.title)
                                                            .size(FONT_SM * s),
                                                    );
                                                },
                                            );
                                        });

                                        ui.add(
                                            egui::Label::new(
                                                egui::RichText::new(&cfg.description)
                                                    .size(FONT_SM * s)
                                                    .color(COL_TEXT_MUT),
                                            )
                                            .wrap(),
                                        );

                                        let weapon_name = self
                                            .data
                                            .weapons
                                            .get(&cfg.starting_weapon)
                                            .map(|w| w.name.as_str())
                                            .unwrap_or(&cfg.starting_weapon);
                                        ui.add(
                                            egui::Label::new(
                                                egui::RichText::new(format!(
                                                    "Weapon: {weapon_name}\nAbility: {} ({:.1}s CD) - {}",
                                                    cfg.active_ability.name,
                                                    cfg.active_ability.cooldown,
                                                    cfg.active_ability.description
                                                ))
                                                .size(FONT_SM * s)
                                                .color(COL_TEXT_PRI),
                                            )
                                            .wrap(),
                                        );

                                        // Bottom-aligned stats + unlock button (matches size_flags_vertical = 10)
                                        ui.with_layout(
                                            Layout::bottom_up(Align::Min),
                                            |ui| {
                                                ui.spacing_mut().item_spacing.y = 3.0 * s;
                                                if !unlocked {
                                                    let can_afford =
                                                        self.save.void_shards >= cfg.unlock_cost;
                                                    let btn = ui.add_enabled(
                                                        can_afford,
                                                        egui::Button::new(
                                                            egui::RichText::new(format!(
                                                                "Unlock ({} Shards)",
                                                                cfg.unlock_cost
                                                            ))
                                                            .size(FONT_MD * s),
                                                        )
                                                        .min_size(Vec2::new(inner_w, 18.0 * s)),
                                                    );
                                                    if btn.clicked()
                                                        && self
                                                            .save
                                                            .unlock_character(&cfg.id, cfg.unlock_cost)
                                                    {
                                                        self.audio.play_sfx("ui_click", 0.05);
                                                        self.persist_save();
                                                    }
                                                }

                                                ui.add(
                                                    egui::Label::new(
                                                        egui::RichText::new(format!(
                                                            "HP: {}  |  SPD: {}  |  ARM: {}  |  MIGHT: {}%  |  CRIT: {}%",
                                                            cfg.stats.max_hp as i32,
                                                            cfg.stats.move_speed as i32,
                                                            cfg.stats.armor as i32,
                                                            (cfg.stats.might * 100.0).round() as i32,
                                                            (cfg.stats.crit_chance * 100.0).round() as i32,
                                                        ))
                                                        .size(FONT_SM * s)
                                                        .color(COL_TEXT_PRI),
                                                    )
                                                    .wrap(),
                                                );
                                            },
                                        );
                                    },
                                );
                            });
                        }
                    },
                );

                // Right Column: StagePanel + StartRunButton (h=24*s)
                ui.allocate_ui_with_layout(
                    Vec2::new(right_w, avail.y),
                    Layout::top_down(Align::Min),
                    |ui| {
                        ui.spacing_mut().item_spacing = Vec2::splat(6.0 * s);
                        let start_h = 24.0 * s;
                        let stage_panel_h = (avail.y - start_h - 6.0 * s).max(80.0 * s);

                        arcane_frame(s).show(ui, |ui| {
                            let inner_w = (right_w - 12.0 * s).max(40.0);
                            let inner_h = (stage_panel_h - 10.0 * s).max(40.0);
                            ui.allocate_ui_with_layout(
                                Vec2::new(inner_w, inner_h),
                                Layout::top_down(Align::Min),
                                |ui| {
                                    ui.spacing_mut().item_spacing = Vec2::splat(4.0 * s);
                                    ui.colored_label(
                                        COL_TEXT_PRI,
                                        egui::RichText::new("SELECT STAGE").size(FONT_MD * s),
                                    );

                                    let stage_list: Vec<StageDef> = self
                                        .data
                                        .stage_order
                                        .iter()
                                        .filter(|id| !ArenaState::is_majin_stage_id(id))
                                        .filter_map(|id| self.data.stages.get(id).cloned())
                                        .collect();

                                    let btn_h = if stage_list.len() <= 3 {
                                        22.0 * s
                                    } else {
                                        16.5 * s
                                    };
                                    let btn_sep = if stage_list.len() <= 3 {
                                        4.0 * s
                                    } else {
                                        2.5 * s
                                    };

                                    ui.vertical(|ui| {
                                        ui.spacing_mut().item_spacing.y = btn_sep;
                                        for stg in &stage_list {
                                            let unlocked = self.save.is_stage_unlocked(&stg.id);
                                            let selected = self.selected_stage_id == stg.id;
                                            let prefix = if selected { "> " } else { "  " };
                                            let label = if unlocked {
                                                format!("{prefix}{}", stg.name)
                                            } else {
                                                format!("{prefix}{} [LOCKED]", stg.name)
                                            };
                                            let fill = if selected {
                                                COL_VOID_DARK
                                            } else {
                                                COL_BG_PANEL
                                            };
                                            let border = if selected {
                                                COL_GOLD_BRIGHT
                                            } else {
                                                COL_BORDER
                                            };
                                            let text_col = if unlocked {
                                                COL_TEXT_PRI
                                            } else {
                                                COL_TEXT_MUT
                                            };
                                            let resp = left_aligned_button(
                                                ui,
                                                &label,
                                                Vec2::new(inner_w, btn_h),
                                                fill,
                                                border,
                                                text_col,
                                                FONT_SM * s,
                                                s,
                                            );
                                            if resp.clicked() {
                                                if self.selected_stage_id != stg.id {
                                                    self.audio.play_sfx("ui_click", 0.05);
                                                }
                                                self.selected_stage_id = stg.id.clone();
                                            }
                                        }
                                    });

                                    if let Some(scfg) =
                                        self.data.stages.get(&self.selected_stage_id)
                                    {
                                        let desc_text = if self.save.is_stage_unlocked(&scfg.id) {
                                            format!(
                                                "{}\nDuration: {}",
                                                scfg.description,
                                                format_time(scfg.duration_sec)
                                            )
                                        } else {
                                            format!(
                                                "{}\nUnlock: Complete the previous stage.",
                                                scfg.description
                                            )
                                        };
                                        ui.add(
                                            egui::Label::new(
                                                egui::RichText::new(desc_text)
                                                    .size(FONT_SM * s)
                                                    .color(COL_TEXT_MUT),
                                            )
                                            .wrap(),
                                        );
                                    }
                                },
                            );
                        });

                        let can_start = self.save.is_character_unlocked(&self.selected_char_id)
                            && self.save.is_stage_unlocked(&self.selected_stage_id);
                        let start_btn = ui.add_enabled(
                            can_start,
                            egui::Button::new(
                                egui::RichText::new("Start Run")
                                    .size(FONT_MD * s)
                                    .color(if can_start {
                                        COL_GOLD_BRIGHT
                                    } else {
                                        COL_TEXT_MUT
                                    }),
                            )
                            .fill(if can_start {
                                COL_VOID_MID
                            } else {
                                COL_BG_DARK
                            })
                            .stroke(Stroke::new(
                                1.0 * s,
                                if can_start {
                                    COL_GOLD_BRIGHT
                                } else {
                                    COL_BTN_DISABLED_BORDER
                                },
                            ))
                            .min_size(Vec2::new(right_w, start_h)),
                        );
                        if start_btn.clicked() && can_start {
                            self.audio.play_sfx("ui_click", 0.05);
                            let cid = self.selected_char_id.clone();
                            let sid = self.selected_stage_id.clone();
                            self.start_standard_run(&cid, &sid, false);
                        }
                    },
                );
            });
        });
    }

    fn ui_armory(&mut self, ui: &mut egui::Ui, canvas: Rect, s: f32) {
        let margin_rect = Rect::from_min_max(
            canvas.min + Vec2::new(10.0 * s, 8.0 * s),
            canvas.max - Vec2::new(10.0 * s, 8.0 * s),
        );
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(margin_rect), |ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(6.0 * s);

            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0 * s;
                if arcane_button(ui, "Back", Vec2::new(46.0 * s, 18.0 * s), s).clicked() {
                    self.audio.play_sfx("ui_click", 0.05);
                    self.screen = Screen::MainMenu;
                }
                ui.colored_label(
                    COL_TEXT_PRI,
                    egui::RichText::new("ARMORY & ARCHIVES").size(FONT_MD * s),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.colored_label(
                        COL_GOLD_BRIGHT,
                        egui::RichText::new(format!("{} SHARDS", self.save.void_shards))
                            .size(FONT_MD * s),
                    );
                });
            });

            // TabContainer: flush tab bar on top of PanelContainer (progression_menu.tscn)
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0 * s;
                    for (tab, label) in [
                        (ArmoryTab::MetaUpgrades, "Meta-Upgrades"),
                        (ArmoryTab::Stats, "Lifetime Stats"),
                        (ArmoryTab::Achievements, "Achievements"),
                    ] {
                        let active = self.armory_tab == tab;
                        let btn = egui::Button::new(
                            egui::RichText::new(label)
                                .size(FONT_MD * s)
                                .color(if active { COL_TEXT_PRI } else { COL_TEXT_MUT }),
                        )
                        .fill(if active { COL_VOID_DARK } else { COL_BG_DARK })
                        .stroke(Stroke::new(
                            1.0 * s,
                            if active { COL_BORDER_HI } else { COL_BORDER },
                        ))
                        .rounding(Rounding {
                            nw: 4.0 * s,
                            ne: 4.0 * s,
                            sw: 0.0,
                            se: 0.0,
                        })
                        .min_size(Vec2::new(72.0 * s, 16.0 * s));
                        if ui.add(btn).clicked() {
                            self.audio.play_sfx("ui_click", 0.05);
                            self.armory_tab = tab;
                        }
                    }
                });

                arcane_frame(s).show(ui, |ui| {
                    ui.set_min_size(ui.available_size());
                    egui::ScrollArea::vertical().show(ui, |ui| match self.armory_tab {
                        ArmoryTab::MetaUpgrades => {
                            ui.spacing_mut().item_spacing.y = 4.0 * s;
                            let order = self.data.meta_upgrade_order.clone();
                            for uid in order {
                                let Some(cfg) = self.data.meta_upgrades.get(&uid).cloned() else {
                                    continue;
                                };
                                let rank = self.save.get_meta_rank(&uid);
                                let cost = self.save.get_meta_cost(&uid, &self.data);
                                let is_max = rank >= cfg.max_rank;

                                dark_row_frame(COL_BORDER, s).show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 6.0 * s;
                                        ui.vertical(|ui| {
                                            ui.spacing_mut().item_spacing.y = 1.0 * s;
                                            ui.colored_label(
                                                COL_TEXT_PRI,
                                                egui::RichText::new(format!(
                                                    "{}  (Rank {rank} / {})",
                                                    cfg.name, cfg.max_rank
                                                ))
                                                .size(FONT_MD * s),
                                            );
                                            ui.colored_label(
                                                COL_TEXT_MUT,
                                                egui::RichText::new(&cfg.description)
                                                    .size(FONT_SM * s),
                                            );
                                        });
                                        ui.with_layout(
                                            Layout::right_to_left(Align::Center),
                                            |ui| {
                                                let btn_lbl = if is_max {
                                                    "MAXED".to_string()
                                                } else {
                                                    format!("Upgrade ({cost})")
                                                };
                                                let enabled =
                                                    !is_max && self.save.void_shards >= cost;
                                                let btn = ui.add_enabled(
                                                    enabled,
                                                    egui::Button::new(
                                                        egui::RichText::new(btn_lbl)
                                                            .size(FONT_MD * s),
                                                    )
                                                    .min_size(Vec2::new(92.0 * s, 20.0 * s)),
                                                );
                                                if btn.clicked()
                                                    && self
                                                        .save
                                                        .purchase_meta_upgrade(&uid, &self.data)
                                                {
                                                    self.audio.play_sfx("ui_click", 0.05);
                                                    self.persist_save();
                                                }
                                            },
                                        );
                                    });
                                });
                            }
                        }
                        ArmoryTab::Stats => {
                            egui::Frame::none()
                                .inner_margin(Margin::same(8.0 * s))
                                .show(ui, |ui| {
                                    ui.spacing_mut().item_spacing.y = 6.0 * s;
                                    let st = &self.save.stats;
                                    let rows = [
                                        ("Total Runs", format_int(st.total_runs as i64)),
                                        ("Victories", format_int(st.victories as i64)),
                                        ("Total Enemies Slain", format_int(st.total_kills as i64)),
                                        (
                                            "Total Time Survived",
                                            format_time(st.total_time_sec as f32),
                                        ),
                                        ("Best Survival Time", format_time(st.best_time_sec as f32)),
                                        ("Highest Level Reached", st.highest_level.to_string()),
                                    ];
                                    for (k, v) in rows {
                                        ui.horizontal(|ui| {
                                            ui.colored_label(
                                                COL_TEXT_MUT,
                                                egui::RichText::new(k).size(FONT_MD * s),
                                            );
                                            ui.with_layout(
                                                Layout::right_to_left(Align::Center),
                                                |ui| {
                                                    ui.colored_label(
                                                        COL_TEXT_PRI,
                                                        egui::RichText::new(v).size(FONT_MD * s),
                                                    );
                                                },
                                            );
                                        });
                                    }
                                });
                        }
                        ArmoryTab::Achievements => {
                            ui.spacing_mut().item_spacing.y = 4.0 * s;
                            for aid in &self.data.achievement_order {
                                let Some(cfg) = self.data.achievements.get(aid) else {
                                    continue;
                                };
                                let unlocked = self.save.achievements.iter().any(|a| a == aid);
                                let border = if unlocked {
                                    COL_GOLD_BRIGHT
                                } else {
                                    COL_BORDER
                                };
                                dark_row_frame(border, s).show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 6.0 * s;
                                        ui.vertical(|ui| {
                                            ui.spacing_mut().item_spacing.y = 1.0 * s;
                                            ui.colored_label(
                                                if unlocked {
                                                    COL_GOLD_BRIGHT
                                                } else {
                                                    COL_TEXT_PRI
                                                },
                                                egui::RichText::new(&cfg.name).size(FONT_MD * s),
                                            );
                                            ui.colored_label(
                                                COL_TEXT_MUT,
                                                egui::RichText::new(&cfg.description)
                                                    .size(FONT_SM * s),
                                            );
                                        });
                                        ui.with_layout(
                                            Layout::right_to_left(Align::Center),
                                            |ui| {
                                                let (txt, col) = if unlocked {
                                                    ("UNLOCKED".to_string(), COL_TOXIC_BRIGHT)
                                                } else {
                                                    (
                                                        format!("+{} Shards", cfg.reward_shards),
                                                        COL_TEXT_MUT,
                                                    )
                                                };
                                                ui.colored_label(
                                                    col,
                                                    egui::RichText::new(txt).size(FONT_SM * s),
                                                );
                                            },
                                        );
                                    });
                                });
                            }
                        }
                    });
                });
            });
        });
    }

    fn ui_settings_screen(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, canvas: Rect, s: f32) {
        ui.painter().rect_filled(
            canvas,
            0.0,
            Color32::from_rgba_unmultiplied(15, 12, 26, 240),
        );
        self.render_settings_panel(ctx, ui, canvas, s, false);
    }

    fn render_settings_panel(
        &mut self,
        ctx: &egui::Context,
        ui: &mut egui::Ui,
        bounds: Rect,
        s: f32,
        is_overlay: bool,
    ) {
        let mut close_requested = false;
        let mut launch_sound_test = false;
        let mut dirty = false;

        let panel_w = 270.0 * s;
        let top_pad = ((bounds.height() - self.settings_panel_h) * 0.5).max(8.0 * s);
        let panel_area = Rect::from_min_max(
            Pos2::new(bounds.center().x - panel_w * 0.5, bounds.min.y + top_pad),
            Pos2::new(bounds.center().x + panel_w * 0.5, bounds.max.y),
        );

        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(panel_area), |ui| {
            let start_y = ui.cursor().min.y;
            arcane_frame(s).show(ui, |ui| {
                ui.set_min_width(panel_w - 12.0 * s);
                ui.set_max_width(panel_w - 12.0 * s);
                ui.spacing_mut().item_spacing = Vec2::splat(6.0 * s);
                let inner_w = (panel_w - 12.0 * s).max(100.0);

                ui.vertical_centered(|ui| {
                    ui.colored_label(
                        COL_TEXT_PRI,
                        egui::RichText::new("SETTINGS").size(FONT_LG * s),
                    );
                });

                let label_w = 80.0 * s;
                let val_w = 30.0 * s;
                let slider_w = (inner_w - label_w - val_w - 12.0 * s).max(40.0);

                // Master Volume
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0 * s;
                    ui.add_sized(
                        Vec2::new(label_w, 12.0 * s),
                        egui::Label::new(egui::RichText::new("Master Volume").size(FONT_MD * s)),
                    );
                    ui.spacing_mut().slider_width = slider_w;
                    if ui
                        .add(
                            egui::Slider::new(&mut self.save.settings.master_volume, 0.0..=1.0)
                                .step_by(0.05)
                                .show_value(false),
                        )
                        .changed()
                    {
                        dirty = true;
                    }
                    ui.add_sized(
                        Vec2::new(val_w, 12.0 * s),
                        egui::Label::new(
                            egui::RichText::new(format!(
                                "{}%",
                                (self.save.settings.master_volume * 100.0).round() as i32
                            ))
                            .size(FONT_MD * s),
                        ),
                    );
                });

                // Music Volume
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0 * s;
                    ui.add_sized(
                        Vec2::new(label_w, 12.0 * s),
                        egui::Label::new(egui::RichText::new("Music Volume").size(FONT_MD * s)),
                    );
                    ui.spacing_mut().slider_width = slider_w;
                    if ui
                        .add(
                            egui::Slider::new(&mut self.save.settings.music_volume, 0.0..=1.0)
                                .step_by(0.05)
                                .show_value(false),
                        )
                        .changed()
                    {
                        dirty = true;
                    }
                    ui.add_sized(
                        Vec2::new(val_w, 12.0 * s),
                        egui::Label::new(
                            egui::RichText::new(format!(
                                "{}%",
                                (self.save.settings.music_volume * 100.0).round() as i32
                            ))
                            .size(FONT_MD * s),
                        ),
                    );
                });

                // SFX Volume
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0 * s;
                    ui.add_sized(
                        Vec2::new(label_w, 12.0 * s),
                        egui::Label::new(egui::RichText::new("SFX Volume").size(FONT_MD * s)),
                    );
                    ui.spacing_mut().slider_width = slider_w;
                    if ui
                        .add(
                            egui::Slider::new(&mut self.save.settings.sfx_volume, 0.0..=1.0)
                                .step_by(0.05)
                                .show_value(false),
                        )
                        .changed()
                    {
                        dirty = true;
                    }
                    ui.add_sized(
                        Vec2::new(val_w, 12.0 * s),
                        egui::Label::new(
                            egui::RichText::new(format!(
                                "{}%",
                                (self.save.settings.sfx_volume * 100.0).round() as i32
                            ))
                            .size(FONT_MD * s),
                        ),
                    );
                });

                if ui
                    .checkbox(
                        &mut self.save.settings.fullscreen,
                        egui::RichText::new("Fullscreen").size(FONT_MD * s),
                    )
                    .changed()
                {
                    self.audio.play_sfx("ui_click", 0.05);
                    dirty = true;
                }
                if ui
                    .checkbox(
                        &mut self.save.settings.screen_shake,
                        egui::RichText::new("Screen Shake").size(FONT_MD * s),
                    )
                    .changed()
                {
                    self.audio.play_sfx("ui_click", 0.05);
                    dirty = true;
                }
                if ui
                    .checkbox(
                        &mut self.save.settings.damage_numbers,
                        egui::RichText::new("Damage Numbers").size(FONT_MD * s),
                    )
                    .changed()
                {
                    self.audio.play_sfx("ui_click", 0.05);
                    dirty = true;
                }

                ui.vertical_centered(|ui| {
                    if arcane_button(ui, "Back", Vec2::new(100.0 * s, 20.0 * s), s).clicked() {
                        self.audio.play_sfx("ui_click", 0.05);
                        close_requested = true;
                    }
                });

                // Sound Test row (matches settings_menu.gd appending after BackButton)
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0 * s;
                    ui.label(egui::RichText::new("Sound Test:").size(FONT_MD * s));
                    let te = ui.add(
                        egui::TextEdit::singleline(&mut self.sound_test_code)
                            .font(FontId::proportional(FONT_MD * s))
                            .hint_text("Code...")
                            .desired_width(90.0 * s),
                    );
                    if te.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                        launch_sound_test = true;
                    }
                    if arcane_button(ui, "Play", Vec2::new(40.0 * s, 18.0 * s), s).clicked() {
                        launch_sound_test = true;
                    }
                    if !self.sound_test_status.is_empty() {
                        let status_col = if self.sound_test_status == "OK" {
                            COL_TOXIC_BRIGHT
                        } else {
                            COL_CRIMSON_GLOW
                        };
                        ui.colored_label(
                            status_col,
                            egui::RichText::new(&self.sound_test_status).size(FONT_SM * s),
                        );
                    }
                });
            });
            let end_y = ui.cursor().min.y;
            self.settings_panel_h = (end_y - start_y).max(20.0 * s);
        });

        if dirty {
            self.apply_audio_and_display_settings(ctx);
        }
        if launch_sound_test {
            self.submit_sound_test();
        }
        if close_requested {
            self.persist_save();
            if is_overlay {
                self.pause_settings_open = false;
            } else {
                self.screen = Screen::MainMenu;
            }
        }
    }

    fn ui_results(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, canvas: Rect, s: f32) {
        let Some(summary) = self.arena.as_ref().and_then(|a| a.last_summary.clone()) else {
            self.screen = Screen::MainMenu;
            return;
        };

        let is_majin_loss =
            ArenaState::is_majin_stage_id(&summary.stage_id) && !summary.victory;
        let char_name = self
            .data
            .characters
            .get(&summary.character_id)
            .map(|c| c.name.as_str())
            .unwrap_or(&summary.character_id);
        let stage_name = self
            .data
            .stages
            .get(&summary.stage_id)
            .map(|st| st.name.as_str())
            .unwrap_or(&summary.stage_id);
        let context_line = format!("{char_name}  •  {stage_name}");

        let panel_w = 240.0 * s;
        let top_pad = ((canvas.height() - self.results_panel_h) * 0.5).max(8.0 * s);
        let panel_area = Rect::from_min_max(
            Pos2::new(canvas.center().x - panel_w * 0.5, canvas.min.y + top_pad),
            Pos2::new(canvas.center().x + panel_w * 0.5, canvas.max.y),
        );

        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(panel_area), |ui| {
            let start_y = ui.cursor().min.y;
            glass_frame(
                Color32::from_rgba_unmultiplied(26, 20, 46, 166),
                Color32::from_rgba_unmultiplied(242, 196, 64, 140),
                8.0,
                s,
            )
            .inner_margin(Margin::symmetric(10.0 * s, 8.0 * s))
            .show(ui, |ui| {
                let inner_w = (panel_w - 20.0 * s).max(80.0);
                ui.set_min_width(inner_w);
                ui.set_max_width(inner_w);
                ui.spacing_mut().item_spacing = Vec2::splat(6.0 * s);

                ui.vertical_centered(|ui| {
                    let (banner, col) = if summary.victory {
                        ("VICTORY", COL_GOLD_BRIGHT)
                    } else {
                        ("DEFEAT", COL_CRIMSON_BRIGHT)
                    };
                    ui.colored_label(col, egui::RichText::new(banner).size(FONT_TITLE * s));
                    ui.colored_label(
                        COL_TEXT_MUT,
                        egui::RichText::new(&context_line).size(FONT_SM * s),
                    );
                });

                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 3.0 * s;
                    let rows = [
                        ("Time Survived", format_time(summary.elapsed), COL_TEXT_PRI),
                        ("Enemies Slain", format_int(summary.kills as i64), COL_TEXT_PRI),
                        ("Level Reached", summary.level.to_string(), COL_TEXT_PRI),
                        (
                            "Damage Dealt",
                            format_int(summary.damage_dealt.round() as i64),
                            COL_TEXT_PRI,
                        ),
                        (
                            "Void Shards Earned",
                            format!("+{}", format_int(summary.shards_earned)),
                            COL_GOLD_BRIGHT,
                        ),
                    ];
                    for (k, v, val_col) in rows {
                        ui.horizontal(|ui| {
                            ui.colored_label(
                                COL_TEXT_MUT,
                                egui::RichText::new(k).size(FONT_SM * s),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.colored_label(
                                    val_col,
                                    egui::RichText::new(v).size(FONT_SM * s),
                                );
                            });
                        });
                    }
                });

                let btn_w = 96.0 * s;
                let btn_h = 20.0 * s;
                let btn_sep = 8.0 * s;
                let row_w = if is_majin_loss {
                    btn_w
                } else {
                    btn_w * 2.0 + btn_sep
                };
                let left_pad = ((inner_w - row_w) * 0.5).max(0.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    ui.add_space(left_pad);
                    if arcane_button(ui, "Retry", Vec2::new(btn_w, btn_h), s).clicked() {
                        self.audio.play_sfx("ui_click", 0.05);
                        let cid = summary.character_id.clone();
                        let sid = summary.stage_id.clone();
                        self.retry_last_run(&cid, &sid);
                    }
                    if !is_majin_loss {
                        ui.add_space(btn_sep);
                        if arcane_button(ui, "Main Menu", Vec2::new(btn_w, btn_h), s).clicked() {
                            self.audio.play_sfx("ui_click", 0.05);
                            if summary.stage_id == "the_kingdom" && summary.victory {
                                self.kingdom_teaser_timer = Some(0.0);
                            } else {
                                self.go_to_main_menu();
                            }
                        }
                    }
                });
            });
            let end_y = ui.cursor().min.y;
            self.results_panel_h = (end_y - start_y).max(20.0 * s);
        });

        let _ = ctx;
    }

    fn ui_kingdom_teaser_overlay(&mut self, ctx: &egui::Context, s: f32) {
        let t = self.kingdom_teaser_timer.unwrap_or(0.0);
        let alpha_f = (t / 0.45).clamp(0.0, 1.0) * 0.96;
        let bg_alpha = (alpha_f * 255.0).round() as u8;

        egui::Area::new(egui::Id::new("kingdom_teaser_overlay"))
            .order(egui::Order::Foreground)
            .fixed_pos(Pos2::ZERO)
            .show(ctx, |ui| {
                let rect = ctx.screen_rect();
                let p = ui.painter();
                p.rect_filled(
                    rect,
                    0.0,
                    Color32::from_rgba_unmultiplied(5, 5, 18, bg_alpha),
                );
                let center = rect.center();
                let offsets = [
                    Vec2::new(-4.0 * s, -3.0 * s),
                    Vec2::new(4.0 * s, 3.0 * s),
                    Vec2::new(-3.0 * s, 4.0 * s),
                    Vec2::new(3.0 * s, -4.0 * s),
                    Vec2::ZERO,
                ];
                for off in offsets {
                    let is_center = off == Vec2::ZERO;
                    let a = ((if is_center { 0.32 } else { 0.14 }) * alpha_f * 255.0) as u8;
                    p.text(
                        center + off,
                        Align2::CENTER_CENTER,
                        "∞",
                        FontId::proportional(140.0 * s),
                        Color32::from_rgba_unmultiplied(145, 135, 232, a),
                    );
                }
            });
    }
}

// ============================================================================
// Gameplay Canvas (60 FPS egui::Painter), HUD, Modals & Full-Screen Banned
// ============================================================================

impl VoidFallApp {
    fn ui_gameplay(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, s: f32) {
        let viewport = ui.max_rect();
        let zoom = s.max(1.0);

        // Extract immutable world render info by cloning/borrowing cleanly
        self.render_arena_world(ctx, ui.painter(), viewport, zoom);
        self.render_hud_overlay(ctx, ui, viewport, s);

        // Endless Act ∞ splash card overlay
        if let Some(t) = self.endless_intro_timer {
            self.render_endless_intro_overlay(ctx, viewport, t, s);
        }

        // Level-up upgrade modal
        let awaiting_upgrade = self
            .arena
            .as_ref()
            .is_some_and(|a| a.is_run_active && a.is_awaiting_upgrade() && !a.player_banned);
        if awaiting_upgrade {
            self.render_upgrade_modal(ctx, s);
        } else if self.paused {
            self.render_pause_menu(ctx, s);
        }

        // Full-Screen Banned overlay overrides everything (inputs locked except QUIT GAME)
        if self.arena.as_ref().is_some_and(|a| a.player_banned) {
            self.render_player_banned_screen(ctx, s);
        }
    }

    fn render_arena_world(
        &mut self,
        ctx: &egui::Context,
        painter: &egui::Painter,
        viewport: Rect,
        zoom: f32,
    ) {
        let Some(arena) = &self.arena else {
            return;
        };

        let mut rng = rand::thread_rng();
        let shake_off = if self.shake_timer > 0.0 && self.save.settings.screen_shake {
            Vec2::new(
                rng.gen_range(-self.shake_intensity..=self.shake_intensity),
                rng.gen_range(-self.shake_intensity..=self.shake_intensity),
            )
        } else {
            Vec2::ZERO
        };

        let cam_x = arena.player.x + shake_off.x;
        let cam_y = arena.player.y + shake_off.y;
        let vp_center = viewport.center();

        let to_screen = |wx: f32, wy: f32| -> Pos2 {
            Pos2::new(
                vp_center.x + (wx - cam_x) * zoom,
                vp_center.y + (wy - cam_y) * zoom,
            )
        };
        let half_vis_w = viewport.width() / (2.0 * zoom) + 64.0;
        let half_vis_h = viewport.height() / (2.0 * zoom) + 64.0;
        let is_visible = |wx: f32, wy: f32, pad: f32| -> bool {
            (wx - cam_x).abs() <= half_vis_w + pad && (wy - cam_y).abs() <= half_vis_h + pad
        };

        let stage_cfg = self.data.stages.get(&arena.stage_id);
        let ground_path = stage_cfg
            .map(|s| strip_res_prefix(&s.ground_tile))
            .filter(|s| !s.is_empty())
            .unwrap_or("assets/svg/environment/forest_ground.svg");
        let obs_path = stage_cfg
            .map(|s| strip_res_prefix(&s.obstacle_sprite))
            .filter(|s| !s.is_empty())
            .unwrap_or("assets/svg/environment/forest_tree.svg");
        let haz_path = stage_cfg
            .map(|s| strip_res_prefix(&s.hazard_sprite))
            .filter(|s| !s.is_empty())
            .unwrap_or("assets/svg/environment/void_bramble.svg");

        // 1. Tiled Arena Ground (0..1600 x 0..1600)
        let world_tl = to_screen(0.0, 0.0);
        let world_br = to_screen(ARENA_WIDTH, ARENA_HEIGHT);
        let world_screen_rect = Rect::from_min_max(world_tl, world_br);
        let vis_world_rect = world_screen_rect.intersect(viewport);
        if vis_world_rect.is_positive() {
            if let Some(gt) = self.svg_cache.get_tiled(ctx, ground_path) {
                let wx0 = ((vis_world_rect.min.x - world_tl.x) / zoom).max(0.0);
                let wy0 = ((vis_world_rect.min.y - world_tl.y) / zoom).max(0.0);
                let wx1 = ((vis_world_rect.max.x - world_tl.x) / zoom).min(ARENA_WIDTH);
                let wy1 = ((vis_world_rect.max.y - world_tl.y) / zoom).min(ARENA_HEIGHT);
                let uv = Rect::from_min_max(
                    Pos2::new(wx0 / TILE_SIZE, wy0 / TILE_SIZE),
                    Pos2::new(wx1 / TILE_SIZE, wy1 / TILE_SIZE),
                );
                painter.image(gt.texture.id(), vis_world_rect, uv, Color32::WHITE);
            } else {
                painter.rect_filled(vis_world_rect, 0.0, Color32::from_rgb(24, 34, 28));
            }
        }

        // Subtle tile variation decorations (snapped to tile grid so tiles align seamlessly)
        if let Some(gt) = self.svg_cache.get(ctx, ground_path) {
            let dec_sz = Vec2::splat(TILE_SIZE * zoom);
            for (idx, dec) in arena.layout.decorations.iter().enumerate() {
                let snapped_x = (dec.x / TILE_SIZE).floor() * TILE_SIZE + TILE_SIZE * 0.5;
                let snapped_y = (dec.y / TILE_SIZE).floor() * TILE_SIZE + TILE_SIZE * 0.5;
                if !is_visible(snapped_x, snapped_y, 24.0) {
                    continue;
                }
                let r = Rect::from_center_size(to_screen(snapped_x, snapped_y), dec_sz);
                let rot = ((idx % 4) as f32) * std::f32::consts::FRAC_PI_2;
                draw_sprite(
                    painter,
                    r,
                    gt.texture.id(),
                    Color32::from_rgba_unmultiplied(235, 235, 245, 90),
                    rot,
                    idx % 2 == 0,
                );
            }
        }

        // Arena Boundary Border
        if world_screen_rect.intersects(viewport) {
            painter.rect_stroke(
                world_screen_rect,
                0.0,
                Stroke::new(3.0 * zoom, COL_BORDER_HI),
            );
        }

        // 2. Hazards (16x16)
        let haz_tex = self.svg_cache.get_or_fallback(
            ctx,
            haz_path,
            COL_BORDER_HI,
            Vec2::splat(16.0),
        );
        for haz in &arena.layout.hazards {
            if !is_visible(haz.x, haz.y, 24.0) {
                continue;
            }
            let r = Rect::from_center_size(
                to_screen(haz.x, haz.y),
                haz_tex.logical_size * zoom,
            );
            draw_sprite(painter, r, haz_tex.texture.id(), Color32::WHITE, 0.0, false);
        }

        // 3. AoE Zones (Plague pools)
        let plague_tex = self.svg_cache.get(ctx, "assets/svg/effects/plague_pool.svg");
        for z in &arena.aoe_zones {
            if !is_visible(z.x, z.y, z.radius + 16.0) {
                continue;
            }
            let center = to_screen(z.x, z.y);
            let sr = z.radius * zoom;
            if let Some(pt) = &plague_tex {
                let alpha = if z.evolved { 184 } else { 148 };
                let r = Rect::from_center_size(center, Vec2::splat(sr * 2.0));
                draw_sprite(
                    painter,
                    r,
                    pt.texture.id(),
                    Color32::from_rgba_unmultiplied(255, 255, 255, alpha),
                    0.0,
                    false,
                );
            } else {
                let col = if z.evolved {
                    Color32::from_rgba_unmultiplied(183, 247, 156, 70)
                } else {
                    Color32::from_rgba_unmultiplied(100, 223, 107, 60)
                };
                painter.circle_filled(center, sr, col);
            }
        }

        // 4. Obstacles (32x32)
        let obs_tex = self.svg_cache.get_or_fallback(
            ctx,
            obs_path,
            Color32::from_rgb(55, 70, 62),
            Vec2::splat(32.0),
        );
        for obs in &arena.layout.obstacles {
            if !is_visible(obs.x, obs.y, 32.0) {
                continue;
            }
            let r = Rect::from_center_size(
                to_screen(obs.x, obs.y),
                obs_tex.logical_size * zoom,
            );
            draw_sprite(painter, r, obs_tex.texture.id(), Color32::WHITE, 0.0, false);
        }

        // 5. Pickups
        for p in &arena.pickups {
            if !is_visible(p.x, p.y, 20.0) {
                continue;
            }
            let (path, fallback) = pickup_asset_and_color(p.kind);
            let cached = self
                .svg_cache
                .get_or_fallback(ctx, path, fallback, Vec2::splat(10.0));
            let center = to_screen(p.x, p.y);
            if p.kind == PickupKind::BanGem {
                let pulse = 1.0 + 0.16 * (arena.run_elapsed * 8.0).sin();
                painter.circle_stroke(
                    center,
                    11.0 * zoom * pulse,
                    Stroke::new(1.5 * zoom, COL_CRIMSON_BRIGHT),
                );
            }
            let r = Rect::from_center_size(center, cached.logical_size * zoom);
            draw_sprite(painter, r, cached.texture.id(), Color32::WHITE, 0.0, false);
        }

        // 6. Summoned Void Turrets
        let turret_tex = self.svg_cache.get_or_fallback(
            ctx,
            "assets/svg/projectiles/void_turret_proj.svg",
            COL_BORDER_HI,
            Vec2::splat(14.0),
        );
        for t in &arena.turrets {
            if !is_visible(t.x, t.y, 20.0) {
                continue;
            }
            let r = Rect::from_center_size(
                to_screen(t.x, t.y),
                turret_tex.logical_size * zoom,
            );
            draw_sprite(painter, r, turret_tex.texture.id(), Color32::WHITE, 0.0, false);
        }

        // 7. Boss Telegraphs, Majin Clones, Afterimages, Allies & Bosses
        for b in &arena.bosses {
            if b.is_dead {
                continue;
            }
            // Telegraphs
            if let Some(tel) = &b.telegraph {
                draw_boss_telegraph(painter, b, tel, &to_screen, zoom);
            }

            // Majin Afterimages
            for ai in &b.majin_afterimages {
                let prog = 1.0 - (ai.timer / ai.max_timer.max(0.01)).clamp(0.0, 1.0);
                let center = to_screen(ai.x, ai.y);
                let (fill_c, ring_c) = if b.boss_id == "origin_x_majin" {
                    (
                        Color32::from_rgba_unmultiplied(61, 166, 255, ((0.14 + prog * 0.18) * 255.0) as u8),
                        Color32::from_rgba_unmultiplied(115, 230, 255, 230),
                    )
                } else {
                    (
                        Color32::from_rgba_unmultiplied(140, 107, 255, ((0.14 + prog * 0.18) * 255.0) as u8),
                        Color32::from_rgba_unmultiplied(178, 140, 255, 217),
                    )
                };
                painter.circle_filled(center, 56.0 * prog * zoom, fill_c);
                painter.circle_stroke(center, 56.0 * zoom, Stroke::new(1.8 * zoom, ring_c));
                if let Some(tex) = self.svg_cache.get(ctx, &ai.sprite_path) {
                    let pulse = 1.0 + prog * 0.28;
                    let draw_sz = boss_sprite_draw_size(&b.boss_id, tex.logical_size) * pulse * zoom;
                    let tint = if b.boss_id == "origin_x_majin" {
                        Color32::from_rgba_unmultiplied(
                            ((0.55 + prog * 0.45) * 255.0) as u8,
                            ((0.82 + prog * 0.18) * 255.0) as u8,
                            255,
                            224,
                        )
                    } else {
                        Color32::from_rgba_unmultiplied(
                            ((0.55 + prog * 0.40) * 255.0) as u8,
                            ((0.42 + prog * 0.35) * 255.0) as u8,
                            255,
                            217,
                        )
                    };
                    draw_sprite(
                        painter,
                        Rect::from_center_size(center, draw_sz),
                        tex.texture.id(),
                        tint,
                        0.0,
                        ai.flip_h,
                    );
                }
            }

            // Majin Clones
            for clone in &b.majin_clones {
                if !is_visible(clone.x, clone.y, 48.0) {
                    continue;
                }
                if let Some(tex) = self.svg_cache.get(ctx, &clone.sprite_path) {
                    let a = ((0.55 + 0.25 * (clone.life * 14.0).sin().abs()) * 255.0) as u8;
                    let tint = if b.boss_id == "origin_x_majin" {
                        Color32::from_rgba_unmultiplied(217, 242, 255, a)
                    } else {
                        Color32::from_rgba_unmultiplied(166, 133, 255, a)
                    };
                    let sz = boss_sprite_draw_size(&b.boss_id, tex.logical_size) * 0.92 * zoom;
                    draw_sprite(
                        painter,
                        Rect::from_center_size(to_screen(clone.x, clone.y), sz),
                        tex.texture.id(),
                        tint,
                        0.0,
                        clone.flip_h,
                    );
                }
            }

            // H4ck3r Allies (The Prince & The King)
            for ally in [&b.ally_prince, &b.ally_king].into_iter().flatten() {
                let path = if ally.id == "the_king" {
                    "assets/svg/bosses/the_king_idle_0.svg"
                } else {
                    "assets/svg/bosses/the_prince_idle_0.svg"
                };
                let tex = self.svg_cache.get_or_fallback(
                    ctx,
                    path,
                    COL_GOLD_BRIGHT,
                    Vec2::splat(48.0),
                );
                let tint = if ally.hit_flash_timer > 0.0 {
                    Color32::from_rgb(255, 90, 90)
                } else {
                    Color32::WHITE
                };
                draw_sprite(
                    painter,
                    Rect::from_center_size(
                        to_screen(ally.x, ally.y),
                        tex.logical_size * zoom,
                    ),
                    tex.texture.id(),
                    tint,
                    0.0,
                    ally.flip_h,
                );
            }

            // H4ck3r orbiting code aura
            if b.boss_id == "h4ck3r" {
                let syms = [
                    "assets/svg/effects/hack_sym_01.svg",
                    "assets/svg/effects/hack_sym_code.svg",
                    "assets/svg/effects/hack_sym_skull.svg",
                ];
                for i in 0..6 {
                    let ang = b.hacker_aura_angle + (std::f32::consts::TAU / 6.0) * (i as f32);
                    let sx = b.x + ang.cos() * 34.0;
                    let sy = b.y + ang.sin() * 34.0;
                    if let Some(st) = self.svg_cache.get(ctx, syms[i % syms.len()]) {
                        draw_sprite(
                            painter,
                            Rect::from_center_size(
                                to_screen(sx, sy),
                                st.logical_size * 0.85 * zoom,
                            ),
                            st.texture.id(),
                            Color32::from_rgba_unmultiplied(255, 255, 255, 217),
                            0.0,
                            false,
                        );
                    }
                }
            }

            // Origin X Majin spinning aura
            if b.boss_id == "origin_x_majin" && b.origin_aura_active {
                if let Some(at) = self
                    .svg_cache
                    .get(ctx, "assets/svg/effects/majin_origin_aura.svg")
                {
                    let pulse = 1.0 + 0.08 * (arena.run_elapsed * 8.0).sin();
                    let sz = at.logical_size * 0.72 * pulse * zoom;
                    draw_sprite(
                        painter,
                        Rect::from_center_size(to_screen(b.x, b.y), sz),
                        at.texture.id(),
                        Color32::from_rgba_unmultiplied(255, 255, 255, 224),
                        b.origin_aura_angle,
                        false,
                    );
                }
            }
        }

        // 8. Enemies
        for e in &arena.enemies {
            if !is_visible(e.x, e.y, 32.0) {
                continue;
            }
            let frame_path = if e.archetype_id == "mini_majin" {
                let f = e.anim_frame % 5;
                if f == 0 {
                    format!("{}_idle_0.svg", e.sprite_base)
                } else {
                    format!("{}_walk_{}.svg", e.sprite_base, f - 1)
                }
            } else if e.anim_frame == 0 {
                format!("{}_idle_0.svg", e.sprite_base)
            } else {
                let walk_idx = (e.anim_frame.saturating_sub(1)) % 8;
                format!("{}_walk_{}.svg", e.sprite_base, walk_idx)
            };
            let tex = self
                .svg_cache
                .get(ctx, &frame_path)
                .or_else(|| {
                    self.svg_cache
                        .get(ctx, &format!("{}_idle_0.svg", e.sprite_base))
                })
                .or_else(|| self.svg_cache.get(ctx, &format!("{}.svg", e.sprite_base)))
                .unwrap_or_else(|| {
                    self.svg_cache.get_or_fallback(
                        ctx,
                        "",
                        COL_BORDER_HI,
                        Vec2::splat(e.radius * 2.0),
                    )
                });
            let tint = if e.hit_flash_timer > 0.0 {
                Color32::from_rgb(255, 115, 115)
            } else if e.stun_timer > 0.0 {
                Color32::from_rgb(255, 230, 102)
            } else if e.slow_timer > 0.0 {
                Color32::from_rgb(140, 217, 255)
            } else {
                Color32::WHITE
            };
            let draw_sz = if e.archetype_id == "mini_majin" && tex.logical_size.x >= 96.0 {
                tex.logical_size * 0.25
            } else {
                tex.logical_size
            };
            draw_sprite(
                painter,
                Rect::from_center_size(to_screen(e.x, e.y), draw_sz * zoom),
                tex.texture.id(),
                tint,
                0.0,
                e.facing_x < 0.0,
            );
        }

        // 9. Boss Sprites (on top of enemies)
        for b in &arena.bosses {
            if b.is_dead || !is_visible(b.x, b.y, 72.0) {
                continue;
            }
            let boss_path = if b.spin_rotation != 0.0 {
                if b.boss_id == "origin_x_majin" {
                    "assets/svg/enemies/majin_origin_x_roll.svg".to_string()
                } else {
                    "assets/svg/enemies/majin_sonic_roll.svg".to_string()
                }
            } else if b.is_majin_boss() {
                let f = b.anim_frame % 5;
                if f == 0 {
                    format!("{}_idle_0.svg", b.sprite_base)
                } else {
                    format!("{}_walk_{}.svg", b.sprite_base, f - 1)
                }
            } else {
                let f = b.anim_frame % 10;
                if f == 0 {
                    format!("{}_idle_0.svg", b.sprite_base)
                } else if f <= 8 {
                    format!("{}_walk_{}.svg", b.sprite_base, f - 1)
                } else {
                    format!("{}_attack_0.svg", b.sprite_base)
                }
            };

            let tex = self
                .svg_cache
                .get(ctx, &boss_path)
                .or_else(|| {
                    self.svg_cache
                        .get(ctx, &format!("{}_idle_0.svg", b.sprite_base))
                })
                .or_else(|| self.svg_cache.get(ctx, &format!("{}.svg", b.sprite_base)))
                .unwrap_or_else(|| {
                    self.svg_cache.get_or_fallback(
                        ctx,
                        "",
                        COL_CRIMSON_BRIGHT,
                        Vec2::splat(48.0),
                    )
                });

            let base_sz = boss_sprite_draw_size(&b.boss_id, tex.logical_size);
            let phase_scale = if b.is_majin_boss() {
                if b.boss_id == "origin_x_majin" {
                    1.12
                } else {
                    1.0
                }
            } else if b.phase >= 3 {
                1.24
            } else if b.phase == 2 {
                1.18
            } else {
                1.0
            };

            let tint = if b.hit_flash_timer > 0.0 {
                Color32::from_rgb(255, 102, 102)
            } else if b.is_majin_boss() {
                Color32::WHITE
            } else if b.phase >= 3 {
                Color32::from_rgb(255, 80, 100)
            } else if b.phase == 2 {
                Color32::from_rgb(255, 175, 175)
            } else {
                Color32::WHITE
            };

            let pos = to_screen(b.x + b.sprite_offset_x, b.y + b.sprite_offset_y);
            draw_sprite(
                painter,
                Rect::from_center_size(pos, base_sz * phase_scale * zoom),
                tex.texture.id(),
                tint,
                b.spin_rotation,
                b.flip_h,
            );

            if b.block_timer > 0.0 {
                painter.circle_stroke(
                    to_screen(b.x, b.y),
                    (b.radius + 8.0) * zoom,
                    Stroke::new(2.5 * zoom, Color32::from_rgba_unmultiplied(250, 214, 71, 217)),
                );
            }
        }

        // 10. Player & Orbitals
        {
            let p = &arena.player;
            let sprite_base = self
                .data
                .characters
                .get(&p.character_id)
                .map(|c| strip_res_prefix(&c.sprite_base))
                .unwrap_or("assets/svg/characters/vael");
            let state_name = if p.is_moving { "walk" } else { "idle" };
            let frame_idx = if p.is_moving {
                p.anim_frame % 8
            } else {
                p.anim_frame % 2
            };
            let p_path = format!("{sprite_base}_{state_name}_{frame_idx}.svg");
            let tex = self.svg_cache.get(ctx, &p_path).unwrap_or_else(|| {
                self.svg_cache.get_or_fallback(
                    ctx,
                    &format!("{sprite_base}_idle_0.svg"),
                    COL_BORDER_HI,
                    Vec2::splat(24.0),
                )
            });
            let tint = if p.hit_flash_timer > 0.0 {
                Color32::from_rgb(255, 90, 90)
            } else if p.ward_timer > 0.0 {
                Color32::from_rgb(242, 217, 115)
            } else if p.dash_timer > 0.0 {
                Color32::from_rgba_unmultiplied(191, 115, 255, 191)
            } else {
                Color32::WHITE
            };
            draw_sprite(
                painter,
                Rect::from_center_size(to_screen(p.x, p.y), tex.logical_size * zoom),
                tex.texture.id(),
                tint,
                0.0,
                p.flip_h,
            );

            for blade in &arena.orbital_blades {
                let path = if blade.weapon_id == "abyssal_halo" {
                    "assets/svg/weapons/abyssal_halo.svg"
                } else {
                    "assets/svg/weapons/orbiting_sigils.svg"
                };
                let btex = self.svg_cache.get_or_fallback(
                    ctx,
                    path,
                    COL_ASTRAL_BRIGHT,
                    Vec2::splat(16.0),
                );
                draw_sprite(
                    painter,
                    Rect::from_center_size(
                        to_screen(blade.x, blade.y),
                        btex.logical_size * zoom,
                    ),
                    btex.texture.id(),
                    Color32::WHITE,
                    blade.rotation,
                    false,
                );
            }
        }

        // 11. Player Projectiles
        for pr in &arena.player_projectiles {
            if !is_visible(pr.x, pr.y, 16.0) {
                continue;
            }
            let (path, fallback) = player_proj_asset_and_color(&pr.weapon_id);
            let tex = self
                .svg_cache
                .get_or_fallback(ctx, path, fallback, Vec2::splat(12.0));
            let scale = if pr.is_split { 0.75 } else { 1.0 };
            let rot = pr.vy.atan2(pr.vx);
            draw_sprite(
                painter,
                Rect::from_center_size(
                    to_screen(pr.x, pr.y),
                    tex.logical_size * scale * zoom,
                ),
                tex.texture.id(),
                Color32::WHITE,
                rot,
                false,
            );
        }

        // 12. Enemy Projectiles
        for ep in &arena.enemy_projectiles {
            if !is_visible(ep.x, ep.y, 20.0) {
                continue;
            }
            let path = if ep.sprite_path.is_empty() {
                "assets/svg/projectiles/enemy_rift_proj.svg"
            } else {
                ep.sprite_path.as_str()
            };
            let tex = self.svg_cache.get_or_fallback(
                ctx,
                path,
                COL_CRIMSON_BRIGHT,
                Vec2::splat(14.0),
            );
            let rot = ep.vy.atan2(ep.vx);
            draw_sprite(
                painter,
                Rect::from_center_size(to_screen(ep.x, ep.y), tex.logical_size * zoom),
                tex.texture.id(),
                Color32::WHITE,
                rot,
                false,
            );
        }

        // 13. VFX Slashes, Chains, Rings, Sprite Bursts
        let slash_tex = self.svg_cache.get(ctx, "assets/svg/effects/void_slash.svg");
        for sl in &arena.vfx_slashes {
            let t = 1.0 - (sl.life / sl.max_life.max(0.01)).clamp(0.0, 1.0);
            let alpha = ((1.0 - t) * 255.0).round() as u8;
            let center = to_screen(sl.x, sl.y);
            if let Some(st) = &slash_tex {
                let sc = (sl.radius / 24.0).max(1.2) * (0.8 + t * 0.45);
                let tint = if sl.evolved {
                    Color32::from_rgba_unmultiplied(244, 196, 48, alpha)
                } else {
                    Color32::from_rgba_unmultiplied(255, 255, 255, alpha)
                };
                draw_sprite(
                    painter,
                    Rect::from_center_size(center, st.logical_size * sc * zoom),
                    st.texture.id(),
                    tint,
                    sl.angle,
                    false,
                );
            } else {
                painter.circle_stroke(
                    center,
                    sl.radius * zoom,
                    Stroke::new(3.0 * zoom, Color32::from_rgba_unmultiplied(157, 78, 221, alpha)),
                );
            }
        }

        for ch in &arena.vfx_chains {
            let alpha = ((ch.life / ch.max_life.max(0.01)).clamp(0.0, 1.0) * 255.0) as u8;
            let col = Color32::from_rgba_unmultiplied(ch.color[0], ch.color[1], ch.color[2], alpha);
            for win in ch.points.windows(2) {
                painter.line_segment(
                    [to_screen(win[0].0, win[0].1), to_screen(win[1].0, win[1].1)],
                    Stroke::new(2.0 * zoom, col),
                );
            }
        }

        for r in &arena.vfx_rings {
            let alpha = ((r.life / r.max_life.max(0.01)).clamp(0.0, 1.0)
                * (r.color[3] as f32))
                .round() as u8;
            let col = Color32::from_rgba_unmultiplied(r.color[0], r.color[1], r.color[2], alpha);
            painter.circle_stroke(
                to_screen(r.x, r.y),
                r.radius * zoom,
                Stroke::new(2.5 * zoom, col),
            );
        }

        for sp in &arena.vfx_sprites {
            if !is_visible(sp.x, sp.y, 120.0) {
                continue;
            }
            if let Some(tex) = self.svg_cache.get(ctx, &sp.sprite_path) {
                let t = 1.0 - (sp.life / sp.max_life.max(0.01)).clamp(0.0, 1.0);
                let sc = sp.start_scale + (sp.end_scale - sp.start_scale) * t;
                let alpha = ((1.0 - t) * (sp.color[3] as f32)).round() as u8;
                let tint =
                    Color32::from_rgba_unmultiplied(sp.color[0], sp.color[1], sp.color[2], alpha);
                draw_sprite(
                    painter,
                    Rect::from_center_size(
                        to_screen(sp.x, sp.y),
                        tex.logical_size * sc * zoom,
                    ),
                    tex.texture.id(),
                    tint,
                    sp.rotation,
                    false,
                );
            }
        }

        // 14. Ambient drifting particles (world-space anchored so they stay fixed on the map)
        let part_col_rgb = match arena.stage_id.as_str() {
            "ancient_ruins" => (140, 184, 255),
            "volcanic_wasteland" => (255, 115, 31),
            _ => (90, 242, 140),
        };
        for p in &self.ambient_particles {
            if !is_visible(p.x, p.y, 8.0) {
                continue;
            }
            let alpha =
                ((p.life / p.max_life.max(0.01)).clamp(0.0, 1.0) * 140.0).round() as u8;
            let pos = to_screen(p.x, p.y);
            painter.rect_filled(
                Rect::from_center_size(pos, Vec2::splat(p.size * zoom)),
                0.0,
                Color32::from_rgba_unmultiplied(
                    part_col_rgb.0,
                    part_col_rgb.1,
                    part_col_rgb.2,
                    alpha,
                ),
            );
        }

        // 15. Floating Damage Numbers
        if self.save.settings.damage_numbers {
            for dn in &arena.damage_numbers {
                let alpha = ((dn.life / dn.max_life.max(0.01)).clamp(0.0, 1.0) * 255.0) as u8;
                let col = if dn.is_crit {
                    Color32::from_rgba_unmultiplied(244, 196, 48, alpha)
                } else {
                    Color32::from_rgba_unmultiplied(241, 236, 248, alpha)
                };
                let sz = if dn.is_crit { 11.0 * zoom } else { 8.5 * zoom };
                let text = if dn.is_crit {
                    format!("{}!", dn.amount)
                } else {
                    dn.amount.to_string()
                };
                painter.text(
                    to_screen(dn.x, dn.y),
                    Align2::CENTER_CENTER,
                    text,
                    FontId::proportional(sz),
                    col,
                );
            }
        }

        // 16. Off-screen Boss Indicator Arrow
        if let Some(boss) = arena.bosses.iter().find(|b| !b.is_dead) {
            let b_screen = to_screen(boss.x, boss.y);
            if !viewport.contains(b_screen) {
                let dir = b_screen - vp_center;
                if dir.length_sq() > 1.0 {
                    let ndir = dir.normalized();
                    let pad = 12.0 * zoom;
                    let hw = viewport.width() * 0.5 - pad;
                    let hh = viewport.height() * 0.5 - pad;
                    let tx = if ndir.x.abs() > 1e-4 {
                        hw / ndir.x.abs()
                    } else {
                        f32::INFINITY
                    };
                    let ty = if ndir.y.abs() > 1e-4 {
                        hh / ndir.y.abs()
                    } else {
                        f32::INFINITY
                    };
                    let t = tx.min(ty);
                    let arrow_pos = vp_center + ndir * t;
                    let ang = ndir.y.atan2(ndir.x);
                    let (sa, ca) = ang.sin_cos();
                    let rot_pt = |dx: f32, dy: f32| -> Pos2 {
                        Pos2::new(
                            arrow_pos.x + (dx * ca - dy * sa) * zoom,
                            arrow_pos.y + (dx * sa + dy * ca) * zoom,
                        )
                    };
                    painter.add(egui::Shape::convex_polygon(
                        vec![
                            rot_pt(7.0, 0.0),
                            rot_pt(-5.0, -5.0),
                            rot_pt(-2.0, 0.0),
                            rot_pt(-5.0, 5.0),
                        ],
                        COL_GOLD_BRIGHT,
                        Stroke::new(1.0_f32, COL_BG_DARK),
                    ));
                }
            }
        }

        // 17. Low-HP pulsing crimson border vignette
        if arena.player.max_hp > 0.0
            && arena.player.current_hp > 0.0
            && (arena.player.current_hp / arena.player.max_hp) < 0.30
        {
            let pulse = 0.5 + 0.5 * (arena.run_elapsed * 7.0).sin();
            let alpha = ((0.08 + 0.16 * pulse) * 255.0) as u8;
            painter.rect_stroke(
                viewport.shrink(2.0 * zoom),
                0.0,
                Stroke::new(7.0 * zoom, Color32::from_rgba_unmultiplied(242, 20, 46, alpha)),
            );
        }
    }

    fn render_hud_overlay(
        &mut self,
        ctx: &egui::Context,
        ui: &mut egui::Ui,
        viewport: Rect,
        s: f32,
    ) {
        let Some(arena) = &self.arena else {
            return;
        };
        let (canvas, _) = compute_canvas(viewport);

        let is_majin_stage = arena.is_majin_stage();
        let xp_frac = (arena.player_xp as f32 / arena.next_xp_threshold.max(1) as f32)
            .clamp(0.0, 1.0);
        let player_level = arena.player_level;
        let hp_cur = arena.player.current_hp.max(0.0).ceil() as i32;
        let hp_max = arena.player.max_hp.ceil() as i32;
        let hp_frac = (arena.player.current_hp / arena.player.max_hp.max(1.0)).clamp(0.0, 1.0);
        let hp_pulse = 0.5 + 0.5 * (arena.run_elapsed * 7.0).sin();
        let ab_name = self
            .data
            .characters
            .get(&arena.player.character_id)
            .map(|c| c.active_ability.name.clone())
            .unwrap_or_else(|| "Ability".to_string());
        let ab_cd_total = (arena.player.ability_cd_total * arena.player.cooldown_mult).max(0.01);
        let ab_frac = if arena.player.ability_cd_remaining <= 0.01 {
            1.0
        } else {
            (1.0 - arena.player.ability_cd_remaining / ab_cd_total).clamp(0.0, 1.0)
        };
        let ab_txt = if arena.player.ability_cd_remaining <= 0.01 {
            format!("[SPC] {ab_name}: READY")
        } else {
            format!("[SPC] {ab_name}: {:.1}s", arena.player.ability_cd_remaining)
        };
        let weapons: Vec<(String, i32, bool)> = arena
            .weapons
            .iter()
            .map(|w| (w.icon.clone(), w.level, w.is_evolved))
            .collect();
        let mut passive_items: Vec<(String, i32)> = arena
            .passives
            .iter()
            .map(|(k, v)| (k.clone(), *v))
            .collect();
        passive_items.sort_by(|a, b| a.0.cmp(&b.0));

        let active_boss = arena.bosses.iter().find(|b| !b.is_dead).map(|boss| {
            let is_majin = is_majin_stage || boss.is_majin_boss();
            let display_name = if boss.boss_id == "origin_x_majin" {
                "ORIGIN X MAJIN".to_string()
            } else if boss.boss_id == "majin_sonic" {
                "MAJIN SONIC".to_string()
            } else {
                boss.boss_name.to_uppercase()
            };
            let frac = if is_majin {
                1.0
            } else {
                (boss.hp / boss.max_hp.max(1.0)).clamp(0.0, 1.0)
            };
            (display_name, is_majin, frac)
        });
        let timer_str = format_time(arena.run_elapsed);
        let run_kills = arena.run_kills;
        let run_shards = arena.run_shards_earned;

        {
            let painter = ui.painter();

            // 1. Full-width Top XP Bar (480x270: 0..7)
            let xp_rect = Rect::from_min_max(
                canvas.min,
                Pos2::new(canvas.max.x, canvas.min.y + 7.0 * s),
            );
            painter.rect_filled(xp_rect, 0.0, COL_BG_DARK);
            if xp_frac > 0.0 {
                painter.rect_filled(
                    Rect::from_min_max(
                        xp_rect.min,
                        Pos2::new(xp_rect.min.x + xp_rect.width() * xp_frac, xp_rect.max.y),
                    ),
                    0.0,
                    COL_ASTRAL_BRIGHT,
                );
            }
            painter.rect_stroke(xp_rect, 0.0, Stroke::new(1.0 * s, COL_BORDER));

            // 2. Top-Left HUD (offset left 6, top 12, separation 3)
            let left_x = canvas.min.x + 6.0 * s;
            let mut cursor_y = canvas.min.y + 12.0 * s;

            let lv_col = if self.level_flash_timer > 0.0 {
                COL_GOLD_BRIGHT
            } else {
                COL_TEXT_PRI
            };
            let lv_txt = format!("LV {player_level}");
            let lv_galley = painter.layout_no_wrap(
                lv_txt.clone(),
                FontId::proportional(FONT_SM * s),
                lv_col,
            );
            let lv_w = (lv_galley.size().x + 10.0 * s).max(28.0 * s);
            let lv_rect = Rect::from_min_size(Pos2::new(left_x, cursor_y), Vec2::new(lv_w, 12.0 * s));
            painter.rect_filled(
                lv_rect.translate(Vec2::new(0.0, 1.5 * s)),
                4.0 * s,
                COL_PANEL_SHADOW,
            );
            painter.rect_filled(lv_rect, 4.0 * s, COL_BG_PANEL);
            painter.rect_stroke(lv_rect, 4.0 * s, Stroke::new(1.0 * s, COL_BORDER));
            draw_shadowed_text(
                painter,
                lv_rect.center(),
                Align2::CENTER_CENTER,
                &lv_txt,
                FontId::proportional(FONT_SM * s),
                lv_col,
                s,
            );

            // HP Bar (88 x 12)
            let hp_rect = Rect::from_min_size(
                Pos2::new(lv_rect.max.x + 4.0 * s, cursor_y),
                Vec2::new(88.0 * s, 12.0 * s),
            );
            painter.rect_filled(hp_rect, 2.0 * s, COL_BG_DARK);
            if hp_frac > 0.0 {
                let hp_fill = if hp_frac < 0.30 {
                    Color32::from_rgb(
                        255,
                        (37.0 + hp_pulse * 55.0) as u8,
                        (78.0 + hp_pulse * 40.0) as u8,
                    )
                } else {
                    COL_CRIMSON_BRIGHT
                };
                painter.rect_filled(
                    Rect::from_min_size(
                        hp_rect.min,
                        Vec2::new(hp_rect.width() * hp_frac, hp_rect.height()),
                    ),
                    2.0 * s,
                    hp_fill,
                );
            }
            painter.rect_stroke(hp_rect, 2.0 * s, Stroke::new(1.0 * s, COL_BORDER));
            draw_shadowed_text(
                painter,
                hp_rect.center(),
                Align2::CENTER_CENTER,
                &format!("{hp_cur} / {hp_max}"),
                FontId::proportional(FONT_SM * s),
                COL_TEXT_PRI,
                s,
            );

            cursor_y += 12.0 * s + 3.0 * s;

            // Ability Bar (aligned to LV + HP width)
            let ab_w = (lv_rect.width() + 4.0 * s + 88.0 * s).max(118.0 * s);
            let ab_rect = Rect::from_min_size(
                Pos2::new(left_x, cursor_y),
                Vec2::new(ab_w, 10.0 * s),
            );
            painter.rect_filled(ab_rect, 2.0 * s, COL_BG_DARK);
            if ab_frac > 0.0 {
                let ab_fill = if ab_frac >= 1.0 {
                    COL_ASTRAL_BRIGHT
                } else {
                    COL_BORDER_HI
                };
                painter.rect_filled(
                    Rect::from_min_size(
                        ab_rect.min,
                        Vec2::new(ab_rect.width() * ab_frac, ab_rect.height()),
                    ),
                    2.0 * s,
                    ab_fill,
                );
            }
            painter.rect_stroke(ab_rect, 2.0 * s, Stroke::new(1.0 * s, COL_BORDER));
            draw_shadowed_text(
                painter,
                ab_rect.center(),
                Align2::CENTER_CENTER,
                &ab_txt,
                FontId::proportional(FONT_XS * s),
                COL_TEXT_PRI,
                s,
            );

            cursor_y += 10.0 * s + 3.0 * s;

            // Weapon Slots (16x16, gap 2)
            let slot_sz = Vec2::splat(16.0 * s);
            let mut sx = left_x;
            for (icon_path, lvl, is_evolved) in &weapons {
                let srect = Rect::from_min_size(Pos2::new(sx, cursor_y), slot_sz);
                let bcol = if *is_evolved {
                    COL_GOLD_BRIGHT
                } else {
                    COL_BORDER
                };
                painter.rect_filled(srect, 2.0 * s, COL_BG_DARK);
                painter.rect_stroke(srect, 2.0 * s, Stroke::new(1.0 * s, bcol));
                if let Some(icon) = self.svg_cache.get(ctx, icon_path) {
                    draw_sprite(
                        painter,
                        srect.shrink(1.5 * s),
                        icon.texture.id(),
                        Color32::WHITE,
                        0.0,
                        false,
                    );
                }
                let lvl_txt = if *is_evolved {
                    "E".to_string()
                } else {
                    lvl.to_string()
                };
                draw_shadowed_text(
                    painter,
                    Pos2::new(srect.max.x - 1.5 * s, srect.max.y - 0.5 * s),
                    Align2::RIGHT_BOTTOM,
                    &lvl_txt,
                    FontId::proportional(FONT_XS * s),
                    if *is_evolved {
                        COL_GOLD_BRIGHT
                    } else {
                        COL_TEXT_PRI
                    },
                    s,
                );
                sx += 18.0 * s;
            }
            if !weapons.is_empty() {
                cursor_y += 16.0 * s + 3.0 * s;
            }

            // Passive Slots (16x16, gap 2)
            let mut px = left_x;
            for (pid, lvl) in &passive_items {
                let srect = Rect::from_min_size(Pos2::new(px, cursor_y), slot_sz);
                painter.rect_filled(srect, 2.0 * s, COL_BG_DARK);
                painter.rect_stroke(srect, 2.0 * s, Stroke::new(1.0 * s, COL_BORDER));
                if let Some(icon_path) = self.data.item_icon_path(pid) {
                    if let Some(icon) = self.svg_cache.get(ctx, icon_path) {
                        draw_sprite(
                            painter,
                            srect.shrink(1.5 * s),
                            icon.texture.id(),
                            Color32::WHITE,
                            0.0,
                            false,
                        );
                    }
                }
                draw_shadowed_text(
                    painter,
                    Pos2::new(srect.max.x - 1.5 * s, srect.max.y - 0.5 * s),
                    Align2::RIGHT_BOTTOM,
                    &lvl.to_string(),
                    FontId::proportional(FONT_XS * s),
                    COL_TEXT_PRI,
                    s,
                );
                px += 18.0 * s;
            }

            // 3. Top-Center Boss Panel (150 x 26, bar 140 x 8, with overflowing Majin bar)
            if let Some((display_name, _is_majin, frac)) = &active_boss {
                let panel_w = 150.0 * s;
                let panel_h = 26.0 * s;
                let panel_rect = Rect::from_min_size(
                    Pos2::new(canvas.center().x - panel_w * 0.5, canvas.min.y + 12.0 * s),
                    Vec2::new(panel_w, panel_h),
                );
                painter.rect_filled(
                    panel_rect.translate(Vec2::new(0.0, 2.0 * s)),
                    4.0 * s,
                    COL_PANEL_SHADOW,
                );
                painter.rect_filled(panel_rect, 4.0 * s, COL_BG_PANEL);
                painter.rect_stroke(panel_rect, 4.0 * s, Stroke::new(1.5 * s, COL_BORDER));

                draw_shadowed_text(
                    painter,
                    Pos2::new(panel_rect.center().x, panel_rect.min.y + 7.5 * s),
                    Align2::CENTER_CENTER,
                    display_name,
                    FontId::proportional(FONT_SM * s),
                    COL_CRIMSON_GLOW,
                    s,
                );

                let bar_base_w = 140.0 * s;
                let bar_w = if *_is_majin {
                    bar_base_w * self.majin_hp_bar_scale
                } else {
                    bar_base_w
                };
                let bar_rect = Rect::from_min_size(
                    Pos2::new(panel_rect.min.x + 5.0 * s, panel_rect.min.y + 13.5 * s),
                    Vec2::new(bar_w, 8.0 * s),
                );
                painter.rect_filled(bar_rect, 2.0 * s, COL_BG_DARK);
                if *frac > 0.0 {
                    painter.rect_filled(
                        Rect::from_min_size(
                            bar_rect.min,
                            Vec2::new(bar_rect.width() * *frac, bar_rect.height()),
                        ),
                        2.0 * s,
                        COL_CRIMSON_MID,
                    );
                }
                painter.rect_stroke(bar_rect, 2.0 * s, Stroke::new(1.0 * s, COL_BORDER));
            }

            // 4. Top-Right: Timer, Kills, Shards
            let right_x = canvas.max.x - 6.0 * s;
            let top_y = canvas.min.y + if is_majin_stage { 38.0 * s } else { 12.0 * s };
            draw_shadowed_text(
                painter,
                Pos2::new(right_x, top_y),
                Align2::RIGHT_TOP,
                &timer_str,
                FontId::proportional(FONT_LG * s),
                COL_TEXT_PRI,
                s,
            );
            draw_shadowed_text(
                painter,
                Pos2::new(right_x, top_y + 15.0 * s),
                Align2::RIGHT_TOP,
                &format!("KILLS: {run_kills}"),
                FontId::proportional(FONT_SM * s),
                COL_TEXT_PRI,
                s,
            );
            draw_shadowed_text(
                painter,
                Pos2::new(right_x, top_y + 24.0 * s),
                Align2::RIGHT_TOP,
                &format!("SHARDS: {run_shards}"),
                FontId::proportional(FONT_SM * s),
                COL_GOLD_BRIGHT,
                s,
            );
        }



        let painter = ui.painter();

        // 5. Liquid-Glass Toast Banner
        if let Some(toast) = &self.toast {
            let alpha_f = if toast.elapsed < 0.18 {
                toast.elapsed / 0.18
            } else if toast.elapsed > toast.duration - 0.30 {
                (toast.duration - toast.elapsed).max(0.0) / 0.30
            } else {
                1.0
            };
            let a = (alpha_f.clamp(0.0, 1.0) * 255.0).round() as u8;
            let slide = if toast.elapsed < 0.22 {
                10.0 * s + (toast.elapsed / 0.22) * 8.0 * s
            } else {
                18.0 * s
            };
            let txt_col = Color32::from_rgba_unmultiplied(
                toast.color.r(),
                toast.color.g(),
                toast.color.b(),
                a,
            );
            let galley = painter.layout_no_wrap(
                toast.text.clone(),
                FontId::proportional(FONT_MD * s),
                txt_col,
            );
            let tw = (galley.size().x + 16.0 * s).min(canvas.width() - 24.0 * s);
            let th = (galley.size().y + 6.0 * s).max(16.0 * s);
            let trect = Rect::from_min_size(
                Pos2::new(canvas.center().x - tw * 0.5, canvas.min.y + slide),
                Vec2::new(tw, th),
            );
            painter.rect_filled(
                trect,
                6.0 * s,
                Color32::from_rgba_unmultiplied(28, 20, 51, ((0.62 * alpha_f) * 255.0) as u8),
            );
            painter.rect_stroke(trect, 6.0 * s, Stroke::new(1.2 * s, txt_col));
            let sh_col = Color32::from_rgba_unmultiplied(
                10,
                8,
                20,
                ((0.85 * alpha_f) * 255.0).round() as u8,
            );
            let tpos = trect.center();
            painter.text(
                tpos + Vec2::splat(1.0 * s),
                Align2::CENTER_CENTER,
                &toast.text,
                FontId::proportional(FONT_MD * s),
                sh_col,
            );
            painter.text(
                tpos,
                Align2::CENTER_CENTER,
                &toast.text,
                FontId::proportional(FONT_MD * s),
                txt_col,
            );
        }

        // 6. Majin Quote SVG Banner (240x32 at top 68)
        if let Some(q) = &self.majin_quote {
            if let Some(tex) = self.svg_cache.get(ctx, &q.svg_path) {
                let alpha_f = if q.elapsed < 0.14 {
                    q.elapsed / 0.14
                } else if q.elapsed > q.duration - 0.25 {
                    (q.duration - q.elapsed).max(0.0) / 0.25
                } else {
                    1.0
                };
                let a = (alpha_f.clamp(0.0, 1.0) * 255.0).round() as u8;
                let qrect = Rect::from_min_size(
                    Pos2::new(canvas.center().x - 120.0 * s, canvas.min.y + 68.0 * s),
                    Vec2::new(240.0 * s, 32.0 * s),
                );
                draw_sprite(
                    painter,
                    qrect,
                    tex.texture.id(),
                    Color32::from_rgba_unmultiplied(255, 255, 255, a),
                    0.0,
                    false,
                );
            }
        }

        // 7. Bottom-Left Liquid-Glass Boss Chat Panel (w=260, bottom=-12)
        if !self.chat_lines.is_empty() {
            let panel_w = 260.0 * s;
            let pad_x = 8.0 * s;
            let pad_y = 6.0 * s;
            let line_gap = 2.0 * s;
            let wrap_w = panel_w - pad_x * 2.0;

            let mut layouts = Vec::with_capacity(self.chat_lines.len());
            let mut total_h = 0.0_f32;
            for (idx, line) in self.chat_lines.iter().enumerate() {
                let g = painter.layout(
                    line.text.clone(),
                    FontId::proportional(FONT_SM * s),
                    line.color,
                    wrap_w,
                );
                if idx > 0 {
                    total_h += line_gap;
                }
                total_h += g.size().y;
                layouts.push((g, line.text.clone(), line.color));
            }
            let box_h = total_h + pad_y * 2.0;
            let crect = Rect::from_min_size(
                Pos2::new(canvas.min.x + 10.0 * s, canvas.max.y - 12.0 * s - box_h),
                Vec2::new(panel_w, box_h),
            );
            painter.rect_filled(
                crect,
                6.0 * s,
                Color32::from_rgba_unmultiplied(20, 15, 41, 166),
            );
            painter.rect_stroke(
                crect,
                6.0 * s,
                Stroke::new(1.0 * s, Color32::from_rgba_unmultiplied(115, 204, 255, 128)),
            );
            let mut cy = crect.min.y + pad_y;
            for (g, raw_txt, col) in layouts {
                let h = g.size().y;
                let sh_g = painter.layout(
                    raw_txt,
                    FontId::proportional(FONT_SM * s),
                    COL_TEXT_SHADOW,
                    wrap_w,
                );
                painter.galley(
                    Pos2::new(crect.min.x + pad_x + 1.0 * s, cy + 1.0 * s),
                    sh_g,
                    COL_TEXT_SHADOW,
                );
                painter.galley(Pos2::new(crect.min.x + pad_x, cy), g, col);
                cy += h + line_gap;
            }
        }
    }

    fn render_endless_intro_overlay(
        &mut self,
        ctx: &egui::Context,
        viewport: Rect,
        t: f32,
        s: f32,
    ) {
        let (canvas, _) = compute_canvas(viewport);
        let slide_t = ((t - 0.95) / 0.55).clamp(0.0, 1.0);
        let dim_alpha = ((1.0 - slide_t) * 0.90 * 255.0).round() as u8;
        let offset_x = slide_t * slide_t * slide_t * (540.0 * s);

        egui::Area::new(egui::Id::new("endless_intro_overlay"))
            .order(egui::Order::Foreground)
            .fixed_pos(viewport.min)
            .show(ctx, |ui| {
                let p = ui.painter();
                p.rect_filled(
                    viewport,
                    0.0,
                    Color32::from_rgba_unmultiplied(5, 5, 15, dim_alpha),
                );
                if let Some(card) = self
                    .svg_cache
                    .get(ctx, "assets/svg/ui/endless_act_card.svg")
                {
                    let card_rect = Rect::from_center_size(
                        Pos2::new(canvas.center().x + offset_x, canvas.center().y),
                        Vec2::new(460.0 * s, 200.0 * s),
                    );
                    draw_sprite(p, card_rect, card.texture.id(), Color32::WHITE, 0.0, false);
                }
            });
    }

    fn render_upgrade_modal(&mut self, ctx: &egui::Context, s: f32) {
        let choices: Vec<UpgradeChoice> = self
            .arena
            .as_ref()
            .map(|a| a.pending_choices.iter().take(3).cloned().collect())
            .unwrap_or_default();
        if choices.is_empty() {
            return;
        }

        let mut picked: Option<usize> = None;
        ctx.input(|i| {
            if i.key_pressed(Key::Num1) {
                picked = Some(0);
            } else if i.key_pressed(Key::Num2) && choices.len() > 1 {
                picked = Some(1);
            } else if i.key_pressed(Key::Num3) && choices.len() > 2 {
                picked = Some(2);
            }
        });

        let full = ctx.screen_rect();
        let (canvas, _) = compute_canvas(full);

        egui::Area::new(egui::Id::new("upgrade_modal_overlay"))
            .order(egui::Order::Foreground)
            .fixed_pos(full.min)
            .show(ctx, |ui| {
                ui.painter().rect_filled(
                    full,
                    0.0,
                    Color32::from_rgba_unmultiplied(10, 8, 20, 199),
                );
                let top_pad = ((canvas.height() - self.upgrade_modal_h) * 0.5).max(8.0 * s);
                let area = Rect::from_min_max(
                    Pos2::new(canvas.min.x, canvas.min.y + top_pad),
                    canvas.max,
                );
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(area), |ui| {
                    let start_y = ui.cursor().min.y;
                    ui.vertical_centered(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0 * s;
                        ui.colored_label(
                            COL_GOLD_BRIGHT,
                            egui::RichText::new("LEVEL UP!").size(FONT_LG * s),
                        );
                        ui.colored_label(
                            COL_TEXT_MUT,
                            egui::RichText::new("Choose an arcane blessing (1 / 2 / 3)")
                                .size(FONT_SM * s),
                        );
                        ui.add_space(8.0 * s);

                        let card_w = 132.0 * s;
                        let card_h = 162.0 * s;
                        let gap = 8.0 * s;
                        let total_w = card_w * (choices.len() as f32)
                            + gap * (choices.len().saturating_sub(1) as f32);
                        let start_x = ((canvas.width() - total_w) * 0.5).max(4.0 * s);

                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 0.0;
                            ui.add_space(start_x);
                            for (idx, opt) in choices.iter().enumerate() {
                                if idx > 0 {
                                    ui.add_space(gap);
                                }
                                let is_evo = opt.kind == UpgradeKind::Evolution;
                                let border_col = rarity_color(&opt.rarity);
                                let (crect, resp) = ui.allocate_exact_size(
                                    Vec2::new(card_w, card_h),
                                    Sense::click(),
                                );
                                let hovered = resp.hovered();
                                let fill_col = match (is_evo, hovered) {
                                    (true, true) => Color32::from_rgba_unmultiplied(56, 39, 22, 205),
                                    (true, false) => Color32::from_rgba_unmultiplied(38, 27, 16, 173),
                                    (false, true) => Color32::from_rgba_unmultiplied(40, 32, 66, 205),
                                    (false, false) => Color32::from_rgba_unmultiplied(26, 21, 43, 173),
                                };
                                let p = ui.painter();
                                p.rect_filled(crect, 6.0 * s, fill_col);
                                p.rect_stroke(
                                    crect,
                                    6.0 * s,
                                    Stroke::new(if hovered { 2.0 * s } else { 1.5 * s }, border_col),
                                );

                                let tag = if is_evo {
                                    "EVOLUTION".to_string()
                                } else if opt.level <= 1 {
                                    format!(
                                        "NEW {}",
                                        match opt.kind {
                                            UpgradeKind::Weapon => "WEAPON",
                                            UpgradeKind::Passive => "PASSIVE",
                                            _ => "BLESSING",
                                        }
                                    )
                                } else {
                                    format!("LV {} -> {}", opt.level - 1, opt.level)
                                };
                                draw_shadowed_text(
                                    p,
                                    Pos2::new(crect.center().x, crect.min.y + 10.0 * s),
                                    Align2::CENTER_CENTER,
                                    &tag,
                                    FontId::proportional(FONT_XS * s),
                                    border_col,
                                    s,
                                );

                                if !opt.icon.is_empty() {
                                    if let Some(icon) = self.svg_cache.get(ctx, &opt.icon) {
                                        draw_sprite(
                                            p,
                                            Rect::from_center_size(
                                                Pos2::new(crect.center().x, crect.min.y + 32.0 * s),
                                                Vec2::splat(28.0 * s),
                                            ),
                                            icon.texture.id(),
                                            Color32::WHITE,
                                            0.0,
                                            false,
                                        );
                                    }
                                }

                                let name_col = if is_evo {
                                    COL_GOLD_BRIGHT
                                } else {
                                    COL_TEXT_PRI
                                };
                                let wrap_w = card_w - 12.0 * s;
                                let name_galley = p.layout(
                                    opt.name.clone(),
                                    FontId::proportional(FONT_MD * s),
                                    name_col,
                                    wrap_w,
                                );
                                let name_y = crect.min.y + 52.0 * s;
                                let name_h = name_galley.size().y;
                                p.galley(
                                    Pos2::new(
                                        crect.center().x - name_galley.size().x * 0.5,
                                        name_y,
                                    ),
                                    name_galley,
                                    name_col,
                                );

                                let mut desc = opt.description.clone();
                                if !is_evo && opt.level > 1 && opt.kind == UpgradeKind::Weapon {
                                    let mut ch = "+22% DMG, -8% CD, +10% Area".to_string();
                                    if opt.id == "orbiting_sigils" && opt.level == 2 {
                                        ch = format!("+2 Blades, {ch}");
                                    } else if opt.level == 3 || opt.level == 5 {
                                        ch = format!("+1 Projectile, {ch}");
                                    }
                                    desc = format!("{desc}\n[{ch}]");
                                }
                                let desc_galley = p.layout(
                                    desc,
                                    FontId::proportional(FONT_SM * s),
                                    COL_TEXT_MUT,
                                    wrap_w,
                                );
                                p.galley(
                                    Pos2::new(
                                        crect.center().x - desc_galley.size().x * 0.5,
                                        name_y + name_h + 6.0 * s,
                                    ),
                                    desc_galley,
                                    COL_TEXT_MUT,
                                );

                                draw_shadowed_text(
                                    p,
                                    Pos2::new(crect.center().x, crect.max.y - 9.0 * s),
                                    Align2::CENTER_CENTER,
                                    &format!("[{}]", idx + 1),
                                    FontId::proportional(FONT_XS * s),
                                    COL_TEXT_MUT,
                                    s,
                                );

                                if resp.clicked() {
                                    picked = Some(idx);
                                }
                            }
                        });
                    });
                    let h = ui.cursor().min.y - start_y;
                    if h > 1.0 {
                        self.upgrade_modal_h = h;
                    }
                });
            });

        if let Some(idx) = picked {
            if let Some(arena) = &mut self.arena {
                if arena.apply_upgrade_index(idx, &self.data, &mut self.save) {
                    self.audio.play_sfx("ui_click", 0.05);
                }
            }
            self.drain_sim_events();
        }
    }

    fn render_pause_menu(&mut self, ctx: &egui::Context, s: f32) {
        let full = ctx.screen_rect();
        let (canvas, _) = compute_canvas(full);

        egui::Area::new(egui::Id::new("pause_menu_overlay"))
            .order(egui::Order::Foreground)
            .fixed_pos(full.min)
            .show(ctx, |ui| {
                ui.painter().rect_filled(
                    full,
                    0.0,
                    Color32::from_rgba_unmultiplied(10, 8, 20, 199),
                );

                if self.pause_settings_open {
                    self.render_settings_panel(ctx, ui, canvas, s, true);
                    return;
                }

                let panel_w = 170.0 * s;
                let top_pad = ((canvas.height() - self.pause_panel_h) * 0.5).max(8.0 * s);
                let panel_area = Rect::from_min_max(
                    Pos2::new(canvas.center().x - panel_w * 0.5, canvas.min.y + top_pad),
                    Pos2::new(canvas.center().x + panel_w * 0.5, canvas.max.y),
                );

                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(panel_area), |ui| {
                    let start_y = ui.cursor().min.y;
                    arcane_frame(s)
                        .inner_margin(Margin::symmetric(12.0 * s, 10.0 * s))
                        .show(ui, |ui| {
                            ui.set_min_width(panel_w - 24.0 * s);
                            ui.set_max_width(panel_w - 24.0 * s);
                            ui.vertical_centered(|ui| {
                                ui.spacing_mut().item_spacing.y = 4.0 * s;
                                ui.colored_label(
                                    COL_GOLD_BRIGHT,
                                    egui::RichText::new("PAUSED").size(FONT_LG * s),
                                );
                                ui.add_space(4.0 * s);

                                // Build row (weapons + passives inside 18x18 glass slots)
                                if let Some(arena) = &self.arena {
                                    let mut items: Vec<(String, String)> = Vec::new();
                                    for w in &arena.weapons {
                                        items.push((
                                            w.icon.clone(),
                                            format!(
                                                "{} (LV {})\n{}",
                                                w.name, w.level, w.description
                                            ),
                                        ));
                                    }
                                    let mut pkeys: Vec<(&String, &i32)> =
                                        arena.passives.iter().collect();
                                    pkeys.sort_by(|a, b| a.0.cmp(b.0));
                                    for (pid, lvl) in pkeys {
                                        if let Some(p_path) = self.data.item_icon_path(pid) {
                                            let pname = self
                                                .data
                                                .passives
                                                .get(pid)
                                                .map(|p| p.name.as_str())
                                                .unwrap_or(pid);
                                            items.push((
                                                p_path.to_string(),
                                                format!("{pname} (LV {lvl})"),
                                            ));
                                        }
                                    }

                                    if !items.is_empty() {
                                        ui.horizontal_wrapped(|ui| {
                                            ui.spacing_mut().item_spacing = Vec2::splat(3.0 * s);
                                            for (icon_path, tip) in &items {
                                                let (srect, sresp) = ui.allocate_exact_size(
                                                    Vec2::splat(18.0 * s),
                                                    Sense::hover(),
                                                );
                                                let sp = ui.painter();
                                                sp.rect_filled(
                                                    srect,
                                                    6.0 * s,
                                                    Color32::from_rgba_unmultiplied(
                                                        26, 20, 46, 148,
                                                    ),
                                                );
                                                sp.rect_stroke(
                                                    srect,
                                                    6.0 * s,
                                                    Stroke::new(
                                                        1.0 * s,
                                                        Color32::from_rgba_unmultiplied(
                                                            166, 140, 242, 115,
                                                        ),
                                                    ),
                                                );
                                                if let Some(ic) =
                                                    self.svg_cache.get(ctx, icon_path)
                                                {
                                                    draw_sprite(
                                                        sp,
                                                        Rect::from_center_size(
                                                            srect.center(),
                                                            Vec2::splat(14.0 * s),
                                                        ),
                                                        ic.texture.id(),
                                                        Color32::WHITE,
                                                        0.0,
                                                        false,
                                                    );
                                                }
                                                sresp.on_hover_text(tip);
                                            }
                                        });
                                        ui.add_space(6.0 * s);
                                    }
                                }

                                let btn_sz = Vec2::new(140.0 * s, 20.0 * s);
                                if arcane_button(ui, "Resume", btn_sz, s).clicked() {
                                    self.audio.play_sfx("ui_click", 0.05);
                                    self.paused = false;
                                    self.audio.set_music_paused(false);
                                }
                                if arcane_button(ui, "Settings", btn_sz, s).clicked() {
                                    self.audio.play_sfx("ui_click", 0.05);
                                    self.pause_settings_open = true;
                                }
                                if arcane_button(ui, "Abandon Run", btn_sz, s).clicked() {
                                    self.audio.play_sfx("ui_click", 0.05);
                                    self.paused = false;
                                    self.audio.set_music_paused(false);
                                    if let Some(arena) = &mut self.arena {
                                        arena.finish_run(false, &mut self.save);
                                    }
                                    self.drain_sim_events();
                                }
                            });
                        });
                    let h = ui.cursor().min.y - start_y;
                    if h > 1.0 {
                        self.pause_panel_h = h;
                    }
                });
            });
    }

    fn render_player_banned_screen(&mut self, ctx: &egui::Context, s: f32) {
        let full = ctx.screen_rect();
        let (canvas, _) = compute_canvas(full);

        egui::Area::new(egui::Id::new("player_banned_overlay"))
            .order(egui::Order::Tooltip)
            .fixed_pos(full.min)
            .show(ctx, |ui| {
                let p = ui.painter();
                p.rect_filled(full, 0.0, Color32::from_rgb(4, 6, 20));

                if let Some(bg) = self
                    .svg_cache
                    .get(ctx, "assets/svg/ui/player_banned_screen.svg")
                {
                    let aspect_svg = bg.logical_size.x / bg.logical_size.y.max(1.0);
                    let aspect_scr = canvas.width() / canvas.height().max(1.0);
                    let draw_sz = if aspect_scr > aspect_svg {
                        Vec2::new(canvas.width(), canvas.width() / aspect_svg)
                    } else {
                        Vec2::new(canvas.height() * aspect_svg, canvas.height())
                    };
                    draw_sprite(
                        p,
                        Rect::from_center_size(canvas.center(), draw_sz),
                        bg.texture.id(),
                        Color32::WHITE,
                        0.0,
                        false,
                    );
                } else {
                    draw_shadowed_text(
                        p,
                        Pos2::new(canvas.center().x, canvas.center().y - 16.0 * s),
                        Align2::CENTER_CENTER,
                        "BANNED",
                        FontId::proportional(22.0 * s),
                        COL_CRIMSON_BRIGHT,
                        s,
                    );
                    draw_shadowed_text(
                        p,
                        Pos2::new(canvas.center().x, canvas.center().y + 6.0 * s),
                        Align2::CENTER_CENTER,
                        "H4CK3R: /ban Player --reason=\"TRAP_GEM_COLLECTED\"",
                        FontId::proportional(FONT_MD * s),
                        Color32::from_rgb(92, 138, 255),
                        s,
                    );
                    draw_shadowed_text(
                        p,
                        Pos2::new(canvas.center().x, canvas.center().y + 18.0 * s),
                        Align2::CENTER_CENTER,
                        "CONNECTION TERMINATED. YOU MUST REJOIN.",
                        FontId::proportional(FONT_SM * s),
                        Color32::from_rgb(159, 184, 255),
                        s,
                    );
                }

                let btn_sz = Vec2::new(86.0 * s, 18.0 * s);
                let btn_rect = Rect::from_center_size(
                    Pos2::new(canvas.center().x, canvas.max.y - 20.0 * s),
                    btn_sz,
                );
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(btn_rect), |ui| {
                    let btn = egui::Button::new(
                        egui::RichText::new("QUIT GAME")
                            .size(FONT_MD * s)
                            .color(COL_TEXT_PRI),
                    )
                    .fill(Color32::from_rgb(13, 27, 76))
                    .stroke(Stroke::new(1.5 * s, COL_CRIMSON_BRIGHT))
                    .rounding(Rounding::same(4.0 * s))
                    .min_size(btn_sz);
                    if ui.add(btn).clicked() {
                        ctx.send_viewport_cmd(ViewportCommand::Close);
                    }
                });
            });
    }

    fn ui_dev_console(&mut self, ctx: &egui::Context, s: f32) {
        let mut open = self.dev_console_open;
        egui::Window::new("DEV CONSOLE")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .movable(true)
            .default_pos(ctx.screen_rect().center() - Vec2::new(120.0 * s, 100.0 * s))
            .show(ctx, |ui| {
                ui.set_min_width(240.0 * s);
                if !self.dev_unlocked {
                    ui.label("Enter Developer Password:");
                    let te = ui.add(
                        egui::TextEdit::singleline(&mut self.dev_password)
                            .password(true)
                            .hint_text("Password...")
                            .desired_width(140.0 * s),
                    );
                    let enter = te.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                    if !self.dev_password_err.is_empty() {
                        ui.colored_label(COL_CRIMSON_BRIGHT, &self.dev_password_err);
                    }
                    if arcane_button(ui, "Unlock", Vec2::new(70.0 * s, 18.0 * s), s).clicked()
                        || enter
                    {
                        if self.dev_password.trim() == "1472" {
                            self.dev_unlocked = true;
                            self.dev_password_err.clear();
                        } else {
                            self.dev_password_err = "Invalid password.".to_string();
                        }
                    }
                } else {
                    let worlds = [
                        "forgotten_forest",
                        "ancient_ruins",
                        "volcanic_wasteland",
                        "frozen_ruins",
                        "corrupted_temple",
                        "the_kingdom",
                    ];
                    ui.horizontal(|ui| {
                        egui::ComboBox::from_id_salt("dev_world_combo")
                            .selected_text(worlds[self.dev_world_idx.min(worlds.len() - 1)])
                            .show_ui(ui, |ui| {
                                for (i, w) in worlds.iter().enumerate() {
                                    ui.selectable_value(&mut self.dev_world_idx, i, *w);
                                }
                            });
                        if ui.button("Start World").clicked() {
                            let sid = worlds[self.dev_world_idx];
                            let cid = self.selected_char_id.clone();
                            self.start_standard_run(&cid, sid, false);
                            self.dev_console_open = false;
                        }
                        if ui.button("Sim (No Spawn)").clicked() {
                            let sid = worlds[self.dev_world_idx];
                            let cid = self.selected_char_id.clone();
                            self.start_standard_run(&cid, sid, true);
                            self.dev_console_open = false;
                        }
                    });
                    let mut hacker_unlocked = self.save.cleared_stages.iter().any(|s| s == "the_kingdom");
                    if ui.checkbox(&mut hacker_unlocked, "Hacker Unlocked (11 11 / ∞ / OriginX)").changed() {
                        if hacker_unlocked {
                            if !self.save.cleared_stages.iter().any(|s| s == "the_kingdom") {
                                self.save.cleared_stages.push("the_kingdom".to_string());
                            }
                        } else {
                            self.save.cleared_stages.retain(|s| s != "the_kingdom");
                        }
                        self.persist_save();
                    }

                    ui.horizontal(|ui| {
                        for sec in [90.0f32, 180.0, 360.0, 595.0] {
                            let m = (sec as i32) / 60;
                            let sc = (sec as i32) % 60;
                            if ui.button(format!("{m}:{sc:02}")).clicked() {
                                if let Some(a) = &mut self.arena {
                                    a.dev_skip_time(sec);
                                }
                            }
                        }
                        ui.add(
                            egui::TextEdit::singleline(&mut self.dev_time_input)
                                .hint_text("sec")
                                .desired_width(36.0 * s),
                        );
                        if ui.button("Set").clicked() {
                            if let Ok(v) = self.dev_time_input.trim().parse::<f32>() {
                                if let Some(a) = &mut self.arena {
                                    a.dev_skip_time(v);
                                }
                            }
                        }
                    });

                    let bosses = [
                        "void_harbinger",
                        "thorn_warden",
                        "rune_sovereign",
                        "archon_of_ashes",
                        "glacial_monarch",
                        "crimson_seraph",
                        "the_prince",
                        "the_king",
                        "h4ck3r",
                    ];
                    ui.horizontal(|ui| {
                        egui::ComboBox::from_id_salt("dev_boss_combo")
                            .selected_text(bosses[self.dev_boss_idx.min(bosses.len() - 1)])
                            .show_ui(ui, |ui| {
                                for (i, b) in bosses.iter().enumerate() {
                                    ui.selectable_value(&mut self.dev_boss_idx, i, *b);
                                }
                            });
                        if ui.button("Summon Boss").clicked() {
                            let bid = bosses[self.dev_boss_idx];
                            if let Some(a) = &mut self.arena {
                                a.spawn_boss(bid, 1.0, &self.data);
                            }
                        }
                    });

                    ui.horizontal(|ui| {
                        if ui.button("+1 Level").clicked() {
                            if let Some(a) = &mut self.arena {
                                a.dev_grant_level(&self.data);
                            }
                            self.dev_console_open = false;
                        }
                        if ui.button("Full Heal").clicked() {
                            if let Some(a) = &mut self.arena {
                                a.dev_full_heal();
                            }
                        }
                        let god = self.arena.as_ref().is_some_and(|a| a.player.god_mode);
                        if ui
                            .button(if god { "God: ON" } else { "God: OFF" })
                            .clicked()
                        {
                            if let Some(a) = &mut self.arena {
                                a.dev_toggle_god_mode();
                            }
                        }
                    });
                }
            });
        if !open {
            self.dev_console_open = false;
        }
    }

    fn ui_dev_break_overlay(&mut self, ctx: &egui::Context) {
        let t = self.dev_break_timer.unwrap_or(0.0);
        let idx = ((t / 0.35) as usize).min(3);
        let path = format!("assets/svg/ui/dev_break_frame_{idx}.svg");
        let full = ctx.screen_rect();
        let (canvas, _) = compute_canvas(full);
        egui::Area::new(egui::Id::new("dev_break_overlay"))
            .order(egui::Order::Tooltip)
            .fixed_pos(full.min)
            .show(ctx, |ui| {
                if let Some(tex) = self.svg_cache.get(ctx, &path) {
                    draw_sprite(
                        ui.painter(),
                        canvas,
                        tex.texture.id(),
                        Color32::WHITE,
                        0.0,
                        false,
                    );
                }
            });
    }
}

// ============================================================================
// Helper Functions & Styling (1:1 with Godot canvas_items 480x270 + UITheme)
// ============================================================================

fn compute_canvas(full: Rect) -> (Rect, f32) {
    let sx = (full.width() / LOGICAL_WIDTH).max(0.1);
    let sy = (full.height() / LOGICAL_HEIGHT).max(0.1);
    let s = sx.min(sy);
    let size = Vec2::new(LOGICAL_WIDTH * s, LOGICAL_HEIGHT * s);
    let canvas = Rect::from_center_size(full.center(), size);
    (canvas, s)
}

fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let asset_root = GameData::resolve_project_root();

    let silkscreen = asset_root.join("assets/fonts/Silkscreen-Regular.ttf");
    if let Ok(bytes) = fs::read(silkscreen) {
        fonts.font_data.insert(
            "silkscreen".to_owned(),
            std::sync::Arc::new(FontData::from_owned(bytes)),
        );
        if let Some(fam) = fonts.families.get_mut(&FontFamily::Proportional) {
            fam.insert(0, "silkscreen".to_owned());
        }
        if let Some(fam) = fonts.families.get_mut(&FontFamily::Monospace) {
            fam.insert(0, "silkscreen".to_owned());
        }
    }

    // Fallback symbol font on Windows for glyphs like `∞` and `□`
    for sys_font in [
        "C:/Windows/Fonts/seguisym.ttf",
        "C:/Windows/Fonts/segoeui.ttf",
    ] {
        if let Ok(bytes) = fs::read(sys_font) {
            fonts.font_data.insert(
                "sys_fallback".to_owned(),
                std::sync::Arc::new(FontData::from_owned(bytes)),
            );
            if let Some(fam) = fonts.families.get_mut(&FontFamily::Proportional) {
                fam.push("sys_fallback".to_owned());
            }
            if let Some(fam) = fonts.families.get_mut(&FontFamily::Monospace) {
                fam.push("sys_fallback".to_owned());
            }
            break;
        }
    }

    ctx.set_fonts(fonts);
}

fn apply_egui_style(ctx: &egui::Context, s: f32) {
    let mut style = (*ctx.style()).clone();
    style.visuals = egui::Visuals::dark();
    style.visuals.window_fill = COL_BG_PANEL;
    style.visuals.panel_fill = COL_CLEAR;
    style.visuals.extreme_bg_color = COL_BG_DARK;
    style.visuals.override_text_color = Some(COL_TEXT_PRI);

    let r = Rounding::same(3.0 * s);
    style.visuals.window_rounding = Rounding::same(4.0 * s);
    style.visuals.window_stroke = Stroke::new(1.5 * s, COL_BORDER);

    style.visuals.widgets.noninteractive.bg_fill = COL_BG_PANEL;
    style.visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0 * s, COL_BORDER);
    style.visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0 * s, COL_TEXT_PRI);
    style.visuals.widgets.noninteractive.rounding = r;

    style.visuals.widgets.inactive.bg_fill = COL_BG_PANEL;
    style.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0 * s, COL_BORDER);
    style.visuals.widgets.inactive.fg_stroke = Stroke::new(1.0 * s, COL_TEXT_PRI);
    style.visuals.widgets.inactive.rounding = r;

    style.visuals.widgets.hovered.bg_fill = COL_VOID_DARK;
    style.visuals.widgets.hovered.bg_stroke = Stroke::new(1.5 * s, COL_BORDER_HI);
    style.visuals.widgets.hovered.fg_stroke = Stroke::new(1.0 * s, COL_GOLD_BRIGHT);
    style.visuals.widgets.hovered.rounding = r;

    style.visuals.widgets.active.bg_fill = COL_VOID_MID;
    style.visuals.widgets.active.bg_stroke = Stroke::new(1.5 * s, COL_GOLD_BRIGHT);
    style.visuals.widgets.active.fg_stroke = Stroke::new(1.0 * s, COL_TEXT_PRI);
    style.visuals.widgets.active.rounding = r;

    style.visuals.selection.bg_fill = COL_VOID_MID;
    style.visuals.selection.stroke = Stroke::new(1.5 * s, COL_GOLD_BRIGHT);

    style.spacing.item_spacing = Vec2::splat(4.0 * s);
    style.spacing.button_padding = Vec2::new(6.0 * s, 3.0 * s);

    style.text_styles.insert(
        TextStyle::Small,
        FontId::proportional(FONT_SM * s),
    );
    style.text_styles.insert(
        TextStyle::Body,
        FontId::proportional(FONT_MD * s),
    );
    style.text_styles.insert(
        TextStyle::Button,
        FontId::proportional(FONT_MD * s),
    );
    style.text_styles.insert(
        TextStyle::Heading,
        FontId::proportional(FONT_LG * s),
    );
    style.text_styles.insert(
        TextStyle::Monospace,
        FontId::monospace(FONT_MD * s),
    );

    ctx.set_style(style);
}

fn arcane_frame(s: f32) -> egui::Frame {
    egui::Frame::none()
        .fill(COL_BG_PANEL)
        .stroke(Stroke::new(1.5 * s, COL_BORDER))
        .rounding(Rounding::same(4.0 * s))
        .inner_margin(Margin::symmetric(8.0 * s, 6.0 * s))
        .shadow(egui::epaint::Shadow {
            offset: Vec2::new(0.0, 2.0 * s),
            blur: 4.0 * s,
            spread: 0.0,
            color: COL_PANEL_SHADOW,
        })
}

fn dark_row_frame(border: Color32, s: f32) -> egui::Frame {
    egui::Frame::none()
        .fill(COL_BG_DARK)
        .stroke(Stroke::new(1.0 * s, border))
        .rounding(Rounding::same(3.0 * s))
        .inner_margin(Margin::symmetric(6.0 * s, 4.0 * s))
}

fn glass_frame(fill: Color32, border: Color32, corner_r: f32, s: f32) -> egui::Frame {
    egui::Frame::none()
        .fill(fill)
        .stroke(Stroke::new(1.0 * s, border))
        .rounding(Rounding::same(corner_r * s))
        .inner_margin(Margin::symmetric(10.0 * s, 8.0 * s))
        .shadow(egui::epaint::Shadow {
            offset: Vec2::new(0.0, 2.0 * s),
            blur: 6.0 * s,
            spread: 0.0,
            color: COL_PANEL_SHADOW,
        })
}

fn arcane_button(ui: &mut egui::Ui, label: &str, min_size: Vec2, s: f32) -> egui::Response {
    ui.add(
        egui::Button::new(egui::RichText::new(label).size(FONT_MD * s).color(COL_TEXT_PRI))
            .min_size(min_size),
    )
}

#[allow(clippy::too_many_arguments)]
fn left_aligned_button(
    ui: &mut egui::Ui,
    label: &str,
    size: Vec2,
    fill: Color32,
    border: Color32,
    text_col: Color32,
    font_size: f32,
    s: f32,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let hovered = resp.hovered();
    let active = resp.is_pointer_button_down_on();
    let actual_fill = if active {
        COL_VOID_MID
    } else if hovered && border != COL_BTN_DISABLED_BORDER {
        COL_VOID_DARK
    } else {
        fill
    };
    let actual_border = if active {
        COL_GOLD_BRIGHT
    } else if hovered && border != COL_BTN_DISABLED_BORDER {
        COL_BORDER_HI
    } else {
        border
    };
    let p = ui.painter();
    p.rect_filled(rect, 3.0 * s, actual_fill);
    p.rect_stroke(rect, 3.0 * s, Stroke::new(1.0 * s, actual_border));
    draw_shadowed_text(
        p,
        Pos2::new(rect.min.x + 6.0 * s, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(font_size),
        text_col,
        s,
    );
    resp
}

fn draw_shadowed_text(
    painter: &egui::Painter,
    pos: Pos2,
    align: Align2,
    text: &str,
    font: FontId,
    color: Color32,
    s: f32,
) {
    painter.text(
        pos + Vec2::splat(1.0 * s),
        align,
        text,
        font.clone(),
        COL_TEXT_SHADOW,
    );
    painter.text(pos, align, text, font, color);
}

fn format_time(seconds: f32) -> String {
    let total = seconds.max(0.0).floor() as i32;
    format!("{:02}:{:02}", total / 60, total % 60)
}

fn format_int(value: i64) -> String {
    let abs_s = value.abs().to_string();
    let mut out = String::with_capacity(abs_s.len() + 4);
    for (idx, ch) in abs_s.chars().rev().enumerate() {
        if idx > 0 && idx % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    let rev: String = out.chars().rev().collect();
    if value < 0 {
        format!("-{rev}")
    } else {
        rev
    }
}

fn rarity_color(rarity: &str) -> Color32 {
    match rarity {
        "uncommon" => COL_TOXIC_BRIGHT,
        "rare" => COL_ASTRAL_BRIGHT,
        "epic" => COL_BORDER_HI,
        "evolution" => COL_GOLD_BRIGHT,
        _ => COL_STEEL_BRIGHT,
    }
}

fn pickup_asset_and_color(kind: PickupKind) -> (&'static str, Color32) {
    match kind {
        PickupKind::XpBlue => ("assets/svg/effects/xp_gem_blue.svg", COL_ASTRAL_BRIGHT),
        PickupKind::XpGreen => ("assets/svg/effects/xp_gem_green.svg", COL_TOXIC_BRIGHT),
        PickupKind::XpPurple => ("assets/svg/effects/xp_gem_purple.svg", COL_BORDER_HI),
        PickupKind::HealthOrb => ("assets/svg/effects/health_orb.svg", COL_CRIMSON_BRIGHT),
        PickupKind::FullHealBoost => ("assets/svg/pickups/full_heal_boost.svg", COL_GOLD_BRIGHT),
        PickupKind::Chest => ("assets/svg/pickups/treasure_chest.svg", COL_GOLD_BRIGHT),
        PickupKind::VoidShard => ("assets/svg/effects/void_shard.svg", COL_GOLD_BRIGHT),
        PickupKind::BanGem => (
            "assets/svg/pickups/ban_gem.svg",
            Color32::from_rgb(19, 56, 158),
        ),
    }
}

fn player_proj_asset_and_color(weapon_id: &str) -> (&'static str, Color32) {
    match weapon_id {
        "astral_bolt" | "starfall_barrage" | "photon_shotgun" => {
            ("assets/svg/projectiles/astral_bolt_proj.svg", COL_ASTRAL_BRIGHT)
        }
        "crimson_lance" | "void_revolver" => (
            "assets/svg/projectiles/crimson_lance_proj.svg",
            COL_CRIMSON_BRIGHT,
        ),
        "void_turret" => ("assets/svg/projectiles/void_turret_proj.svg", COL_BORDER_HI),
        "plague_flask" => ("assets/svg/projectiles/plague_flask_proj.svg", COL_TOXIC_BRIGHT),
        _ => ("assets/svg/projectiles/astral_bolt_proj.svg", COL_ASTRAL_BRIGHT),
    }
}

fn boss_sprite_draw_size(boss_id: &str, logical_size: Vec2) -> Vec2 {
    if (boss_id == "majin_sonic" || boss_id == "origin_x_majin") && logical_size.x >= 96.0 {
        logical_size * 0.5
    } else {
        logical_size
    }
}

fn draw_boss_telegraph(
    painter: &egui::Painter,
    b: &BossState,
    tel: &voidfall::sim::BossTelegraph,
    to_screen: &dyn Fn(f32, f32) -> Pos2,
    zoom: f32,
) {
    let progress = 1.0 - (tel.timer / tel.max_timer.max(0.01)).clamp(0.0, 1.0);
    let fill_a = ((0.18 + progress * 0.28) * 255.0) as u8;
    let (fill_col, border_col) = if b.boss_id == "origin_x_majin" {
        (
            Color32::from_rgba_unmultiplied(31, 82, 235, fill_a),
            Color32::from_rgba_unmultiplied(115, 230, 255, 242),
        )
    } else if b.boss_id == "majin_sonic" {
        (
            Color32::from_rgba_unmultiplied(117, 94, 196, fill_a),
            Color32::from_rgba_unmultiplied(173, 138, 255, 230),
        )
    } else {
        (
            Color32::from_rgba_unmultiplied(247, 37, 78, fill_a),
            Color32::from_rgba_unmultiplied(247, 37, 78, 217),
        )
    };

    let b_scr = to_screen(b.x, b.y);
    let t_scr = to_screen(tel.target_x, tel.target_y);

    match tel.pattern.as_str() {
        "dash_slam" | "charge" | "double_vision_swap" | "spin_roll" | "origin_x_rift_blitz" => {
            painter.line_segment([b_scr, t_scr], Stroke::new(2.0 * zoom, border_col));
            painter.circle_filled(t_scr, tel.radius * progress * zoom, fill_col);
            painter.circle_stroke(t_scr, tel.radius * zoom, Stroke::new(1.8 * zoom, border_col));
        }
        "void_pillars" | "infinite_clones" | "double_clone_ambush" => {
            for &(px, py) in &tel.points {
                let ps = to_screen(px, py);
                painter.circle_filled(ps, tel.radius * progress * zoom, fill_col);
                painter.circle_stroke(ps, tel.radius * zoom, Stroke::new(1.6 * zoom, border_col));
            }
        }
        "origin_x_singularity" => {
            let rad = tel.radius * (0.65 + progress * 0.35) * zoom;
            painter.circle_stroke(b_scr, rad, Stroke::new(2.2 * zoom, border_col));
            for deg in [45.0f32, 135.0, 225.0, 315.0] {
                let ang = deg.to_radians();
                let end = Pos2::new(
                    b_scr.x + ang.cos() * tel.radius * 1.35 * zoom,
                    b_scr.y + ang.sin() * tel.radius * 1.35 * zoom,
                );
                painter.line_segment([b_scr, end], Stroke::new(2.2 * zoom, border_col));
            }
            for &(px, py) in &tel.points {
                let ps = to_screen(px, py);
                painter.circle_filled(ps, 22.0 * progress * zoom, fill_col);
                painter.circle_stroke(ps, 22.0 * zoom, Stroke::new(1.6 * zoom, border_col));
            }
        }
        "origin_x_void_cross" => {
            painter.circle_filled(t_scr, tel.radius * progress * zoom, fill_col);
            painter.circle_stroke(t_scr, tel.radius * zoom, Stroke::new(2.0 * zoom, border_col));
            for &(px, py) in &tel.points {
                let ps = to_screen(px, py);
                painter.line_segment([t_scr, ps], Stroke::new(3.0 * zoom, border_col));
                painter.circle_filled(ps, 14.0 * progress * zoom, fill_col);
                painter.circle_stroke(ps, 14.0 * zoom, Stroke::new(1.5 * zoom, border_col));
            }
        }
        "origin_x_echo_burst" => {
            painter.circle_filled(b_scr, tel.radius * progress * zoom, fill_col);
            painter.circle_stroke(b_scr, tel.radius * zoom, Stroke::new(2.2 * zoom, border_col));
            painter.circle_stroke(
                b_scr,
                tel.radius * 0.58 * zoom,
                Stroke::new(1.6 * zoom, border_col),
            );
            for &(px, py) in &tel.points {
                let ps = to_screen(px, py);
                painter.line_segment([b_scr, ps], Stroke::new(1.5 * zoom, border_col));
                painter.circle_filled(ps, 22.0 * progress * zoom, fill_col);
                painter.circle_stroke(ps, 22.0 * zoom, Stroke::new(1.6 * zoom, border_col));
            }
        }
        "fun_is_infinite_stare" => {
            painter.circle_filled(b_scr, tel.radius * progress * zoom, fill_col);
            painter.circle_stroke(b_scr, tel.radius * zoom, Stroke::new(2.2 * zoom, border_col));
            painter.circle_stroke(
                b_scr,
                tel.radius * 0.55 * zoom,
                Stroke::new(1.5 * zoom, Color32::from_rgba_unmultiplied(76, 201, 240, 191)),
            );
        }
        "sega_flash_double_ring" => {
            painter.circle_filled(t_scr, tel.radius * progress * zoom, fill_col);
            painter.circle_stroke(t_scr, tel.radius * zoom, Stroke::new(2.0 * zoom, border_col));
            painter.circle_stroke(
                t_scr,
                tel.radius * 0.52 * zoom,
                Stroke::new(1.8 * zoom, Color32::from_rgba_unmultiplied(76, 201, 240, 230)),
            );
        }
        "sega_screen_flash" | "eternal_laugh_ring" | "clone_ambush_ring" => {
            painter.circle_filled(t_scr, tel.radius * progress * zoom, fill_col);
            painter.circle_stroke(t_scr, tel.radius * zoom, Stroke::new(1.8 * zoom, border_col));
        }
        _ => {
            let rad = tel.radius * (0.65 + progress * 0.55) * zoom;
            painter.circle_stroke(b_scr, rad, Stroke::new(2.0 * zoom, border_col));
        }
    }
}

fn make_ambient_particles(center_x: f32, center_y: f32) -> Vec<AmbientParticle> {
    let mut ambient_particles = Vec::with_capacity(28);
    let mut rng = rand::thread_rng();
    for _ in 0..28 {
        let max_life = rng.gen_range(2.2..=4.0);
        ambient_particles.push(AmbientParticle {
            x: center_x + rng.gen_range(-260.0..=260.0),
            y: center_y + rng.gen_range(-160.0..=160.0),
            vx: rng.gen_range(-8.0..=8.0),
            vy: rng.gen_range(-18.0..=-4.0),
            size: rng.gen_range(1.2..=2.4),
            life: rng.gen_range(0.2..=max_life),
            max_life,
        });
    }
    ambient_particles
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("VOIDFALL")
            .with_inner_size([1280.0, 720.0])
            .with_min_inner_size([640.0, 360.0]),
        vsync: true,
        ..Default::default()
    };

    eframe::run_native(
        "VOIDFALL",
        options,
        Box::new(|cc| Ok(Box::new(VoidFallApp::new(cc)))),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn new_test_app() -> VoidFallApp {
        let initial_scale = 1280.0 / LOGICAL_WIDTH;
        let data = GameData::load_from_dir(".").expect("load game data");
        VoidFallApp {
            active_save_slot: 1,
            data,
            save: SaveData::default(),
            svg_cache: SvgCache::new(),
            audio: AudioEngine::new(),
            preloaded_svgs: true,
            screen: Screen::MainMenu,
            armory_tab: ArmoryTab::MetaUpgrades,
            selected_char_id: "vael".to_string(),
            selected_stage_id: "forgotten_forest".to_string(),
            save_feedback: None,
            load_feedback: None,
            sound_test_code: String::new(),
            sound_test_status: String::new(),
            dev_unlocked: false,
            dev_console_open: false,
            dev_password: String::new(),
            dev_password_err: String::new(),
            dev_world_idx: 0,
            dev_boss_idx: 0,
            dev_time_input: String::new(),
            dev_break_timer: None,
            arena: None,
            paused: false,
            pause_settings_open: false,
            last_frame_time: Instant::now(),
            shake_timer: 0.0,
            shake_intensity: 0.0,
            level_flash_timer: 0.0,
            majin_intro_started: false,
            majin_hp_bar_scale: 3.0,
            majin_close_primed: false,
            majin_close_unlocked: false,
            endless_intro_timer: None,
            kingdom_teaser_timer: None,
            chat_lines: Vec::new(),
            toast: None,
            majin_quote: None,
            ambient_particles: make_ambient_particles(800.0, 800.0),
            last_ui_scale: initial_scale,
            menu_col_h: 235.0 * initial_scale,
            settings_panel_h: 175.0 * initial_scale,
            results_panel_h: 145.0 * initial_scale,
            upgrade_modal_h: 215.0 * initial_scale,
            pause_panel_h: 130.0 * initial_scale,
        }
    }

    #[test]
    fn ambient_particles_stay_anchored_in_world_space() {
        let mut app = new_test_app();
        app.ambient_particles = vec![AmbientParticle {
            x: 820.0,
            y: 790.0,
            vx: 0.0,
            vy: 0.0,
            size: 2.0,
            life: 3.0,
            max_life: 3.0,
        }];

        // Player walks 60px right; particle stays near its world coordinate (not shifted by +60).
        app.step_ambient_particles(0.05, "forgotten_forest", 860.0, 800.0);
        assert!((app.ambient_particles[0].x - 820.0).abs() < 1.0);
        assert!((app.ambient_particles[0].y - 790.0).abs() < 1.0);
    }

    #[test]
    fn retry_preserves_hacker_majin_and_origin_x_encounters() {
        let mut app = new_test_app();

        // 1. Hacker retry preserves simulation_no_autospawn and secret_boss_id = h4ck3r
        app.start_hacker_run();
        if let Some(a) = &mut app.arena {
            a.finish_run(false, &mut app.save);
        }
        app.screen = Screen::Results;
        let summary = app.arena.as_ref().unwrap().last_summary.clone().unwrap();
        app.retry_last_run(&summary.character_id, &summary.stage_id);
        let a_hacker = app.arena.as_ref().unwrap();
        assert!(a_hacker.simulation_no_autospawn);
        assert!(a_hacker.is_hacker_fight);
        assert_eq!(a_hacker.secret_boss_id.as_deref(), Some("h4ck3r"));
        assert_eq!(a_hacker.pending_secret_boss.as_deref(), Some("h4ck3r"));

        // 2. Majin retry preserves simulation_no_autospawn and secret_boss_id = majin_sonic
        app.start_standard_run("vael", "endless_majin", true);
        if let Some(a) = &mut app.arena {
            a.finish_run(false, &mut app.save);
        }
        app.screen = Screen::Results;
        let summary = app.arena.as_ref().unwrap().last_summary.clone().unwrap();
        app.retry_last_run(&summary.character_id, &summary.stage_id);
        let a_majin = app.arena.as_ref().unwrap();
        assert!(a_majin.simulation_no_autospawn);
        assert_eq!(a_majin.stage_id, "endless_majin");
        assert_eq!(a_majin.secret_boss_id.as_deref(), Some("majin_sonic"));

        // 3. Origin X retry preserves simulation_no_autospawn and secret_boss_id = origin_x_majin
        app.start_standard_run("vael", "origin_x", true);
        if let Some(a) = &mut app.arena {
            a.finish_run(false, &mut app.save);
        }
        app.screen = Screen::Results;
        let summary = app.arena.as_ref().unwrap().last_summary.clone().unwrap();
        app.retry_last_run(&summary.character_id, &summary.stage_id);
        let a_ox = app.arena.as_ref().unwrap();
        assert!(a_ox.simulation_no_autospawn);
        assert_eq!(a_ox.stage_id, "origin_x");
        assert_eq!(a_ox.secret_boss_id.as_deref(), Some("origin_x_majin"));
    }

    #[test]
    fn majin_exit_lock_unlocks_only_on_ctrl_alt_d_then_ctrl_alt_o() {
        let mut app = new_test_app();

        // Non-Majin stage is never exit-locked
        app.start_standard_run("vael", "forgotten_forest", false);
        assert!(!app.is_majin_close_locked());

        // Majin stage starts locked
        app.start_standard_run("vael", "origin_x", true);
        assert!(app.is_majin_close_locked());

        // Ctrl+Alt+O alone does NOT unlock
        app.process_majin_and_dev_shortcuts(false, true);
        assert!(app.is_majin_close_locked());

        // Ctrl+Alt+D primes unlock (and triggers dev break) without opening dev console or unlocking yet
        app.process_majin_and_dev_shortcuts(true, false);
        assert!(!app.dev_console_open);
        assert!(app.majin_close_primed);
        assert!(app.is_majin_close_locked());

        // Ctrl+Alt+O after Ctrl+Alt+D unlocks closing
        app.process_majin_and_dev_shortcuts(false, true);
        assert!(!app.is_majin_close_locked());
        assert!(app.majin_close_unlocked);

        // Retrying resets the exit lock
        app.start_standard_run("vael", "endless_majin", true);
        assert!(app.is_majin_close_locked());
    }
}
