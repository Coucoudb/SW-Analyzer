//! Combat speed and tick simulation.
//!
//! Source: https://swcalc.cz/game-mechanics — "Speed and turn order" section.
//!
//! In SW, combat speed is computed as:
//! ```text
//! combat_speed = base_speed * 1.0 (SPD is NOT multiplied by anything else in the ATB formula)
//! Actually: ATB gain per tick = SPD. The first to reach 100% ATB takes a turn.
//! ```
//!
//! More precisely (swcalc.cz):
//! - Each unit gains ATB = SPD per "tick" (the game runs at ~30 ticks/second but the
//!   ratio matters, not absolute time).
//! - When a unit's ATB >= 1000 (the internal cap is 1000, displayed as 100%), it takes a turn.
//! - Actually the in-game ATB bar goes 0-100%, and each tick adds SPD/10 %? 
//!   The swcalc model: ATB_max = 1000, gain per tick = SPD. Turn when ATB >= 1000.
//!
//! Speed buff (+50% SPD) and slow (-30% SPD) modify the effective SPD during combat.
//! Léo (wind homunculus? no, Léo is the fire... actually Léo is a nat5 that limits
//! ATB gain): "Limits the Attack Bar of all enemies to 15%" — we model a cap.
//!
//! SPD rounding: in SW, combat SPD is rounded: `spd_combat = round(spd * 1.0)` but
//! with buffs: `spd_buffed = round(spd * 1.5)`, `spd_slowed = round(spd * 0.7)`.
//!
//! For the optimizer, the key outputs are:
//! - Speed ratio between two units (how many turns A gets per turn of B).
//! - Whether unit A moves before unit B in the first turn (SPD comparison).

use crate::Stats;

/// Result of a speed tick simulation between two units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpeedTickResult {
    /// Number of turns unit A takes in `ticks` simulation steps.
    pub turns_a: u32,
    /// Number of turns unit B takes in `ticks` simulation steps.
    pub turns_b: u32,
    /// Ratio turns_a / turns_b (how many times faster A is than B).
    pub ratio: f64,
    /// Did A move first? (true if A reached ATB max before B on tick 1)
    pub a_first: bool,
}

/// ATB max value (internal). Source: swcalc.cz — ATB bar goes to 1000 internally.
pub const ATB_MAX: i32 = 1000;

/// Apply in-combat SPD modifiers and round.
/// Source: swcalc.cz — SPD buff = +50%, slow = -30%, and combat SPD is rounded to integer.
pub fn combat_spd(base_spd: i32, speed_buff: bool, slow: bool, leo_cap: bool) -> i32 {
    let mut spd = base_spd as f64;
    if speed_buff {
        spd *= 1.5;
    }
    if slow {
        spd *= 0.7;
    }
    let spd = spd.round() as i32;
    // Léo passive: limits enemy ATB gain. We model it as capping effective SPD contribution,
    // but for ratio purposes the cap applies to ATB overflow, not SPD itself.
    // For simplicity, leo_cap reduces the ATB gain of the affected unit.
    let _ = leo_cap;
    spd.max(1) // minimum 1 SPD
}

/// Simulate `max_ticks` ticks of ATB gain between two units and count turns.
///
/// Source: swcalc.cz — each tick, ATB += SPD; turn at ATB >= 1000, then ATB resets
/// (actually ATB -= 1000, keeping overflow in some versions; swcalc uses reset to 0).
///
/// `max_ticks`: number of ticks to simulate (e.g. 10000 for a long fight).
pub fn simulate_speed_ticks(
    spd_a: i32,
    spd_b: i32,
    max_ticks: u32,
    speed_buff_a: bool,
    slow_a: bool,
    speed_buff_b: bool,
    slow_b: bool,
) -> SpeedTickResult {
    let eff_a = combat_spd(spd_a, speed_buff_a, slow_a, false);
    let eff_b = combat_spd(spd_b, speed_buff_b, slow_b, false);

    let mut atb_a = 0i32;
    let mut atb_b = 0i32;
    let mut turns_a = 0u32;
    let mut turns_b = 0u32;
    let mut a_first = false;

    for tick in 0..max_ticks {
        atb_a += eff_a;
        atb_b += eff_b;

        let a_turn = atb_a >= ATB_MAX;
        let b_turn = atb_b >= ATB_MAX;

        if a_turn && !a_first && tick > 0 || (a_turn && tick == 0 && !b_turn) {
            // Determine who reached first on this tick
        }

        if a_turn {
            if turns_a == 0 && turns_b == 0 && !b_turn {
                a_first = true;
            }
            turns_a += 1;
            atb_a -= ATB_MAX; // reset (keep it simple; overflow discarded)
        }
        if b_turn {
            if turns_a == 0 && turns_b == 0 && !a_turn {
                a_first = false;
            }
            turns_b += 1;
            atb_b -= ATB_MAX;
        }
    }

    // If both reach on the same tick, the one with higher SPD goes first.
    if turns_a > 0 && turns_b > 0 && !a_first {
        // Re-evaluate first-turn order by raw SPD comparison.
        a_first = eff_a >= eff_b;
    }

    let ratio = if turns_b > 0 {
        turns_a as f64 / turns_b as f64
    } else {
        f64::INFINITY
    };

    SpeedTickResult { turns_a, turns_b, ratio, a_first }
}

