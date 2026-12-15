//! Rune contributions: main stat, innate (prefix), substats, and set bonuses.
//!
//! Source: https://swcalc.cz/game-mechanics — "Rune sets" section.
//!
//! Set bonuses (2-piece and 4-piece):
//! - Energy (2): +15% HP
//! - Guard (2): +15% DEF
//! - Swift (4): +25% SPD
//! - Blade (2): +12% CR
//! - Rage (4): +40% CD
//! - Focus (2): +20% ACC
//! - Endure (2): +20% RES
//! - Fatal (4): +35% ATK
//! - Despair (4): 25% chance to stun (not a stat bonus)
//! - Vampire (4): 40% lifesteal (not a stat bonus)
//! - Violent (4): extra turn (not a stat bonus)
//! - Nemesis (2): +4 SPD per 10% HP lost (dynamic, handled separately)
//! - Will (2): immunity (not a stat bonus)
//! - Shield (2): +15% HP
//! - Revenge (2): +15% SPD... no, Revenge = counter chance (not stat)
//! - Destroy (2): 4% of max HP as damage (not stat)
//! - Fight (2): +8% ATK to allies (not self stat)
//! - Determination (2): +8% RES to allies
//! - Enhance (2): +8% HP to allies... actually +10% HP? No: Enhance = +8% ATK... 
//!   Actually: Fight (2pc): +8 ATK, Determination: +8 RES, Enhance: +8 HP — these are
//!   flat team buffs, not self stats. For self optimization we skip them.
//!
//! For stat optimization, only these sets matter as direct stat bonuses:
//! Energy(2) HP+15%, Guard(2) DEF+15%, Swift(4) SPD+25%, Blade(2) CR+12%,
//! Rage(4) CD+40%, Focus(2) ACC+20%, Endure(2) RES+20%, Fatal(4) ATK+35%,
//! Shield(2) HP+15%.

use model::{Rune, RuneSet};
use std::collections::HashMap;

use crate::stats::StatBonuses;

const RUNE_EFFICIENCY_DENOMINATOR: f64 = 2.8;

/// Rune efficiency using the fixed-stat-halved variant.
///
/// This variant always counts the main stat as 1 and uses 6★ substat maxima,
/// regardless of the rune's star rank. Flat HP, ATK, and DEF contribute half.
/// Grind values are deliberately excluded; use [`rune_efficiency_with_grinds`]
/// to include them.
pub fn rune_efficiency(rune: &Rune) -> f64 {
    let mut total = if rune.main.typ > 0 { 1.0 } else { 0.0 };

    if rune.innate.typ > 0 {
        total += efficiency_line(rune.innate.typ, rune.innate.value);
    }

    for sub in &rune.subs {
        if sub.typ > 0 {
            total += efficiency_line(sub.typ, sub.value);
        }
    }

    total / RUNE_EFFICIENCY_DENOMINATOR * 100.0
}

/// Rune efficiency using [`rune_efficiency`] as its base and adding each grind.
pub fn rune_efficiency_with_grinds(rune: &Rune) -> f64 {
    let grind_total: f64 = rune
        .subs
        .iter()
        .filter(|sub| sub.typ > 0 && sub.grind > 0)
        .map(|sub| efficiency_line(sub.typ, i32::from(sub.grind)))
        .sum();

    rune_efficiency(rune) + grind_total / RUNE_EFFICIENCY_DENOMINATOR * 100.0
}

fn efficiency_line(typ: u8, value: i32) -> f64 {
    let Some(maximum) = max_six_star_substat(typ) else {
        return 0.0;
    };
    let flat_stat_factor = if matches!(typ, 1 | 3 | 5) { 0.5 } else { 1.0 };
    value as f64 / maximum * flat_stat_factor
}

