use std::collections::HashMap;
use std::f32::consts::TAU;
use std::fs::File;
use std::io::BufReader;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use rand::Rng;
use rodio::buffer::SamplesBuffer;
use rodio::{Decoder, OutputStream, OutputStreamHandle, Sink, Source};
use voidfall::data::GameData;

const SAMPLE_RATE: u32 = 22_050;
const MAX_CONCURRENT_SFX: usize = 16;
const MUSIC_AMBIENT_MULT: f32 = 0.48;
const MUSIC_TRACK_MULT: f32 = 0.62;
const SFX_BASE_MULT: f32 = 0.62;

#[derive(Clone)]
struct DecodedTrack {
    samples: Arc<Vec<f32>>,
    channels: u16,
    sample_rate: u32,
    loop_start_idx: usize,
    end_idx: usize,
}

struct EndlessLoopSource {
    track: DecodedTrack,
    pos: usize,
}

impl Iterator for EndlessLoopSource {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if self.track.samples.is_empty() || self.track.end_idx == 0 {
            return None;
        }
        if self.pos >= self.track.end_idx {
            self.pos = self.track.loop_start_idx;
        }
        let sample = self.track.samples[self.pos];
        self.pos += 1;
        Some(sample)
    }
}

impl Source for EndlessLoopSource {
    fn current_frame_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> u16 {
        self.track.channels
    }

    fn sample_rate(&self) -> u32 {
        self.track.sample_rate
    }

    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

/// Pure-Rust audio engine powered by `rodio` for VoidFall music & procedural retro-arcane SFX.
pub struct AudioEngine {
    _stream: Option<OutputStream>,
    handle: Option<OutputStreamHandle>,
    music_sink: Option<Sink>,
    sfx_sinks: Vec<Sink>,
    sfx_bank: HashMap<String, Arc<Vec<f32>>>,
    ambient_bank: HashMap<String, Arc<Vec<f32>>>,
    endless_track: Option<DecodedTrack>,
    origin_x_track: Option<DecodedTrack>,
    current_music_key: String,
    master_vol: f32,
    music_vol: f32,
    sfx_vol: f32,
    last_sfx_time: HashMap<String, Instant>,
    asset_root: PathBuf,
}

impl Default for AudioEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl AudioEngine {
    pub fn new() -> Self {
        let (_stream, handle) = match OutputStream::try_default() {
            Ok((s, h)) => (Some(s), Some(h)),
            Err(_) => (None, None),
        };

        let mut engine = Self {
            _stream,
            handle,
            music_sink: None,
            sfx_sinks: Vec::new(),
            sfx_bank: HashMap::new(),
            ambient_bank: HashMap::new(),
            endless_track: None,
            origin_x_track: None,
            current_music_key: String::new(),
            master_vol: 0.85,
            music_vol: 0.65,
            sfx_vol: 0.85,
            last_sfx_time: HashMap::new(),
            asset_root: GameData::resolve_project_root(),
        };
        engine.build_sfx_bank();
        engine
    }

    fn music_volume(&self) -> f32 {
        let mult = if matches!(self.current_music_key.as_str(), "endless_majin" | "origin_x") {
            MUSIC_TRACK_MULT
        } else {
            MUSIC_AMBIENT_MULT
        };
        self.master_vol * self.music_vol * mult
    }

    pub fn set_volumes(&mut self, master: f32, music: f32, sfx: f32) {
        self.master_vol = master.clamp(0.0, 1.0);
        self.music_vol = music.clamp(0.0, 1.0);
        self.sfx_vol = sfx.clamp(0.0, 1.0);
        if let Some(sink) = &self.music_sink {
            sink.set_volume(self.music_volume());
        }
    }