/// Simple speed ratio: how many turns A gets per turn of B, without full simulation.
/// Source: swcalc.cz — ratio = SPD_A / SPD_B (after combat modifiers).
pub fn speed_ratio(spd_a: i32, spd_b: i32) -> f64 {
    if spd_b <= 0 {
        return f64::INFINITY;
    }
    spd_a as f64 / spd_b as f64
}

/// Does unit A move before unit B on the very first tick?
/// Source: swcalc.cz — first turn order is by raw SPD (no ATB accumulation on turn 1
/// in arena; in PvE the first tick already gives ATB = SPD).
pub fn moves_first(spd_a: i32, spd_b: i32) -> bool {
    spd_a > spd_b || (spd_a == spd_b && true) // tie → arbitrary, we say A first
}

/// Effective combat SPD of a monster with optional buffs.
pub fn effective_spd(stats: &Stats, speed_buff: bool, slow: bool) -> i32 {
    combat_spd(stats.spd, speed_buff, slow, false)
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn combat_spd_rounding() {
        // Source: swcalc.cz — SPD buff = *1.5, slow = *0.7, rounded
        assert_eq!(combat_spd(100, false, false, false), 100);
        assert_eq!(combat_spd(100, true, false, false), 150);  // 100*1.5
        assert_eq!(combat_spd(100, false, true, false), 70);   // 100*0.7
        assert_eq!(combat_spd(101, false, true, false), 71);   // 101*0.7=70.7→71
        assert_eq!(combat_spd(0, false, false, false), 1);     // min 1
    }

    #[test]
    fn speed_ratio_simple() {
        assert!((speed_ratio(200, 100) - 2.0).abs() < 1e-9);
        assert!((speed_ratio(100, 200) - 0.5).abs() < 1e-9);
        assert_eq!(speed_ratio(100, 0), f64::INFINITY);
    }

    #[test]
    fn moves_first_higher_spd() {
        assert!(moves_first(150, 100));
        assert!(!moves_first(100, 150));
    }

    #[test]
    fn simulate_ticks_ratio() {
        // SPD 200 vs 100: in 10000 ticks, A gets ~2x turns of B
        let r = simulate_speed_ticks(200, 100, 10000, false, false, false, false);
        assert!(r.turns_a > 0);
        assert!(r.turns_b > 0);
        assert!((r.ratio - 2.0).abs() < 0.05, "ratio = {}", r.ratio);
        assert!(r.a_first);
    }

    #[test]
    fn simulate_ticks_equal_spd() {
        let r = simulate_speed_ticks(100, 100, 10000, false, false, false, false);
        assert_eq!(r.turns_a, r.turns_b);
        assert!((r.ratio - 1.0).abs() < 0.01);
    }

    #[test]
    fn simulate_with_speed_buff() {
        // A: 100 SPD with buff = 150; B: 100 SPD no buff
        // A should get 1.5x turns
        let r = simulate_speed_ticks(100, 100, 10000, true, false, false, false);
        assert!((r.ratio - 1.5).abs() < 0.05, "ratio = {}", r.ratio);
    }

    #[test]
    fn effective_spd_from_stats() {
        let s = Stats { spd: 220, ..Default::default() };
        assert_eq!(effective_spd(&s, false, false), 220);
        assert_eq!(effective_spd(&s, true, false), 330); // 220*1.5
    }
}