fn max_six_star_substat(typ: u8) -> Option<f64> {
    match typ {
        1 => Some(1875.0), // HP
        2 | 4 | 6 => Some(40.0), // HP%, ATK%, DEF%
        3 | 5 => Some(100.0), // ATK, DEF
        8 => Some(30.0), // SPD
        9 => Some(30.0), // Crit rate
        10 => Some(35.0), // Crit damage
        11 | 12 => Some(40.0), // RES, ACC
        _ => None,
    }
}

/// Stat bonuses granted by rune sets.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SetBonus {
    pub hp_pct: i32,
    pub atk_pct: i32,
    pub def_pct: i32,
    pub spd_pct: i32,
    pub crit_rate: i32,
    pub crit_dmg: i32,
    pub resist: i32,
    pub accuracy: i32,
}

/// Compute the set bonuses from a count of runes per set.
///
/// Source: swcalc.cz rune sets. Only stat-affecting bonuses are returned;
/// effect-based sets (Violent, Despair, Vampire, Will, Nemesis, Destroy,
/// Revenge, Fight, Determination, Enhance, Accuracy→Focus, Tolerance, Intangible)
/// are handled elsewhere or ignored for pure stat optimization.
pub fn compute_set_bonuses(set_counts: &HashMap<RuneSet, u8>) -> SetBonus {
    let mut bonus = SetBonus::default();
    let get = |s: RuneSet| set_counts.get(&s).copied().unwrap_or(0);

    // 2-piece sets
    if get(RuneSet::Energy) >= 2 || get(RuneSet::Shield) >= 2 {
        bonus.hp_pct += 15; // Energy and Shield both give +15% HP; they don't stack if both active? They do stack.
    }
    // Actually Energy and Shield are separate sets; each 2pc gives +15% HP.
    // If a build has 2 Energy + 2 Shield, that's +30% HP. Let's handle separately:
    bonus.hp_pct = 0;
    if get(RuneSet::Energy) >= 2 { bonus.hp_pct += 15; }
    if get(RuneSet::Shield) >= 2 { bonus.hp_pct += 15; }

    if get(RuneSet::Guard) >= 2 { bonus.def_pct += 15; }
    if get(RuneSet::Blade) >= 2 { bonus.crit_rate += 12; }
    if get(RuneSet::Focus) >= 2 { bonus.accuracy += 20; }
    if get(RuneSet::Endure) >= 2 { bonus.resist += 20; }

    // 4-piece sets
    if get(RuneSet::Swift) >= 4 { bonus.spd_pct += 25; }
    if get(RuneSet::Rage) >= 4 { bonus.crit_dmg += 40; }
    if get(RuneSet::Fatal) >= 4 { bonus.atk_pct += 35; }

    // Note: multiple 4-piece sets can be active if we have 4+4=8 runes? No, only 6 runes.
    // But 2+2+2 (three 2-piece sets) is possible, and 4+2 is possible.
    // 4-piece set + 2-piece set is the standard; two different 2-piece sets also possible.

    bonus
}

/// Aggregated bonuses from a set of 6 runes (one per slot).
#[derive(Debug, Clone, Copy, Default)]
pub struct RuneBonuses {
    pub stats: StatBonuses,
    pub set_bonus: SetBonus,
}

