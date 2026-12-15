//! Game mechanics for Summoners War, source: https://swcalc.cz/game-mechanics
//!
//! Pure Rust crate: no `web-sys`, compiles natively for tests and benchmarks.
//! Every formula cites its source in a comment and has a reference unit test.
//!
//! Modules:
//! - [`stats`]: base stats, level scaling, leader skill, final combat stats
//! - [`runes`]: rune main stats, substats, innate, set bonuses (2/4 pieces)
//! - [`artifacts`]: artefact main stat + secondary effects
//! - [`damage`]: damage formula, EHP, expected damage per skill
//! - [`speed`]: combat speed ticks simulation
//! - [`score`]: weighted, configurable scoring

pub mod artifacts;
pub mod damage;
#[cfg(test)]
mod integration_tests;
pub mod rune_efficiency;
pub mod runes;
pub mod score;
pub mod speed;
pub mod stats;

#[allow(unused_imports)]
pub use damage::{DamageBreakdown, DamageInput, ElementAdvantage, expected_damage};
#[allow(unused_imports)]
pub use rune_efficiency::{
    GrindTier, RuneEfficiency, best_sub_to_gem, compute_rune_efficiency, gem_max_gain,
    gem_stat_gain, grind_tier,
};
#[allow(unused_imports)]
pub use runes::{
    RuneBonuses, SetBonus, compute_set_bonuses, rune_efficiency,
    rune_efficiency_with_grinds,
};
#[allow(unused_imports)]
pub use score::{MinStat, ScoreWeights, score_build};
#[allow(unused_imports)]
pub use speed::{SpeedTickResult, simulate_speed_ticks};
#[allow(unused_imports)]
pub use stats::{BaseStats, FinalStats, LeaderBonus, LeaderPct, StatBonuses, compute_final_stats};

// ---------------------------------------------------------------------------
// Common types shared across modules
// ---------------------------------------------------------------------------

/// The 8 combat stats of a monster in Summoners War.
///
/// All values are integers as displayed in game (percentages for CR/CD/RES/ACC).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Stats {
    pub hp: i32,
    pub atk: i32,
    pub def: i32,
    pub spd: i32,
    pub crit_rate: i32,   // 0-100
    pub crit_dmg: i32,    // >= 50
    pub resist: i32,      // 0-100
    pub accuracy: i32,    // 0-100
}

impl Stats {
    /// Effective HP: HP * (1 + DEF/1000) is a common approximation, but the
    /// exact SW formula uses DEF in the damage reduction: DR = DEF/(DEF+~1000).
    /// We use the swcalc convention: EHP = HP * (1 + DEF/1000).
    /// Source: https://swcalc.cz/game-mechanics (damage reduction section).
    pub fn ehp(&self) -> f64 {
        self.hp as f64 * (1.0 + self.def as f64 / 1000.0)
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ehp_formula() {
        // Source: swcalc.cz — EHP = HP * (1 + DEF/1000)
        let s = Stats { hp: 10000, def: 1000, ..Default::default() };
        assert!((s.ehp() - 20000.0).abs() < 0.001);
    }

    #[test]
    fn stats_default() {
        let s = Stats::default();
        assert_eq!(s.hp, 0);
        assert_eq!(s.crit_rate, 0);
    }
}
