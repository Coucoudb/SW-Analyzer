//! Weighted, configurable scoring of a build.
//!
//! Source: project spec (section 6.9) — "Score paramétrable : somme pondérée
//! des stats finales + bonus de dégâts, pénalité si contrainte non respectée."
//!
//! The score is a linear combination of the final stats and optionally the
//! expected damage of a chosen skill. Constraints (min stats) produce a
//! penalty if violated, so the optimizer can rank builds that violate
//! constraints below those that satisfy them.

use crate::damage::{DamageInput, compute_damage};
use crate::stats::FinalStats;

/// Weights for each component of the score. All weights are `f64` so the
/// user can express e.g. "1 SPD = 2 points, 1 ATK = 0.5 points".
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScoreWeights {
    pub hp: f64,
    pub atk: f64,
    pub def_: f64,
    pub spd: f64,
    pub crit_rate: f64,
    pub crit_dmg: f64,
    pub resist: f64,
    pub accuracy: f64,
    /// Weight for EHP (HP * (1 + DEF/1000)) as a single term.
    pub ehp: f64,
    /// Weight for expected damage of the reference skill.
    pub damage: f64,
    /// Penalty per point of missing stat when a min constraint is violated.
    pub constraint_penalty: f64,
}

impl Default for ScoreWeights {
    /// Sensible default: prioritize SPD and damage, then crit stats.
    fn default() -> Self {
        ScoreWeights {
            hp: 0.01,
            atk: 0.5,
            def_: 0.01,
            spd: 2.0,
            crit_rate: 3.0,
            crit_dmg: 1.5,
            resist: 1.0,
            accuracy: 1.0,
            ehp: 0.0,
            damage: 0.0,
            constraint_penalty: 1000.0,
        }
    }
}

/// A minimum-stat constraint.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MinStat {
    Hp(i32),
    Atk(i32),
    Def(i32),
    Spd(i32),
    CritRate(i32),
    CritDmg(i32),
    Resist(i32),
    Accuracy(i32),
}

impl MinStat {
    /// Returns the deficit (0 if satisfied).
    pub fn deficit(&self, stats: &FinalStats) -> i32 {
        match self {
            MinStat::Hp(min) => (*min - stats.hp).max(0),
            MinStat::Atk(min) => (*min - stats.atk).max(0),
            MinStat::Def(min) => (*min - stats.def).max(0),
            MinStat::Spd(min) => (*min - stats.spd).max(0),
            MinStat::CritRate(min) => (*min - stats.crit_rate).max(0),
            MinStat::CritDmg(min) => (*min - stats.crit_dmg).max(0),
            MinStat::Resist(min) => (*min - stats.resist).max(0),
            MinStat::Accuracy(min) => (*min - stats.accuracy).max(0),
        }
    }
}

