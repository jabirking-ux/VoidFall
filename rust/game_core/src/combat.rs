/// Result of a single damage calculation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DamageResult {
    pub damage: f32,
    pub is_crit: bool,
}

/// Computes final damage with critical hit roll, shielded front-hit reduction, and armor mitigation.
///
/// `rng_roll` must be in `[0.0, 1.0)`.
pub fn compute_damage(
    base_damage: f32,
    crit_chance: f32,
    crit_mult: f32,
    target_armor: f32,
    is_shielded: bool,
    hit_from_front: bool,
    rng_roll: f32,
) -> DamageResult {
    if base_damage <= 0.0 {
        return DamageResult {
            damage: 0.0,
            is_crit: false,
        };
    }

    let clamped_crit = crit_chance.clamp(0.0, 1.0);
    let is_crit = clamped_crit > 0.0 && rng_roll < clamped_crit;
    let mut dmg = if is_crit {
        base_damage * crit_mult.max(1.0)
    } else {
        base_damage
    };

    if is_shielded && hit_from_front {
        dmg *= 0.5;
    }

    let armor = target_armor.max(0.0);
    dmg = (dmg - armor).max(1.0);

    DamageResult {
        damage: dmg,
        is_crit,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn non_crit_with_armor() {
        let res = compute_damage(20.0, 0.1, 2.0, 3.0, false, false, 0.5);
        assert!(!res.is_crit);
        assert!((res.damage - 17.0).abs() < 1e-5);
    }

    #[test]
    fn crit_applies_multiplier_before_mitigation() {
        let res = compute_damage(20.0, 0.25, 2.0, 4.0, false, false, 0.1);
        assert!(res.is_crit);
        assert!((res.damage - 36.0).abs() < 1e-5);
    }

    #[test]
    fn shielded_front_hit_reduces_damage_by_half() {
        let front = compute_damage(20.0, 0.0, 2.0, 2.0, true, true, 0.9);
        let back = compute_damage(20.0, 0.0, 2.0, 2.0, true, false, 0.9);
        assert!((front.damage - 8.0).abs() < 1e-5);
        assert!((back.damage - 18.0).abs() < 1e-5);
    }

    #[test]
    fn minimum_damage_floor_is_one_for_positive_base() {
        let res = compute_damage(5.0, 0.0, 1.5, 50.0, true, true, 0.5);
        assert!((res.damage - 1.0).abs() < 1e-5);
    }
}