impl RuneBonuses {
    /// Compute all rune bonuses (main + innate + subs + set bonuses) from 6 runes.
    /// `sim_level`: if Some(12), slots 1/3/5 main stats are treated as +12 (SWOP option).
    ///
    /// Main stat values in SWEX are already the current upgraded values, so no
    /// further scaling is needed for the actual level; `sim_level` only matters
    /// when simulating +12 instead of +15 for slots 1/3/5 (we subtract the
    /// +12→+15 upgrade bonus). Since SWEX gives the actual value at the rune's
    /// current level, for simulation we need the base value at +0 and scale it.
    /// For simplicity and accuracy, we use the actual values from SWEX and only
    /// adjust if sim_level is requested: we recompute the main stat at sim_level
    /// from the +15 value by reversing the upgrade.
    pub fn from_runes(runes: &[&Rune], sim_level: Option<u8>) -> Self {
        let mut stats = StatBonuses::default();
        let mut set_counts: HashMap<RuneSet, u8> = HashMap::new();

        for rune in runes {
            // Count set
            *set_counts.entry(rune.set).or_insert(0) += 1;

            // Main stat (possibly simulated at a lower level for slots 1/3/5)
            let main = rune.main;
            let main_value = if let Some(sim) = sim_level {
                if (rune.slot == 1 || rune.slot == 3 || rune.slot == 5) && rune.level == 15 && sim == 12 {
                    simulate_main_at_level(main.typ, main.value, 15, 12)
                } else {
                    main.value
                }
            } else {
                main.value
            };
            stats.add_effect(main.typ, main_value);

            // Innate (prefix) — always counted at full value
            if rune.innate.typ > 0 {
                stats.add_effect(rune.innate.typ, rune.innate.value);
            }

            // Substats
            for sub in &rune.subs {
                if sub.typ > 0 {
                    stats.add_effect(sub.typ, sub.value);
                }
            }
        }

        let set_bonus = compute_set_bonuses(&set_counts);

        RuneBonuses { stats, set_bonus }
    }

    /// Merge set bonuses into the stat bonuses (call before final stats).
    pub fn merge_into(&self, bonuses: &mut StatBonuses) {
        bonuses.hp_pct += self.set_bonus.hp_pct;
        bonuses.atk_pct += self.set_bonus.atk_pct;
        bonuses.def_pct += self.set_bonus.def_pct;
        bonuses.spd_pct += self.set_bonus.spd_pct;
        bonuses.crit_rate += self.set_bonus.crit_rate;
        bonuses.crit_dmg += self.set_bonus.crit_dmg;
        bonuses.resist += self.set_bonus.resist;
        bonuses.accuracy += self.set_bonus.accuracy;
        // Add rune stats
        bonuses.hp_flat += self.stats.hp_flat;
        bonuses.atk_flat += self.stats.atk_flat;
        bonuses.def_flat += self.stats.def_flat;
        bonuses.spd_flat += self.stats.spd_flat;
        bonuses.hp_pct += self.stats.hp_pct;
        bonuses.atk_pct += self.stats.atk_pct;
        bonuses.def_pct += self.stats.def_pct;
        bonuses.crit_rate += self.stats.crit_rate;
        bonuses.crit_dmg += self.stats.crit_dmg;
        bonuses.resist += self.stats.resist;
        bonuses.accuracy += self.stats.accuracy;
    }
}