    pub fn play_sfx(&mut self, name: &str, pitch_jitter: f32) {
        let Some(handle) = &self.handle else {
            return;
        };
        let key = if name == "boss_warn" {
            "boss_spawn"
        } else {
            name
        };
        let Some(samples) = self.sfx_bank.get(key) else {
            return;
        };

        // Light rate-limit on high-frequency combat/pickup SFX to keep mix clean.
        let now = Instant::now();
        if matches!(
            key,
            "hit" | "xp_pickup" | "bolt" | "slash" | "dash" | "explosion"
        ) {
            if let Some(prev) = self.last_sfx_time.get(key) {
                if now.duration_since(*prev) < Duration::from_millis(28) {
                    return;
                }
            }
        }
        self.last_sfx_time.insert(key.to_string(), now);

        self.sfx_sinks.retain(|s| !s.empty());
        if self.sfx_sinks.len() >= MAX_CONCURRENT_SFX {
            return;
        }

        let Ok(sink) = Sink::try_new(handle) else {
            return;
        };
        let mut rng = rand::thread_rng();
        let pitch = if pitch_jitter > 0.0 {
            (1.0 + rng.gen_range(-pitch_jitter..=pitch_jitter)).max(0.5)
        } else {
            1.0
        };
        let poly_scale = 1.0 / (1.0 + (self.sfx_sinks.len() as f32) * 0.08);
        sink.set_volume(self.master_vol * self.sfx_vol * SFX_BASE_MULT * poly_scale);
        sink.set_speed(pitch);
        let buf = SamplesBuffer::new(1, SAMPLE_RATE, samples.as_ref().clone());
        sink.append(buf);
        self.sfx_sinks.push(sink);
    }

    pub fn start_ambient_music(&mut self, stage_id: &str) {
        let key = if stage_id.is_empty() {
            "ambient_default".to_string()
        } else {
            format!("ambient_{stage_id}")
        };
        if self.current_music_key == key {
            if let Some(sink) = &self.music_sink {
                if !sink.empty() {
                    sink.play();
                    return;
                }
            }
        }

        self.stop_music();
        let Some(handle) = &self.handle else {
            return;
        };

        let samples = self
            .ambient_bank
            .entry(key.clone())
            .or_insert_with(|| Arc::new(synth_ambient_loop(stage_id)))
            .clone();

        let Ok(sink) = Sink::try_new(handle) else {
            return;
        };
        self.current_music_key = key.clone();
        sink.set_volume(self.music_volume());
        let buf = SamplesBuffer::new(1, SAMPLE_RATE, samples.as_ref().clone()).repeat_infinite();
        sink.append(buf);
        self.music_sink = Some(sink);
    }

    /// Plays `assets/audio/music/endless_majin.ogg` at `0.95x` speed,
    /// cutting off the last `4.5s` and looping back to `2.0s`.
    pub fn start_endless_majin_music(&mut self) {
        if self.endless_track.is_none() {
            self.endless_track =
                self.load_ogg_track("assets/audio/music/endless_majin.ogg", 2.0, 4.5);
        }
        let track = self.endless_track.clone();
        self.start_looped_track("endless_majin", track, 0.95);
    }

    /// Plays `assets/audio/music/OriginX.ogg` in a continuous loop.
    pub fn start_origin_x_music(&mut self) {
        if self.origin_x_track.is_none() {
            self.origin_x_track = self.load_ogg_track("assets/audio/music/OriginX.ogg", 0.0, 0.0);
        }
        let track = self.origin_x_track.clone();
        self.start_looped_track("origin_x", track, 1.0);
    }

    /// Plays the appropriate Majin soundtrack (`OriginX.ogg` on `origin_x`, `endless_majin.ogg` on `endless_majin`).
    pub fn start_majin_stage_music(&mut self, stage_id: &str) {
        let root = voidfall::data::GameData::resolve_project_root();
        let ox_laugh = root.join("assets/audio/sfx/origin-x-laugh.mp3");
        let majin_laugh = root.join("assets/audio/sfx/sonic-exe-laugh.mp3");
        let laugh_path = if stage_id == "origin_x" && ox_laugh.is_file() {
            ox_laugh
        } else {
            majin_laugh
        };
        if laugh_path.is_file() {
            if let Ok(file) = std::fs::File::open(&laugh_path) {
                if let Ok(dec) = rodio::Decoder::new(std::io::BufReader::new(file)) {
                    if let Some(handle) = &self.handle {
                        if let Ok(sink) = rodio::Sink::try_new(handle) {
                            sink.set_volume(self.master_vol * self.sfx_vol * SFX_BASE_MULT);
                            sink.set_speed(if stage_id == "origin_x" { 0.82 } else { 0.95 });
                            sink.append(dec);
                            sink.detach();
                        }
                    }
                }
            }
        } else {
            self.play_sfx("boss_spawn", if stage_id == "origin_x" { 0.06 } else { 0.0 });
        }
        if stage_id == "origin_x" {
            self.start_origin_x_music();
        } else {
            self.start_endless_majin_music();
        }
    }

