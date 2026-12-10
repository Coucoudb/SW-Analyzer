//! SWEX-style rune efficiency and common variants.
//!
//! Efficiency compares each rune line with five maximum rolls for its star
//! grade. The main stat is normalized against its +15 six-star value.

use model::{Rune, StatType};

const PERFECT_RUNE_TOTAL: f64 = 2.8;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct RuneEfficiency {
    /// Standard SWEX efficiency, including the currently applied grinds.
    pub current: Option<f64>,
    /// Efficiency with grinds removed.
    pub without_grinds: Option<f64>,
    /// Potential efficiency with heroic grinds (gem potential is not included).
    pub heroic_max: Option<f64>,
    /// Potential efficiency with legendary grinds (gem potential is not included).
    pub legendary_max: Option<f64>,
    /// Variant that counts flat HP/ATK/DEF at half value, using six-star maxima.
    pub fixed_stats_half: Option<f64>,
}

/// Compute rune efficiency variants from the rune's SWEX data.
///
/// SWEX stores substat values and grinds separately, so the current value is
/// their sum. SWEX data does not identify gemmed lines; maximum variants only
/// account for grind upgrades.
pub fn compute_rune_efficiency(rune: &Rune) -> RuneEfficiency {
    let main = main_stat_contribution(rune.main.typ, rune.stars);
    let current = efficiency(rune, rune.stars, main, SubstatValue::Current);
    let without_grinds = efficiency(rune, rune.stars, main, SubstatValue::Base);
    let heroic_max = efficiency(
        rune,
        rune.stars,
        main,
        SubstatValue::GrindMax(GrindTier::Heroic),
    );
    let legendary_max = efficiency(
        rune,
        rune.stars,
        main,
        SubstatValue::GrindMax(GrindTier::Legendary),
    );
    let fixed_stats_half = efficiency(rune, 6, Some(1.0), SubstatValue::CurrentHalfFixed);

    RuneEfficiency {
        current,
        without_grinds,
        heroic_max,
        legendary_max,
        fixed_stats_half,
    }
}

#[derive(Clone, Copy)]
enum SubstatValue {
    Current,
    Base,
    GrindMax(GrindTier),
    CurrentHalfFixed,
}

#[derive(Clone, Copy)]
enum GrindTier {
    Heroic,
    Legendary,
}

fn efficiency(
    rune: &Rune,
    stars: u8,
    main: Option<f64>,
    substat_value: SubstatValue,
) -> Option<f64> {
    let mut total = main?;

    if rune.innate.typ != 0 {
        total += line_contribution(rune.innate.typ, rune.innate.value, 0, stars, substat_value)?;
    }

    for sub in &rune.subs {
        if sub.typ != 0 {
            total += line_contribution(
                sub.typ,
                sub.value,
                i32::from(sub.grind),
                stars,
                substat_value,
            )?;
        }
    }

    Some(total / PERFECT_RUNE_TOTAL * 100.0)
}

fn line_contribution(
    typ: u8,
    value: i32,
    current_grind: i32,
    stars: u8,
    substat_value: SubstatValue,
) -> Option<f64> {
    let max = substat_max(typ, stars)? as f64;
    let stat = StatType::from(typ);
    let effective_value = match substat_value {
        SubstatValue::Current | SubstatValue::CurrentHalfFixed => value + current_grind,
        SubstatValue::Base => value,
        SubstatValue::GrindMax(tier) => value + grind_value(typ, tier).max(current_grind),
    };
    let fixed_stat_weight = if matches!(substat_value, SubstatValue::CurrentHalfFixed)
        && matches!(
            stat,
            StatType::HpFlat | StatType::AtkFlat | StatType::DefFlat
        ) {
        0.5
    } else {
        1.0
    };

    Some(effective_value as f64 / max * fixed_stat_weight)
}

fn main_stat_contribution(typ: u8, stars: u8) -> Option<f64> {
    Some(main_stat_max(typ, stars)? as f64 / main_stat_max(typ, 6)? as f64)
}

fn substat_max(typ: u8, stars: u8) -> Option<i32> {
    use StatType::*;
    let values = match stars {
        3 => [825, 20, 40, 20, 40, 20, 15, 15, 20, 20, 20],
        4 => [1125, 25, 50, 25, 50, 25, 20, 20, 25, 25, 25],
        5 => [1500, 30, 75, 30, 75, 30, 25, 25, 25, 35, 35],
        6 => [1875, 40, 100, 40, 100, 40, 30, 30, 35, 40, 40],
        _ => return None,
    };
    let index = match StatType::from(typ) {
        HpFlat => 0,
        HpPct => 1,
        AtkFlat => 2,
        AtkPct => 3,
        DefFlat => 4,
        DefPct => 5,
        Spd => 6,
        CritRate => 7,
        CritDmg => 8,
        Resist => 9,
        Accuracy => 10,
        Other(_) => return None,
    };
    Some(values[index])
}

