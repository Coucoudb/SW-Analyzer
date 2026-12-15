//! Rune efficiency using the fixed-stat-halved variant and its grind variants.

use model::{Rune, StatType};

const PERFECT_RUNE_TOTAL: f64 = 2.8;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct RuneEfficiency {
    /// Fixed-stat-halved variant using the currently applied grinds.
    pub current: Option<f64>,
    /// Potential fixed-stat-halved efficiency with heroic grinds.
    pub heroic_max: Option<f64>,
    /// Potential fixed-stat-halved efficiency with legendary grinds.
    pub legendary_max: Option<f64>,
    /// Potential fixed-stat-halved efficiency with legendary grinds **and**
    /// maximum gem/enchantment upgrades on every gemmed line.
    pub legendary_max_with_gems: Option<f64>,
}

/// Compute rune efficiency variants from SWEX data.
///
/// The base variant always scores the main stat as 1, uses six-star substat
/// maxima, and counts flat HP/ATK/DEF at half value. SWEX stores substat
/// values, grinds and the pre-gem value (`sec_eff[i][4]`) separately, so
/// grind variants add grind values and the gem variant adds the maximum
/// gem upgrade on gemmed lines.
/// Meilleure sous-stat à gemmer sur une rune, pour gagner le maximum
/// d'efficience. Retourne `(index_dans_subs, gain_d_efficience_en_points)`.
///
/// Parmi les 4 sous-stats (`typ != 0`), on calcule pour chacune le gain
/// d'efficience apporté par une gemme montée au maximum (la ligne atteint la
/// valeur max 6★ de la stat, le grind actuel étant conservé) :
/// `gain = (max - value - grind) / max * poids_fixe / 2.8 * 100`, clampé à ≥ 0.
/// On retourne la ligne avec le plus grand gain (la première en cas d'égalité).
/// Retourne `None` si la rune n'a aucune sous-stat valide.
pub fn best_sub_to_gem(rune: &Rune) -> Option<(usize, f64)> {
    let stars = 6;
    let mut best: Option<(usize, f64)> = None;
    for (i, sub) in rune.subs.iter().enumerate() {
        if sub.typ == 0 {
            continue;
        }
        let Some(max) = substat_max(sub.typ, stars) else { continue };
        if max <= 0 {
            continue;
        }
        let stat = StatType::from(sub.typ);
        let weight = if matches!(stat, StatType::HpFlat | StatType::AtkFlat | StatType::DefFlat) {
            0.5
        } else {
            1.0
        };
        // Valeur atteignable avec la gemme max : la ligne passe à `max`,
        // le grind actuel s'ajoute par-dessus.
        let with_gem = max + i32::from(sub.grind);
        let current = sub.value + i32::from(sub.grind);
        let gain = (with_gem - current) as f64 / max as f64 * weight / PERFECT_RUNE_TOTAL * 100.0;
        let gain = gain.max(0.0);
        if best.map(|(_, g)| gain > g).unwrap_or(true) {
            best = Some((i, gain));
        }
    }
    best
}

/// Valeur **max d'une gemme légendaire** sur la sous-stat `typ`, en unités de
/// stat. Ce n'est PAS le max « proc » de la sous-stat (tableau 6★), mais la
/// valeur atteinte quand on applique une gemme légendaire (max de sa plage) :
/// - rune classique : colonne « Classique » ;
/// - rune antique   : colonne « Antique ».
///
/// | Stat        | Classique | Antique |
/// |-------------|-----------|---------|
/// | PV% / ATQ% / DEF% | 13 | 15 |
/// | VIT (SPD)   | 10        | 11      |
/// | TC%         | 9         | 10      |
/// | DC%         | 10        | 12      |
/// | RES%        | 11        | 13      |
/// | PRÉ% (ACC)  | 11        | 13      |
/// | PV flat     | 580       | 640     |
/// | ATQ flat    | 40        | 44      |
/// | DEF flat    | 40        | 44      |
pub fn gem_max_value(typ: u8, ancient: bool) -> Option<i32> {
    use StatType::*;
    // (classique, antique) — max de la plage de la gemme légendaire.
    let (classic, anci) = match StatType::from(typ) {
        HpPct | AtkPct | DefPct => (13, 15),
        Spd => (10, 11),
        CritRate => (9, 10),
        CritDmg => (10, 12),
        Resist | Accuracy => (11, 13),
        HpFlat => (580, 640),
        AtkFlat | DefFlat => (40, 44),
        Other(_) => return None,
    };
    Some(if ancient { anci } else { classic })
}