    fn start_looped_track(&mut self, key: &str, track: Option<DecodedTrack>, speed: f32) {
        if self.current_music_key == key {
            if let Some(sink) = &self.music_sink {
                if !sink.empty() {
                    sink.play();
                    return;
                }
            }
        }

        self.stop_music();
        let Some(track) = track else {
            // Fallback to intense boss synth if the file is missing or unplayable.
            self.start_ambient_music("boss");
            return;
        };

        let Some(handle) = &self.handle else {
            return;
        };
        let Ok(sink) = Sink::try_new(handle) else {
            return;
        };

        sink.set_speed(speed);
        self.current_music_key = key.to_string();
        sink.set_volume(self.music_volume());
        sink.append(EndlessLoopSource { track, pos: 0 });
        self.music_sink = Some(sink);
    }

    pub fn set_music_paused(&self, paused: bool) {
        if let Some(sink) = &self.music_sink {
            if paused {
                sink.pause();
            } else {
                sink.play();
            }
        }
    }

    pub fn stop_music(&mut self) {
        if let Some(sink) = self.music_sink.take() {
            sink.stop();
        }
        self.current_music_key.clear();
    }

    fn load_ogg_track(
        &self,
        rel_path: &str,
        loop_start_sec: f64,
        cut_end_sec: f64,
    ) -> Option<DecodedTrack> {
        let ogg_path = self.asset_root.join(rel_path);
        let file = File::open(&ogg_path).ok()?;
        let decoder = Decoder::new(BufReader::new(file)).ok()?;
        let channels = decoder.channels().max(1);
        let sample_rate = decoder.sample_rate().max(1);
        let mut samples: Vec<f32> = decoder
            .convert_samples::<f32>()
            .map(|s| if s.abs() > 1.0 { soft_clip(s) } else { s })
            .collect();
        if samples.is_empty() {
            return None;
        }

        let ch = channels as usize;
        let total_frames = samples.len() / ch;
        let len_sec = total_frames as f64 / sample_rate as f64;

        let (loop_start_frame, end_frame) =
            if (loop_start_sec > 0.0 || cut_end_sec > 0.0) && len_sec > loop_start_sec + cut_end_sec
            {
                let start = (loop_start_sec * sample_rate as f64).round() as usize;
                let end = ((len_sec - cut_end_sec) * sample_rate as f64).round() as usize;
                (start.min(end), end.min(total_frames))
            } else {
                (0, total_frames)
            };

        // Smooth the loop boundary to prevent clicks/pops on wrap-around.
        let fade_frames = (sample_rate as usize / 25).max(1);
        if loop_start_frame >= fade_frames && end_frame > loop_start_frame + fade_frames {
            for f in 0..fade_frames {
                let t = f as f32 / fade_frames as f32;
                let end_f = end_frame - fade_frames + f;
                let pre_f = loop_start_frame - fade_frames + f;
                for c in 0..ch {
                    let a = samples[end_f * ch + c];
                    let b = samples[pre_f * ch + c];
                    samples[end_f * ch + c] = lerpf(a, b, t);
                }
            }
        } else {
            let edge_frames = (sample_rate as usize / 100).max(1);
            if end_frame > loop_start_frame + edge_frames * 2 {
                for f in 0..edge_frames {
                    let gain = f as f32 / edge_frames as f32;
                    for c in 0..ch {
                        samples[(loop_start_frame + f) * ch + c] *= gain;
                        samples[(end_frame - 1 - f) * ch + c] *= gain;
                    }
                }
            }
        }

        Some(DecodedTrack {
            samples: Arc::new(samples),
            channels,
            sample_rate,
            loop_start_idx: loop_start_frame * ch,
            end_idx: end_frame * ch,
        })
    }

