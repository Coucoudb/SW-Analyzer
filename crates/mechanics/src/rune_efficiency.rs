//! Rune efficiency using the fixed-stat-halved variant and its grind variants.

use model::{Rune, StatType};

const PERFECT_RUNE_TOTAL: f64 = 2.8;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct RuneEfficiency {
    /// Fixed-stat-halved variant using the currently applied grinds.
    pub current: Option<f64>,
    /// Fixed-stat-halved variant with grinds removed.
    pub without_grinds: Option<f64>,
    /// Potential fixed-stat-halved efficiency with heroic grinds.
    pub heroic_max: Option<f64>,
    /// Potential fixed-stat-halved efficiency with legendary grinds.
    pub legendary_max: Option<f64>,
}

/// Compute rune efficiency variants from SWEX data.
///
/// The base variant always scores the main stat as 1, uses six-star substat
/// maxima, and counts flat HP/ATK/DEF at half value. SWEX stores substat values
/// and grinds separately, so grind variants add grind values to that base.
/// Gemmed lines are not identified in SWEX, so maximum variants only model
/// grind upgrades.
pub fn compute_rune_efficiency(rune: &Rune) -> RuneEfficiency {
    let main = Some(1.0);
    let current = efficiency(rune, 6, main, SubstatValue::Current);
    let without_grinds = efficiency(rune, 6, main, SubstatValue::Base);
    let heroic_max = efficiency(rune, 6, main, SubstatValue::GrindMax(GrindTier::Heroic));
    let legendary_max = efficiency(rune, 6, main, SubstatValue::GrindMax(GrindTier::Legendary));

    RuneEfficiency {
        current,
        without_grinds,
        heroic_max,
        legendary_max,
    }
}

#[derive(Clone, Copy)]
enum SubstatValue {
    Current,
    Base,
    GrindMax(GrindTier),
}

/// Rareté d'une meule (grindstone) appliquée à une sous-stat de rune.
///
/// Dans Summoners War, les meules ont trois raretés : magique (bleu),
/// héroïque (violet) et légendaire (orange). La valeur de meule détermine
/// la rareté : on compare la valeur aux seuils héroïque/légendaire du type
/// de stat (mêmes valeurs que [`grind_value`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GrindTier {
    /// Meule magique (bleu) — valeur inférieure au max héroïque.
    Magic,
    /// Meule héroïque (violet) — valeur entre le max héroïque et le max légendaire.
    Heroic,
    /// Meule légendaire (orange) — valeur au moins égale au max légendaire.
    Legendary,
}

/// Détermine la rareté d'une meule à partir de sa valeur appliquée `grind`
/// sur une sous-stat de type `typ`.
///
/// - `grind == 0` → pas de meule, retourne `None`.
/// - `grind >=` valeur légendaire → [`GrindTier::Legendary`].
/// - `grind >=` valeur héroïque → [`GrindTier::Heroic`].
/// - sinon → [`GrindTier::Magic`].
///
/// Les stats qui ne peuvent pas être meulées (TC, DC, RES, ACC — valeur
/// héroïque/légendaire = 0) sont considérées comme magiques si `grind > 0`.
pub fn grind_tier(typ: u8, grind: u8) -> Option<GrindTier> {
    if grind == 0 {
        return None;
    }
    let legendary = grind_value(typ, GrindTier::Legendary);
    let heroic = grind_value(typ, GrindTier::Heroic);
    if grind as i32 >= legendary && legendary > 0 {
        Some(GrindTier::Legendary)
    } else if grind as i32 >= heroic && heroic > 0 {
        Some(GrindTier::Heroic)
    } else {
        Some(GrindTier::Magic)
    }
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
        SubstatValue::Current => value + current_grind,
        SubstatValue::Base => value,
        SubstatValue::GrindMax(tier) => value + grind_value(typ, tier).max(current_grind),
    };
    let fixed_stat_weight = if matches!(
        stat,
        StatType::HpFlat | StatType::AtkFlat | StatType::DefFlat
    ) {
        0.5
    } else {
        1.0
    };

    Some(effective_value as f64 / max * fixed_stat_weight)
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
        // Une meule magique a une valeur fixe par stat (non utilisée pour les
        // seuils de rareté, mais retournée pour être exhaustif).
        GrindTier::Magic => match StatType::from(typ) {
            HpFlat => 350,
            HpPct | AtkPct | DefPct => 5,
            AtkFlat | DefFlat => 18,
            Spd => 3,
            CritRate | CritDmg | Resist | Accuracy | Other(_) => 0,
        },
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
    fn five_star_rune_uses_the_six_star_variant_baseline() {
        let mut rune = make_rune(5, 4, 51);
        rune.subs = vec![sub(8, 15, 0), sub(9, 12, 0), sub(10, 10, 0), sub(2, 8, 0)];

        let efficiency = compute_rune_efficiency(&rune);
        assert!((efficiency.current.unwrap() - 85.2).abs() < 0.1);
    }

    #[test]
    fn fixed_stats_are_halved_in_the_default_efficiency() {
        let mut rune = make_rune(6, 4, 63);
        rune.subs = vec![sub(8, 12, 0), sub(5, 20, 0), sub(9, 9, 0), sub(10, 14, 0)];

        let efficiency = compute_rune_efficiency(&rune);
        assert!((efficiency.current.unwrap() - 78.6).abs() < 0.1);
    }

    #[test]
    fn all_efficiency_variants_start_with_the_same_fixed_stat_base() {
        let mut rune = make_rune(6, 4, 63);
        rune.subs = vec![sub(5, 20, 0)];

        let efficiency = compute_rune_efficiency(&rune);
        let expected_base = (1.0 + 20.0 / 100.0 / 2.0) / 2.8 * 100.0;
        assert!((efficiency.without_grinds.unwrap() - expected_base).abs() < 1e-10);
        assert_eq!(efficiency.current, efficiency.without_grinds);
        let heroic_gain = 22.0 / 100.0 / 2.0 / 2.8 * 100.0;
        let legendary_gain = 30.0 / 100.0 / 2.0 / 2.8 * 100.0;
        assert!((efficiency.heroic_max.unwrap() - expected_base - heroic_gain).abs() < 1e-10);
        assert!((efficiency.legendary_max.unwrap() - expected_base - legendary_gain).abs() < 1e-10);
    }

    #[test]
    fn grind_variants_add_grinds_to_the_fixed_stat_base() {
        let mut rune = make_rune(5, 4, 51);
        rune.subs = vec![sub(5, 20, 10)];

        let efficiency = compute_rune_efficiency(&rune);
        let grind_gain = 10.0 / 100.0 / 2.0 / 2.8 * 100.0;
        assert!(
            (efficiency.current.unwrap() - efficiency.without_grinds.unwrap() - grind_gain).abs()
                < 1e-10
        );
        assert!(efficiency.heroic_max.unwrap() >= efficiency.current.unwrap());
        assert!(efficiency.legendary_max.unwrap() >= efficiency.heroic_max.unwrap());
    }

    #[test]
    fn unknown_stat_or_rarity_does_not_prevent_variant_calculation() {
        let rune = make_rune(4, 4, 25);
        let efficiency = compute_rune_efficiency(&rune);
        assert_eq!(efficiency.current, Some(100.0 / 2.8));
        assert_eq!(efficiency.without_grinds, efficiency.current);
        assert_eq!(efficiency.heroic_max, efficiency.current);
        assert_eq!(efficiency.legendary_max, efficiency.current);
    }
}