/// Gain **en valeur de stat** (unités SW) apporté par une gemme légendaire sur
/// la sous-stat d'index `idx` : `gem_max_value − valeur actuelle` (valeur
/// brute, gemme déjà appliquée incluse dans `value`). Utilisé pour l'affichage
/// `⟲ +xx` ; le choix de la meilleure stat à gemmer sur une rune non gemmée
/// reste basé sur le gain d'efficience ([`best_sub_to_gem`]).
pub fn gem_stat_gain(rune: &Rune, idx: usize) -> Option<i32> {
    let sub = rune.subs.get(idx)?;
    if sub.typ == 0 {
        return None;
    }
    let target = gem_max_value(sub.typ, rune.ancient)?;
    Some((target - sub.value).max(0))
}

/// Gain d'efficience (en points de %) apporté par une gemme max sur la
/// sous-stat d'index `idx` — même formule que [`best_sub_to_gem`], utilisée
/// pour détecter si une ligne gemmée est déjà au max (gain ≈ 0).
pub fn gem_max_gain(rune: &Rune, idx: usize) -> Option<f64> {
    let sub = rune.subs.get(idx)?;
    if sub.typ == 0 {
        return None;
    }
    let max = substat_max(sub.typ, 6)?;
    if max <= 0 {
        return None;
    }
    let stat = StatType::from(sub.typ);
    let weight = if matches!(stat, StatType::HpFlat | StatType::AtkFlat | StatType::DefFlat) {
        0.5
    } else {
        1.0
    };
    let with_gem = max + i32::from(sub.grind);
    let current = sub.value + i32::from(sub.grind);
    Some(((with_gem - current) as f64 / max as f64 * weight / PERFECT_RUNE_TOTAL * 100.0).max(0.0))
}

pub fn compute_rune_efficiency(rune: &Rune) -> RuneEfficiency {
    let main = Some(1.0);
    let current = efficiency(rune, 6, main, SubstatValue::Current);
    let heroic_max = efficiency(rune, 6, main, SubstatValue::GrindMax(GrindTier::Heroic));
    let legendary_max = efficiency(rune, 6, main, SubstatValue::GrindMax(GrindTier::Legendary));
    let legendary_max_with_gems =
        efficiency(rune, 6, main, SubstatValue::GrindMaxWithGems(GrindTier::Legendary));

    RuneEfficiency {
        current,
        heroic_max,
        legendary_max,
        legendary_max_with_gems,
    }
}