    fn build_sfx_bank(&mut self) {
        self.sfx_bank.insert(
            "ui_click".to_string(),
            Arc::new(synth_chime(980.0, 1320.0, 0.045, 0.18)),
        );
        self.sfx_bank
            .insert("slash".to_string(), Arc::new(synth_whoosh(0.11, 0.28)));
        self.sfx_bank.insert(
            "bolt".to_string(),
            Arc::new(synth_chime(720.0, 340.0, 0.08, 0.20)),
        );
        self.sfx_bank.insert(
            "hit".to_string(),
            Arc::new(synth_punch(170.0, 58.0, 0.065, 0.24)),
        );
        self.sfx_bank.insert(
            "player_hurt".to_string(),
            Arc::new(synth_punch(130.0, 42.0, 0.18, 0.38)),
        );
        self.sfx_bank.insert(
            "xp_pickup".to_string(),
            Arc::new(synth_chime(880.0, 1480.0, 0.06, 0.16)),
        );
        self.sfx_bank.insert(
            "level_up".to_string(),
            Arc::new(synth_arpeggio(&[440.0, 554.37, 659.25, 880.0], 0.075, 0.28)),
        );
        self.sfx_bank
            .insert("dash".to_string(), Arc::new(synth_whoosh(0.13, 0.24)));
        self.sfx_bank.insert(
            "explosion".to_string(),
            Arc::new(synth_punch(110.0, 32.0, 0.26, 0.42)),
        );
        self.sfx_bank.insert(
            "boss_spawn".to_string(),
            Arc::new(synth_arpeggio(&[110.0, 103.8, 98.0, 73.4], 0.18, 0.38)),
        );
    }
}

fn lerpf(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn soft_clip(x: f32) -> f32 {
    x.tanh()
}

fn synth_chime(freq_start: f32, freq_end: f32, duration: f32, gain: f32) -> Vec<f32> {
    let count = ((SAMPLE_RATE as f32 * duration) as usize).max(1);
    let mut out = Vec::with_capacity(count);
    let mut phase = 0.0f32;
    for i in 0..count {
        let t = i as f32 / count as f32;
        let freq = lerpf(freq_start, freq_end, 1.0 - (1.0 - t).powi(2));
        phase += TAU * freq / SAMPLE_RATE as f32;
        let sample = phase.sin() * 0.68
            + (phase * 2.0).sin() * 0.20
            + (phase * 3.0).sin() * 0.08 * (-t * 8.0).exp()
            + (phase * 4.0).sin() * 0.04 * (-t * 10.0).exp();
        let attack = (t / 0.06).min(1.0);
        let tail = ((1.0 - t) / 0.08).min(1.0);
        let env = attack * tail * (-t * 5.0).exp() * gain;
        out.push(soft_clip(sample * env).clamp(-1.0, 1.0));
    }
    out
}

fn synth_punch(freq_start: f32, freq_end: f32, duration: f32, gain: f32) -> Vec<f32> {
    let count = ((SAMPLE_RATE as f32 * duration) as usize).max(1);
    let mut out = Vec::with_capacity(count);
    let mut phase = 0.0f32;
    let mut lp_noise = 0.0f32;
    let mut rng = rand::thread_rng();
    for i in 0..count {
        let t = i as f32 / count as f32;
        let freq = lerpf(freq_start, freq_end, t.powf(0.42));
        phase += TAU * freq / SAMPLE_RATE as f32;
        let body = phase.sin() * 0.78 + (phase * 0.5).sin() * 0.22;
        lp_noise = lerpf(lp_noise, rng.gen_range(-1.0..=1.0), 0.35);
        let transient = lp_noise * (-t * 24.0).exp() * 0.35;
        let attack = (t / 0.03).min(1.0);
        let tail = ((1.0 - t) / 0.08).min(1.0);
        let env = attack * tail * (-t * 5.5).exp() * gain;
        out.push(soft_clip((body + transient) * env).clamp(-1.0, 1.0));
    }
    out
}

fn synth_whoosh(duration: f32, gain: f32) -> Vec<f32> {
    let count = ((SAMPLE_RATE as f32 * duration) as usize).max(1);
    let mut out = Vec::with_capacity(count);
    let mut lp1 = 0.0f32;
    let mut lp2 = 0.0f32;
    let mut phase = 0.0f32;
    let mut rng = rand::thread_rng();
    for i in 0..count {
        let t = i as f32 / count as f32;
        let white = rng.gen_range(-1.0..=1.0);
        let cutoff = lerpf(0.28, 0.05, t);
        lp1 = lerpf(lp1, white, cutoff);
        lp2 = lerpf(lp2, lp1, cutoff);
        phase += TAU * lerpf(400.0, 150.0, t) / SAMPLE_RATE as f32;
        let sample = lp2 * 0.75 + phase.sin() * 0.25;
        let env = (t * std::f32::consts::PI).sin() * (-t * 1.8).exp() * gain;
        out.push(soft_clip(sample * env).clamp(-1.0, 1.0));
    }
    out
}

fn synth_arpeggio(freqs: &[f32], step_dur: f32, gain: f32) -> Vec<f32> {
    let step_samples = ((SAMPLE_RATE as f32 * step_dur) as usize).max(1);
    let mut out = Vec::with_capacity(step_samples * freqs.len());
    let mut phase = 0.0f32;
    for &f in freqs {
        for i in 0..step_samples {
            let t = i as f32 / step_samples as f32;
            phase += TAU * f / SAMPLE_RATE as f32;
            let tri = (phase * 2.0).sin().asin() * (2.0 / std::f32::consts::PI);
            let sample = phase.sin() * 0.72 + tri * 0.22;
            let attack = (t / 0.08).min(1.0);
            let release = ((1.0 - t) / 0.12).min(1.0);
            let env = attack * release * (-t * 2.2).exp() * gain;
            out.push(soft_clip(sample * env).clamp(-1.0, 1.0));
        }
    }
    out
}

fn synth_ambient_loop(stage_id: &str) -> Vec<f32> {
    let duration = 8.0f32;
    let count = (SAMPLE_RATE as f32 * duration) as usize;
    let mut out = Vec::with_capacity(count);

    let mut bass_roots = [110.0f32, 87.31, 98.0, 82.41];
    let mut arp_patterns = [
        [220.0f32, 261.63, 329.63, 392.0, 329.63, 261.63, 220.0, 196.0],
        [174.61, 220.0, 261.63, 349.23, 261.63, 220.0, 174.61, 164.81],
        [196.0, 246.94, 293.66, 392.0, 293.66, 246.94, 196.0, 174.61],
        [164.81, 196.0, 246.94, 329.63, 246.94, 196.0, 164.81, 146.83],
    ];
    let mut arp_rate = 4.0f32;
    let mut bass_rate = 4.0f32;
    let mut pad_gain = 0.26f32;

    if stage_id == "boss" {
        bass_roots = [73.42, 73.42, 87.31, 69.30];
        arp_patterns = [
            [293.66, 349.23, 440.0, 554.37, 440.0, 349.23, 293.66, 277.18],
            [293.66, 440.0, 587.33, 554.37, 440.0, 349.23, 293.66, 220.0],
            [349.23, 440.0, 523.25, 698.46, 523.25, 440.0, 349.23, 329.63],
            [277.18, 349.23, 440.0, 554.37, 440.0, 349.23, 277.18, 220.0],
        ];
        arp_rate = 10.0;
        bass_rate = 8.0;
        pad_gain = 0.34;
    } else if stage_id.contains("thorn") || stage_id.contains("forest") {
        bass_roots = [82.41, 98.0, 110.0, 92.50];
        arp_patterns = [
            [164.81, 196.0, 246.94, 329.63, 293.66, 246.94, 196.0, 164.81],
            [196.0, 246.94, 293.66, 392.0, 293.66, 246.94, 196.0, 185.0],
            [220.0, 261.63, 329.63, 440.0, 329.63, 261.63, 220.0, 196.0],
            [185.0, 220.0, 277.18, 369.99, 277.18, 220.0, 185.0, 164.81],
        ];
        arp_rate = 3.0;
    } else if stage_id.contains("glacial")
        || stage_id.contains("frost")
        || stage_id.contains("frozen")
        || stage_id.contains("ice")
    {
        bass_roots = [69.30, 82.41, 92.50, 77.78];
        arp_patterns = [
            [277.18, 329.63, 415.30, 554.37, 415.30, 329.63, 277.18, 246.94],
            [329.63, 415.30, 493.88, 659.25, 493.88, 415.30, 329.63, 277.18],
            [369.99, 440.0, 554.37, 739.99, 554.37, 440.0, 369.99, 329.63],
            [311.13, 369.99, 466.16, 622.25, 466.16, 369.99, 311.13, 277.18],
        ];
        arp_rate = 4.0;
    } else if stage_id.contains("ember")
        || stage_id.contains("ash")
        || stage_id.contains("crimson")
        || stage_id.contains("volcanic")
        || stage_id.contains("temple")
    {
        bass_roots = [87.31, 92.50, 77.78, 87.31];
        arp_patterns = [
            [174.61, 185.0, 261.63, 349.23, 261.63, 185.0, 174.61, 155.56],
            [185.0, 233.08, 277.18, 369.99, 277.18, 233.08, 185.0, 174.61],
            [155.56, 196.0, 233.08, 311.13, 233.08, 196.0, 155.56, 138.59],
            [174.61, 207.65, 261.63, 349.23, 261.63, 207.65, 174.61, 155.56],
        ];
        arp_rate = 6.0;
        bass_rate = 6.0;
    }

    let mut arp_phase = 0.0f32;
    let mut lp_pulse = 0.0f32;
    for i in 0..count {
        let t = i as f32 / SAMPLE_RATE as f32;
        let bar = ((t / 2.0) as usize) % bass_roots.len();
        let bar_t = (t % 2.0) / 2.0;
        let root = bass_roots[bar];

        let bass_pulse = 0.55 + 0.45 * (-(t * bass_rate).fract() * 3.5).exp();
        let bass_f = root * 0.5;
        let bass_a = (TAU * (bass_f - 0.35) * t).sin();
        let bass_b = (TAU * (bass_f + 0.35) * t).sin();
        let bass = (bass_a + bass_b) * 0.5 * 0.36 * bass_pulse;

        let lfo = 0.5 + 0.5 * (TAU * t * 0.25).sin();
        let raw_pulse = (TAU * root * t).sin() * 0.55
            + (TAU * root * 1.5 * t).sin() * 0.30
            + (TAU * root * 1.189 * t).sin() * 0.15;
        lp_pulse = lerpf(lp_pulse, raw_pulse, lerpf(0.08, 0.24, lfo));
        let bar_env = (bar_t / 0.06).min(1.0) * ((1.0 - bar_t) / 0.06).min(1.0);
        let pad = lp_pulse * pad_gain * (0.65 + 0.35 * bar_env);

        let step = ((t * arp_rate) as usize) % 8;
        let step_t = (t * arp_rate).fract();
        let arp_freq = arp_patterns[bar][step];
        arp_phase += TAU * arp_freq / SAMPLE_RATE as f32;
        let arp_attack = (step_t / 0.06).min(1.0);
        let arp_env = arp_attack * (-step_t * 4.2).exp();
        let arp = (arp_phase.sin() * 0.78 + (arp_phase * 2.0).sin() * 0.16) * 0.20 * arp_env;

        let mix = (bass + pad + arp) * 0.78;
        out.push(soft_clip(mix).clamp(-1.0, 1.0));
    }

    // Short fade-in/fade-out at loop boundaries to prevent clicks on repeat_infinite().
    let edge = (SAMPLE_RATE as usize / 50).min(out.len() / 4);
    for i in 0..edge {
        let gain = i as f32 / edge as f32;
        out[i] *= gain;
        let tail = out.len() - 1 - i;
        out[tail] *= gain;
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn majin_and_origin_x_ogg_tracks_decode() {
        let engine = AudioEngine::new();
        let endless = engine
            .load_ogg_track("assets/audio/music/endless_majin.ogg", 2.0, 4.5)
            .expect("endless_majin.ogg should decode");
        assert!(!endless.samples.is_empty());
        assert!(endless.end_idx > endless.loop_start_idx);

        let origin_x = engine
            .load_ogg_track("assets/audio/music/OriginX.ogg", 0.0, 0.0)
            .expect("OriginX.ogg should decode");
        assert!(!origin_x.samples.is_empty());
        assert_eq!(origin_x.loop_start_idx, 0);
        assert_eq!(origin_x.end_idx, origin_x.samples.len());
    }
}