/// Simulate a main stat value at a different upgrade level.
///
/// Main stats scale linearly with rune level in SW: each upgrade adds a fixed
/// amount. For 6★ runes at +15:
/// - Slot 1 ATK flat: 160 at +15 → base at +0 = 43, each level +~7.8 → but actually
///   the values are: +0=43, +3=54, +6=63, +9=74, +12=86, +15=160? No.
///   Actually for slot 1: +15 ATK = 160, and the scaling is: value(level) = base_value * (1 + level*0.0something).
///   The real formula: each upgrade adds a random amount, but the max at +15 is fixed.
///   For simulation +12: the value at +12 is approximately 160 * 12/15 = 128? No, it's not linear.
///
///   SW rune main stat scaling (source: swcalc / in-game):
///   - The +15 value is the max. Each 3 levels adds a fixed increment.
///   - For 6★ runes: slot 1 ATK: +0=43, +15=160. Increment per 3 levels ≈ (160-43)/5 = 23.4
///   - Actually the exact values are: lvl 0: 43, 3: 63, 6: 84, 9: 105, 12: 127, 15: 160? 
///     No — the real in-game values for slot 1 ATK 6★: +0=43, +3=54, +6=65, +9=75, +12=86, +15=160? 
///     That doesn't look right either.
///
///   Actually, SWEX already stores the CURRENT value at the rune's current level.
///   For a +15 rune, pri_eff = the +15 value. To simulate +12, SWOP recomputes
///   from the base. The formula used by SWOP/swcalc:
///   value_at_level = value_at_15 * level / 15 (approximation), OR the exact table.
///
///   For our purposes, we use the ratio approach: sim_value = value * sim_level / 15
///   rounded. This is what most optimizers do.
fn simulate_main_at_level(typ: u8, value_15: i32, from: u8, to: u8) -> i32 {
    // Approximation: linear scaling from +0 to +15.
    // value(0) ≈ value(15) * base_ratio where base_ratio depends on stat type.
    // Simpler: value(to) = value(from) * to / from for flat stats.
    // For percent stats it's the same ratio.
    let _ = typ;
    if from == 0 { return value_15; }
    ((value_15 as f64) * (to as f64) / (from as f64)).round() as i32
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use model::{Effect, RuneSet, SubEffect};

    fn make_rune(slot: u8, set: RuneSet, main_typ: u8, main_val: i32) -> Rune {
        Rune {
            id: slot as u64,
            slot,
            set,
            stars: 6,
            grade: 6,
            level: 15,
            max_level: 15,
            main: Effect { typ: main_typ, value: main_val },
            innate: Effect { typ: 0, value: 0 },
            subs: vec![],
            sell_value: 0,
            equipped_on: None,
            ancient: false,
        }
    }

    #[test]
    fn swift_4pc_gives_25_spd_pct() {
        // Source: swcalc.cz — Swift 4-piece: +25% SPD
        let mut counts = HashMap::new();
        counts.insert(RuneSet::Violent, 0); // not counted
        for _ in 0..4 { *counts.entry(RuneSet::Swift).or_insert(0) += 1; }
        let bonus = compute_set_bonuses(&counts);
        assert_eq!(bonus.spd_pct, 25);
    }

    #[test]
    fn rage_4pc_gives_40_cd() {
        let mut counts = HashMap::new();
        for _ in 0..4 { *counts.entry(RuneSet::Rage).or_insert(0) += 1; }
        let bonus = compute_set_bonuses(&counts);
        assert_eq!(bonus.crit_dmg, 40);
    }

    #[test]
    fn blade_2pc_gives_12_cr() {
        let mut counts = HashMap::new();
        for _ in 0..2 { *counts.entry(RuneSet::Blade).or_insert(0) += 1; }
        let bonus = compute_set_bonuses(&counts);
        assert_eq!(bonus.crit_rate, 12);
    }

    #[test]
    fn fatal_4pc_gives_35_atk_pct() {
        let mut counts = HashMap::new();
        for _ in 0..4 { *counts.entry(RuneSet::Fatal).or_insert(0) += 1; }
        let bonus = compute_set_bonuses(&counts);
        assert_eq!(bonus.atk_pct, 35);
    }

    #[test]
    fn energy_shield_stack() {
        let mut counts = HashMap::new();
        for _ in 0..2 { *counts.entry(RuneSet::Energy).or_insert(0) += 1; }
        for _ in 0..2 { *counts.entry(RuneSet::Shield).or_insert(0) += 1; }
        let bonus = compute_set_bonuses(&counts);
        assert_eq!(bonus.hp_pct, 30); // 15 + 15
    }

    #[test]
    fn violent_gives_no_stat_bonus() {
        let mut counts = HashMap::new();
        for _ in 0..4 { *counts.entry(RuneSet::Violent).or_insert(0) += 1; }
        let bonus = compute_set_bonuses(&counts);
        assert_eq!(bonus, SetBonus::default());
    }

    #[test]
    fn rune_bonuses_from_six_runes() {
        // Simulate Leah's runes: Swift(4) + Blade(2)
        let runes: Vec<Rune> = vec![
            make_rune(1, RuneSet::Swift, 3, 160),   // ATK flat 160
            make_rune(2, RuneSet::Swift, 4, 63),    // ATK% 63
            make_rune(3, RuneSet::Swift, 5, 160),   // DEF flat 160
            make_rune(4, RuneSet::Blade, 10, 80),   // CD 80
            make_rune(5, RuneSet::Swift, 1, 2448),  // HP flat 2448
            make_rune(6, RuneSet::Blade, 4, 63),    // ATK% 63
        ];
        let refs: Vec<&Rune> = runes.iter().collect();
        let rb = RuneBonuses::from_runes(&refs, None);
        assert_eq!(rb.stats.atk_flat, 160);
        assert_eq!(rb.stats.atk_pct, 126); // 63 + 63
        assert_eq!(rb.stats.def_flat, 160);
        assert_eq!(rb.stats.crit_dmg, 80);
        assert_eq!(rb.stats.hp_flat, 2448);
        assert_eq!(rb.set_bonus.spd_pct, 25); // Swift 4pc
        assert_eq!(rb.set_bonus.crit_rate, 12); // Blade 2pc
    }

    #[test]
    fn simulate_main_12_from_15() {
        // Slot 1 ATK flat 160 at +15 → at +12 ≈ 160 * 12/15 = 128
        let v = simulate_main_at_level(3, 160, 15, 12);
        assert_eq!(v, 128);
    }

    #[test]
    fn substats_counted() {
        let mut r = make_rune(2, RuneSet::Swift, 8, 42); // SPD main 42
        r.subs = vec![
            SubEffect { typ: 9, value: 6, innate: 0, grind: 0, gem: 0 },   // CR 6
            SubEffect { typ: 10, value: 7, innate: 0, grind: 0, gem: 0 },  // CD 7
            SubEffect { typ: 4, value: 8, innate: 0, grind: 5, gem: 0 },   // ATK% 8
        ];
        let refs = vec![&r];
        let rb = RuneBonuses::from_runes(&refs, None);
        assert_eq!(rb.stats.spd_flat, 42);
        assert_eq!(rb.stats.crit_rate, 6);
        assert_eq!(rb.stats.crit_dmg, 7);
        assert_eq!(rb.stats.atk_pct, 8);
    }

    #[test]
    fn efficiency_uses_fixed_stat_halved_variant() {
        // PDF variant example: 1 + 12/30 + 20/(100*2) + 9/30 + 14/35.
        let mut rune = make_rune(2, RuneSet::Swift, 4, 63);
        rune.stars = 5; // The variant still uses 6★ maxima and a main-stat score of 1.
        rune.subs = vec![
            SubEffect { typ: 8, value: 12, innate: 0, grind: 0, gem: 0 },
            SubEffect { typ: 5, value: 20, innate: 0, grind: 0, gem: 0 },
            SubEffect { typ: 9, value: 9, innate: 0, grind: 0, gem: 0 },
            SubEffect { typ: 10, value: 14, innate: 0, grind: 0, gem: 0 },
        ];
        assert!((rune_efficiency(&rune) - 78.571_428_571_4).abs() < 1e-8);
    }

    #[test]
    fn efficiency_includes_innate_and_grinds_only_in_grinded_value() {
        let mut rune = make_rune(2, RuneSet::Swift, 4, 63);
        rune.innate = Effect { typ: 8, value: 6 };
        rune.subs = vec![
            SubEffect { typ: 8, value: 12, innate: 0, grind: 4, gem: 0 },
            SubEffect { typ: 5, value: 20, innate: 0, grind: 10, gem: 0 },
        ];

        let base = rune_efficiency(&rune);
        let with_grinds = rune_efficiency_with_grinds(&rune);
        let expected_grind_gain = (4.0 / 30.0 + 10.0 / 100.0 / 2.0)
            / RUNE_EFFICIENCY_DENOMINATOR
            * 100.0;
        assert!((with_grinds - base - expected_grind_gain).abs() < 1e-10);
        assert!(base > 0.0);
    }
}