#[derive(Clone, Copy)]
enum SubstatValue {
    Current,
    GrindMax(GrindTier),
    /// Legendary grinds plus the maximum gem upgrade on gemmed lines.
    GrindMaxWithGems(GrindTier),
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
        total += line_contribution(rune.innate.typ, rune.innate.value, 0, false, stars, substat_value)?;
    }

    for sub in &rune.subs {
        if sub.typ != 0 {
            total += line_contribution(
                sub.typ,
                sub.value,
                i32::from(sub.grind),
                sub.is_gemmed(),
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
    gemmed: bool,
    stars: u8,
    substat_value: SubstatValue,
) -> Option<f64> {
    let max = substat_max(typ, stars)? as f64;
    let stat = StatType::from(typ);
    let effective_value = match substat_value {
        SubstatValue::Current => value + current_grind,
        SubstatValue::GrindMax(tier) => value + grind_value(typ, tier).max(current_grind),
        SubstatValue::GrindMaxWithGems(tier) => {
            let grind = grind_value(typ, tier).max(current_grind);
            // Sur une ligne gemmée, on peut monter la gemme jusqu'à la valeur
            // max de la stat : on ajoute le complément entre la valeur max et
            // la valeur actuelle (gemme incluse).
            let gem_bonus = if gemmed { (max as i32 - value).max(0) } else { 0 };
            value + grind + gem_bonus
        }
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
            gem: 0,
        }
    }

    #[test]
    fn matches_pdf_six_star_example_and_grind_variants() {
        let mut rune = make_rune(6, 8, 42);
        rune.subs = vec![sub(8, 18, 5), sub(4, 14, 0), sub(9, 17, 0), sub(10, 6, 0)];

        let efficiency = compute_rune_efficiency(&rune);
        assert!((efficiency.current.unwrap() - 102.0).abs() < 0.1);
        assert!((efficiency.heroic_max.unwrap() - 108.2).abs() < 0.1);
        assert!((efficiency.legendary_max.unwrap() - 110.9).abs() < 0.1);
        // Pas de ligne gemmée → le max légendaire + gemmes == max légendaire.
        assert_eq!(efficiency.legendary_max_with_gems, efficiency.legendary_max);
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
        assert!((efficiency.current.unwrap() - expected_base).abs() < 1e-10);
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
        assert!((efficiency.current.unwrap() - (1.0 + 20.0 / 100.0 / 2.0) / 2.8 * 100.0 - grind_gain).abs() < 1e-10);
        assert!(efficiency.heroic_max.unwrap() >= efficiency.current.unwrap());
        assert!(efficiency.legendary_max.unwrap() >= efficiency.heroic_max.unwrap());
    }

    #[test]
    fn unknown_stat_or_rarity_does_not_prevent_variant_calculation() {
        let rune = make_rune(4, 4, 25);
        let efficiency = compute_rune_efficiency(&rune);
        assert_eq!(efficiency.current, Some(100.0 / 2.8));
        assert_eq!(efficiency.heroic_max, efficiency.current);
        assert_eq!(efficiency.legendary_max, efficiency.current);
        assert_eq!(efficiency.legendary_max_with_gems, efficiency.current);
    }

    #[test]
    fn legendary_max_with_gems_adds_max_gem_on_gemmed_lines() {
        // Ligne ATQ% gemmée : value=11 (part gemme = 3), pas de meule.
        // Max 6★ ATQ% = 40. Grind légendaire max = 10.
        // Variante gemmes : value atteint 40 (gemme max) + grind 10 → 50.
        let mut rune = make_rune(6, 8, 42);
        rune.subs = vec![SubEffect { typ: 4, value: 11, innate: 1, grind: 0, gem: 3 }];

        let efficiency = compute_rune_efficiency(&rune);
        // ATQ% n'est pas une stat fixe : pas de division par 2.
        // Max légendaire (meule seule) : 11 + 10 = 21 → contribution 21/40 (max 6★ ATQ% = 40).
        let legendary = (1.0 + 21.0 / 40.0) / 2.8 * 100.0;
        // Max légendaire + gemmes : la gemme monte la ligne à 40, + meule 10 → 50.
        let with_gems = (1.0 + 50.0 / 40.0) / 2.8 * 100.0;
        assert!((efficiency.legendary_max.unwrap() - legendary).abs() < 1e-10);
        assert!((efficiency.legendary_max_with_gems.unwrap() - with_gems).abs() < 1e-10);
        assert!(efficiency.legendary_max_with_gems.unwrap() > efficiency.legendary_max.unwrap());
    }

    #[test]
    fn best_sub_to_gem_picks_the_highest_efficiency_gain() {
        // 4 sous-stats, aucune gemmée. ATQ% 8 (max 40) rapportera plus que
        // VIT 12 (max 30) ou PV% 5 (max 40) à valeur égale relative.
        let mut rune = make_rune(6, 8, 42);
        rune.subs = vec![
            sub(4, 8, 0),   // ATQ% 8  → gain (40-8)/40 = 0.80
            sub(8, 12, 0),  // VIT 12  → gain (30-12)/30 = 0.60
            sub(2, 5, 0),   // PV% 5   → gain (40-5)/40  = 0.875  ← meilleure
            sub(9, 6, 0),   // TC 6    → max 35, gain (35-6)/35 = 0.829
        ];
        let (idx, gain) = best_sub_to_gem(&rune).unwrap();
        assert_eq!(idx, 2); // PV%
        assert!((gain - (35.0 / 40.0) / 2.8 * 100.0).abs() < 1e-10);

        // La stat fixe (PV plat) est pondérée à 0.5 : PV plat 300 (max 1875)
        // gain (1875-300)/1875*0.5 = 0.42 < PV% → toujours PV%.
        rune.subs.push(SubEffect { typ: 1, value: 300, innate: 0, grind: 0, gem: 0 });
        let (idx, _) = best_sub_to_gem(&rune).unwrap();
        assert_eq!(idx, 2);

        // Rune sans sous-stat valide → None.
        let empty = make_rune(6, 8, 42);
        assert_eq!(best_sub_to_gem(&empty), None);
    }

    #[test]
    fn gem_stat_gain_is_gem_legendary_target_minus_current_value() {
        // VIT 8 (typ 8) sur rune classique : gemme légendaire max = 10 → ⟲ +2.
        let mut rune = make_rune(6, 8, 42);
        rune.subs = vec![sub(8, 8, 0)];
        assert_eq!(gem_max_value(8, false), Some(10));
        assert_eq!(gem_stat_gain(&rune, 0), Some(2));
        // VIT 8 sur rune antique : gemme légendaire max = 11 → ⟲ +3.
        let mut ancient = make_rune(6, 8, 42);
        ancient.ancient = true;
        ancient.subs = vec![sub(8, 8, 0)];
        assert_eq!(gem_max_value(8, true), Some(11));
        assert_eq!(gem_stat_gain(&ancient, 0), Some(3));
        // PRÉ% (ACC, typ 12) 8 classique → cible 11 → +3 ; antique → 13 → +5.
        rune.subs = vec![sub(12, 8, 0)];
        assert_eq!(gem_max_value(12, false), Some(11));
        assert_eq!(gem_stat_gain(&rune, 0), Some(3));
        ancient.subs = vec![sub(12, 8, 0)];
        assert_eq!(gem_max_value(12, true), Some(13));
        assert_eq!(gem_stat_gain(&ancient, 0), Some(5));
        // RES% (typ 11) 8 classique → cible 11 → +3.
        rune.subs = vec![sub(11, 8, 0)];
        assert_eq!(gem_stat_gain(&rune, 0), Some(3));
        // DC% (typ 10) 8 classique → cible 10 → +2.
        rune.subs = vec![sub(10, 8, 0)];
        assert_eq!(gem_stat_gain(&rune, 0), Some(2));
        // ATQ% (typ 4) 12 classique → cible 13 → +1.
        rune.subs = vec![sub(4, 12, 0)];
        assert_eq!(gem_stat_gain(&rune, 0), Some(1));
        // TC% (typ 9) 7 classique → cible 9 → +2 ; antique → 10 → +3.
        rune.subs = vec![sub(9, 7, 0)];
        assert_eq!(gem_stat_gain(&rune, 0), Some(2));
        ancient.subs = vec![sub(9, 7, 0)];
        assert_eq!(gem_stat_gain(&ancient, 0), Some(3));
        // PV plat 300 classique → cible 580 → +280.
        rune.subs = vec![SubEffect { typ: 1, value: 300, innate: 0, grind: 0, gem: 0 }];
        assert_eq!(gem_stat_gain(&rune, 0), Some(280));
        // ATQ flat (typ 3) 28 classique → cible 40 → +12.
        rune.subs = vec![sub(3, 28, 0)];
        assert_eq!(gem_stat_gain(&rune, 0), Some(12));
        // Déjà à la valeur max atteignable → 0.
        rune.subs = vec![SubEffect { typ: 4, value: 13, innate: 1, grind: 0, gem: 4 }];
        assert_eq!(gem_stat_gain(&rune, 0), Some(0));
        // Index invalide / stat inconnue → None.
        assert_eq!(gem_stat_gain(&rune, 9), None);
    }

    #[test]
    fn gem_max_gain_is_zero_when_line_already_at_max() {
        // ATQ% gemmée au max 6★ (40) : aucun gain restant.
        let mut rune = make_rune(6, 8, 42);
        rune.subs = vec![SubEffect { typ: 4, value: 40, innate: 1, grind: 0, gem: 20 }];
        assert_eq!(gem_max_gain(&rune, 0), Some(0.0));
        // ATQ% gemmée à 11 (part gemme = 3) : gain = (40-11)/40 / 2.8 * 100.
        rune.subs = vec![SubEffect { typ: 4, value: 11, innate: 1, grind: 0, gem: 3 }];
        let g = gem_max_gain(&rune, 0).unwrap();
        assert!((g - (29.0 / 40.0) / 2.8 * 100.0).abs() < 1e-10);
        // Index invalide → None.
        assert_eq!(gem_max_gain(&rune, 5), None);
    }

    #[test]
    fn legendary_max_with_gems_equals_legendary_max_without_gemmed_lines() {
        let mut rune = make_rune(6, 8, 42);
        rune.subs = vec![sub(8, 18, 5), sub(4, 14, 0)];
        let efficiency = compute_rune_efficiency(&rune);
        assert_eq!(efficiency.legendary_max_with_gems, efficiency.legendary_max);
    }

    #[test]
    fn grind_tier_classifies_magic_heroic_legendary() {
        // ATQ flat (typ 3) : magique < 22, héroïque = 22..29, légendaire >= 30
        // (valeurs qui tiennent dans un u8, contrairement au PV plat)
        assert_eq!(grind_tier(3, 0), None);
        assert_eq!(grind_tier(3, 18), Some(GrindTier::Magic));
        assert_eq!(grind_tier(3, 22), Some(GrindTier::Heroic));
        assert_eq!(grind_tier(3, 29), Some(GrindTier::Heroic));
        assert_eq!(grind_tier(3, 30), Some(GrindTier::Legendary));
        // ATQ% (typ 4) : héroïque = 7, légendaire = 10
        assert_eq!(grind_tier(4, 6), Some(GrindTier::Magic));
        assert_eq!(grind_tier(4, 7), Some(GrindTier::Heroic));
        assert_eq!(grind_tier(4, 10), Some(GrindTier::Legendary));
        // VIT (typ 8) : héroïque = 4, légendaire = 5
        assert_eq!(grind_tier(8, 3), Some(GrindTier::Magic));
        assert_eq!(grind_tier(8, 4), Some(GrindTier::Heroic));
        assert_eq!(grind_tier(8, 5), Some(GrindTier::Legendary));
        // TC (typ 9) : non meulable → toute valeur > 0 reste magique
        assert_eq!(grind_tier(9, 1), Some(GrindTier::Magic));
    }
}