/// Compute the score of a build given its final stats, optional damage input,
/// and constraints.
///
/// Formula (project spec 6.9):
/// ```text
/// score = Σ weight_i * stat_i
///       + weight_ehp * EHP
///       + weight_damage * expected_damage
///       - constraint_penalty * Σ deficit(constraint)
/// ```
pub fn score_build(
    stats: &FinalStats,
    weights: &ScoreWeights,
    damage_input: Option<&DamageInput>,
    constraints: &[MinStat],
) -> f64 {
    let mut score = 0.0;

    score += weights.hp * stats.hp as f64;
    score += weights.atk * stats.atk as f64;
    score += weights.def_ * stats.def as f64;
    score += weights.spd * stats.spd as f64;
    score += weights.crit_rate * stats.crit_rate as f64;
    score += weights.crit_dmg * stats.crit_dmg as f64;
    score += weights.resist * stats.resist as f64;
    score += weights.accuracy * stats.accuracy as f64;

    if weights.ehp != 0.0 {
        score += weights.ehp * stats.ehp();
    }

    if weights.damage != 0.0 {
        if let Some(di) = damage_input {
            let d = compute_damage(di);
            score += weights.damage * d.expected;
        }
    }

    // Constraint penalties.
    let mut penalty = 0.0;
    for c in constraints {
        penalty += c.deficit(stats) as f64;
    }
    score -= weights.constraint_penalty * penalty;

    score
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::damage::ElementAdvantage;
    use crate::Stats;

    fn sample_stats() -> FinalStats {
        Stats { hp: 20000, atk: 2000, def: 800, spd: 220, crit_rate: 80, crit_dmg: 150, resist: 40, accuracy: 20 }
    }

    #[test]
    fn score_linear_combination() {
        let s = sample_stats();
        let w = ScoreWeights {
            hp: 0.01, atk: 0.5, def_: 0.01, spd: 2.0,
            crit_rate: 3.0, crit_dmg: 1.5, resist: 1.0, accuracy: 1.0,
            ehp: 0.0, damage: 0.0, constraint_penalty: 1000.0,
        };
        let score = score_build(&s, &w, None, &[]);
        let expected = 0.01*20000.0 + 0.5*2000.0 + 0.01*800.0 + 2.0*220.0
            + 3.0*80.0 + 1.5*150.0 + 1.0*40.0 + 1.0*20.0;
        assert!((score - expected).abs() < 1e-6, "score={} expected={}", score, expected);
    }

    #[test]
    fn constraint_penalty_applied() {
        let s = sample_stats();
        let w = ScoreWeights {
            hp: 0.0, atk: 0.0, def_: 0.0, spd: 2.0, crit_rate: 0.0, crit_dmg: 0.0,
            resist: 0.0, accuracy: 0.0, ehp: 0.0, damage: 0.0, constraint_penalty: 100.0,
        };
        // SPD min 250, actual 220 → deficit 30 → penalty 3000
        let constraints = vec![MinStat::Spd(250)];
        let score = score_build(&s, &w, None, &constraints);
        let base = 2.0 * 220.0;
        assert!((score - (base - 100.0 * 30.0)).abs() < 1e-6);
    }

    #[test]
    fn no_penalty_when_satisfied() {
        let s = sample_stats();
        let w = ScoreWeights {
            hp: 0.0, atk: 0.0, def_: 0.0, spd: 1.0, crit_rate: 0.0, crit_dmg: 0.0,
            resist: 0.0, accuracy: 0.0, ehp: 0.0, damage: 0.0, constraint_penalty: 1000.0,
        };
        let constraints = vec![MinStat::Spd(200)]; // 220 >= 200, satisfied
        let score = score_build(&s, &w, None, &constraints);
        assert!((score - 220.0).abs() < 1e-6, "score={}", score);
    }

    #[test]
    fn damage_term_in_score() {
        let s = Stats { atk: 2000, crit_rate: 100, crit_dmg: 200, ..sample_stats() };
        let w = ScoreWeights { damage: 1.0, ..ScoreWeights {
            hp: 0.0, atk: 0.0, def_: 0.0, spd: 0.0, crit_rate: 0.0, crit_dmg: 0.0,
            resist: 0.0, accuracy: 0.0, ehp: 0.0, damage: 1.0, constraint_penalty: 0.0,
        }};
        let di = DamageInput {
            atk: s.atk, def: 0, multiplier: 3.0, crit_rate: s.crit_rate, crit_dmg: s.crit_dmg,
            element: ElementAdvantage { damage_mult: 1.0, bonus_crit_rate: 0, advantage: false },
            ..Default::default()
        };
        let score = score_build(&s, &w, Some(&di), &[]);
        // raw = 6000, crit = 6000 * 3.0 = 18000, CR=100 → expected = 18000
        assert!((score - 18000.0).abs() < 1.0, "score={}", score);
    }

    #[test]
    fn ehp_term() {
        let s = Stats { hp: 10000, def: 1000, ..Default::default() };
        let w = ScoreWeights { ehp: 1.0, ..ScoreWeights {
            hp: 0.0, atk: 0.0, def_: 0.0, spd: 0.0, crit_rate: 0.0, crit_dmg: 0.0,
            resist: 0.0, accuracy: 0.0, ehp: 1.0, damage: 0.0, constraint_penalty: 0.0,
        }};
        let score = score_build(&s, &w, None, &[]);
        assert!((score - 20000.0).abs() < 0.001);
    }
}
