/// Wave evaluation output for the enemy spawn director.
#[derive(Debug, Clone, PartialEq)]
pub struct WaveEval {
    pub spawn_count: i32,
    pub elite_chance: f32,
    pub hp_mult: f32,
    pub speed_mult: f32,
    pub boss_trigger: String,
}

/// Evaluates wave pacing, enemy scaling, elite probability, and boss triggers at 180s, 360s, and 600s.
///
/// `triggered_bosses` tracks `[180s, 360s, 600s]` so each boss is triggered once per run.
pub fn evaluate_wave(
    elapsed_sec: f32,
    active_enemies: i32,
    max_enemies: i32,
    triggered_bosses: &mut [bool; 3],
) -> WaveEval {
    let t = elapsed_sec.max(0.0);
    let minutes = t / 60.0;

    let hp_mult = 1.0 + minutes * 0.10 + minutes * minutes * 0.015;
    let speed_mult = (1.0 + minutes * 0.035).min(1.45);

    let elite_chance = if t < 60.0 {
        0.0
    } else {
        (0.03 + (minutes - 1.0) * 0.025).clamp(0.0, 0.25)
    };

    let desired_batch = ((2.0 + minutes * 3.0 + minutes * minutes * 0.12) * 0.75).round() as i32;
    let available_slots = (max_enemies - active_enemies).max(0);
    let spawn_count = desired_batch.min(available_slots);

    let boss_trigger = if t >= 600.0 && !triggered_bosses[2] {
        triggered_bosses[2] = true;
        "archon_of_ashes".to_string()
    } else if t >= 360.0 && !triggered_bosses[1] {
        triggered_bosses[1] = true;
        "void_harbinger".to_string()
    } else if t >= 180.0 && !triggered_bosses[0] {
        triggered_bosses[0] = true;
        "void_harbinger".to_string()
    } else {
        String::new()
    };

    WaveEval {
        spawn_count,
        elite_chance,
        hp_mult,
        speed_mult,
        boss_trigger,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wave_respects_max_enemies_cap() {
        let mut bosses = [false; 3];
        let eval = evaluate_wave(120.0, 48, 50, &mut bosses);
        assert_eq!(eval.spawn_count, 2);
        assert!(eval.boss_trigger.is_empty());
    }

    #[test]
    fn boss_triggers_once_at_180_360_600() {
        let mut bosses = [false; 3];

        let e1 = evaluate_wave(179.0, 0, 50, &mut bosses);
        assert!(e1.boss_trigger.is_empty());

        let e2 = evaluate_wave(180.0, 0, 50, &mut bosses);
        assert_eq!(e2.boss_trigger, "void_harbinger");

        let e3 = evaluate_wave(185.0, 0, 50, &mut bosses);
        assert!(e3.boss_trigger.is_empty());

        let e4 = evaluate_wave(360.0, 0, 50, &mut bosses);
        assert_eq!(e4.boss_trigger, "void_harbinger");

        let e5 = evaluate_wave(600.0, 0, 50, &mut bosses);
        assert_eq!(e5.boss_trigger, "archon_of_ashes");

        let e6 = evaluate_wave(610.0, 0, 50, &mut bosses);
        assert!(e6.boss_trigger.is_empty());
    }

    #[test]
    fn scaling_increases_with_time() {
        let mut bosses = [false; 3];
        let early = evaluate_wave(30.0, 0, 100, &mut bosses);
        let late = evaluate_wave(420.0, 0, 100, &mut bosses);
        assert!(late.hp_mult > early.hp_mult);
        assert!(late.speed_mult > early.speed_mult);
        assert!(late.elite_chance > early.elite_chance);
    }

    #[test]
    fn wave_pacing_milestones() {
        let mut bosses = [false; 3];

        let t0 = evaluate_wave(0.0, 0, 100, &mut bosses);
        assert_eq!(t0.spawn_count, 2);
        assert!((t0.hp_mult - 1.0).abs() < 1e-4);
        assert!((t0.speed_mult - 1.0).abs() < 1e-4);

        let t90 = evaluate_wave(90.0, 0, 100, &mut bosses);
        assert!((6..=8).contains(&t90.spawn_count));
        assert!(t90.elite_chance > 0.03);

        let t180 = evaluate_wave(180.0, 0, 100, &mut bosses);
        assert!((11..=14).contains(&t180.spawn_count));
        assert!((t180.hp_mult - 1.435).abs() < 0.05);
        assert!((t180.speed_mult - 1.105).abs() < 0.02);

        let t360 = evaluate_wave(360.0, 0, 100, &mut bosses);
        assert!((22..=26).contains(&t360.spawn_count));
        assert!((t360.hp_mult - 2.14).abs() < 0.05);
        assert!((t360.speed_mult - 1.21).abs() < 0.02);
    }
}