fn main_stat_max(typ: u8, stars: u8) -> Option<i32> {
    use StatType::*;
    let index = match StatType::from(typ) {
        HpFlat => 0,
        HpPct => 1,
        AtkFlat => 2,
        AtkPct => 3,
        DefFlat => 4,
        DefPct => 5,
        Spd => 6,
        CritRate => 7,
        CritDmg => 8,
        Resist => 9,
        Accuracy => 10,
        Other(_) => return None,
    };
    let values = match stars {
        5 => [2088, 51, 135, 51, 135, 51, 39, 47, 65, 51, 51],
        6 => [2448, 63, 160, 63, 160, 63, 42, 58, 80, 64, 64],
        _ => return None,
    };
    Some(values[index])
}

fn grind_value(typ: u8, tier: GrindTier) -> i32 {
    use StatType::*;
    let heroic = match StatType::from(typ) {
        HpFlat => 450,
        HpPct | AtkPct | DefPct => 7,
        AtkFlat | DefFlat => 22,
        Spd => 4,
        CritRate | CritDmg | Resist | Accuracy | Other(_) => 0,
    };
    match tier {
        GrindTier::Heroic => heroic,
        GrindTier::Legendary => match StatType::from(typ) {
            HpFlat => 550,
            HpPct | AtkPct | DefPct => 10,
            AtkFlat | DefFlat => 30,
            Spd => 5,
            CritRate | CritDmg | Resist | Accuracy | Other(_) => 0,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use model::{Effect, RuneSet, SubEffect};

    fn make_rune(stars: u8, main_typ: u8, main_value: i32) -> Rune {
        Rune {
            id: 1,
            slot: 2,
            set: RuneSet::Swift,
            stars,
            grade: 6,
            level: 15,
            max_level: 15,
            main: Effect {
                typ: main_typ,
                value: main_value,
            },
            innate: Effect { typ: 0, value: 0 },
            subs: Vec::new(),
            sell_value: 0,
            equipped_on: None,
            ancient: false,
        }
    }

    fn sub(typ: u8, value: i32, grind: u8) -> SubEffect {
        SubEffect {
            typ,
            value,
            innate: 0,
            grind,
        }
    }

    #[test]
    fn matches_pdf_six_star_example_and_grind_variants() {
        let mut rune = make_rune(6, 8, 42);
        rune.subs = vec![sub(8, 18, 5), sub(4, 14, 0), sub(9, 17, 0), sub(10, 6, 0)];

        let efficiency = compute_rune_efficiency(&rune);
        assert!((efficiency.current.unwrap() - 102.0).abs() < 0.1);
        assert!((efficiency.without_grinds.unwrap() - 96.0).abs() < 0.1);
        assert!((efficiency.heroic_max.unwrap() - 108.2).abs() < 0.1);
        assert!((efficiency.legendary_max.unwrap() - 110.9).abs() < 0.1);
    }

    #[test]
    fn matches_pdf_five_star_main_stat_ratio() {
        let mut rune = make_rune(5, 4, 51);
        rune.subs = vec![sub(8, 15, 0), sub(9, 12, 0), sub(10, 10, 0), sub(2, 8, 0)];

        let efficiency = compute_rune_efficiency(&rune);
        assert!((efficiency.current.unwrap() - 91.3).abs() < 0.1);
    }

    #[test]
    fn fixed_stats_half_variant_uses_six_star_maxima() {
        let mut rune = make_rune(6, 4, 63);
        rune.subs = vec![sub(8, 12, 0), sub(5, 20, 0), sub(9, 9, 0), sub(10, 14, 0)];

        let efficiency = compute_rune_efficiency(&rune);
        assert!((efficiency.fixed_stats_half.unwrap() - 78.6).abs() < 0.1);
    }

    #[test]
    fn fixed_stats_half_variant_keeps_main_stat_at_one() {
        let rune = make_rune(6, 3, 160);

        let efficiency = compute_rune_efficiency(&rune);
        assert!((efficiency.fixed_stats_half.unwrap() - (100.0 / 2.8)).abs() < 0.001);
    }

    #[test]
    fn unsupported_star_tables_are_not_guessed() {
        let rune = make_rune(4, 4, 25);
        let efficiency = compute_rune_efficiency(&rune);
        assert_eq!(efficiency.current, None);
        assert_eq!(efficiency.without_grinds, None);
        assert_eq!(efficiency.heroic_max, None);
        assert_eq!(efficiency.legendary_max, None);
        assert!(efficiency.fixed_stats_half.is_some());
    }
}
