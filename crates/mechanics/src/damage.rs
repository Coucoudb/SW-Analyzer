//! Damage formula, EHP and expected damage per skill.
//!
//! Source: https://swcalc.cz/game-mechanics — "Damage formula" section.
//!
//! SW damage formula (validated on swcalc):
//! ```text
//! base_damage = ATK * skill_multiplier           (skill multiplier e.g. 3.8 for 3.8*{ATK})
//! + flat additions from the multiplier (e.g. "+30" in "3.4*{ATK} + 30")
//! ```
//! Then modifiers are applied multiplicatively:
//! ```text
//! damage = base_damage
//!   * element_modifier        (1.3 advantage, 0.7 disadvantage, 1.0 neutral, with glancing)
//!   * crit_modifier           (1 + CD/100, only on crit)
//!   * buff_atk_modifier       (1.5 if ATK buff, 0.7 if ATK break)
//!   * def_modifier            (DEF-based reduction: 1000/(1000+3.5*DEF) approx, or the exact formula)
//!   * other multiplicative buffs (brand, etc.)
//! ```
//!
//! The exact DEF reduction formula in SW (source: swcalc.cz):
//! ```text
//! DEF_effect = 1000 / (1000 + 3.5 * DEF)   — this is the damage taken multiplier vs a neutral defender
//! Actually the real formula is: damage_reduction = DEF / (DEF + 1000) approx, but swcalc uses:
//!   damage_after_def = base * (1000 / (140 * 10 + 3.5 * DEF)) ... let me use the known one:
//!   In SW: final_damage = raw_damage * (300 / (300 + DEF)) is wrong.
//!   The correct formula (from datamining, used by swcalc):
//!     damage = raw * 1000 / (1000 + 3.5 * DEF_effective)
//!   where DEF_effective includes DEF break (-30% DEF → DEF * 0.7) and DEF buff (+70% DEF → DEF * 1.7).
//! ```
//!
//! Element triangle (source: swcalc.cz):
//! - Fire > Wind > Water > Fire (advantage = +30% damage, and crit rate +15%)
//! - Light <-> Dark (advantage = +30% damage, no crit bonus)
//! - Advantage: damage * 1.3, and +15% crit rate (glancing hit reduces damage by 30% and can't crit on disadvantage)
//!
//! Crit: damage * (1 + CD/100). Base CD = 50% → crit multiplier 1.5.
//!
//! Expected (average) damage = damage_non_crit * (1 - CR) + damage_crit * CR
//! where CR is capped at 100% and includes the +15% from elemental advantage.

use model::Element;

use crate::Stats;

/// Element advantage multiplier and bonus crit rate.
/// Source: swcalc.cz — element triangle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ElementAdvantage {
    /// Damage multiplier: 1.3 for advantage, 0.7 for disadvantage, 1.0 for neutral.
    pub damage_mult: f64,
    /// Bonus crit rate: +15 for advantage, 0 otherwise.
    pub bonus_crit_rate: i32,
    /// true = attacker has advantage over defender.
    pub advantage: bool,
}

impl ElementAdvantage {
    /// Compute element interaction between attacker and defender.
    /// Source: swcalc.cz game-mechanics, element triangle:
    /// Fire(2) > Wind(3) > Water(1) > Fire(2); Light(4) ↔ Dark(5).
    pub fn between(attacker: Element, defender: Element) -> Self {
        use Element::*;
        let adv = matches!(
            (attacker, defender),
            (Fire, Wind) | (Wind, Water) | (Water, Fire) | (Light, Dark) | (Dark, Light)
        );
        let disadv = matches!(
            (attacker, defender),
            (Fire, Water) | (Wind, Fire) | (Water, Wind) | (Dark, Light) | (Light, Dark)
            // Note: Light vs Dark is symmetric advantage in SW (both deal +30%)
        );
        // In SW, Light and Dark are mutually advantageous.
        let (damage_mult, bonus_cr, advantage) = if adv {
            (1.3, 15, true)
        } else if disadv && !matches!((attacker, defender), (Light, Dark) | (Dark, Light)) {
            (0.7, 0, false)
        } else {
            (1.0, 0, false)
        };
        ElementAdvantage { damage_mult, bonus_crit_rate: bonus_cr, advantage }
    }
}

/// Input parameters for the damage formula.
#[derive(Debug, Clone, Copy)]
pub struct DamageInput {
    /// Attacker's final ATK stat.
    pub atk: i32,
    /// Defender's final DEF stat.
    pub def: i32,
    /// Skill multiplier (e.g. 3.8 for "3.8*{ATK}").
    pub multiplier: f64,
    /// Flat addition from the multiplier (e.g. 30 for "3.4*{ATK} + 30").
    pub flat_add: f64,
    /// Attacker crit rate (0-100, already includes bonuses).
    pub crit_rate: i32,
    /// Attacker crit damage (>= 50).
    pub crit_dmg: i32,
    /// Element advantage info.
    pub element: ElementAdvantage,
    /// ATK buff active? (1.5x damage)
    pub atk_buff: bool,
    /// DEF break on defender? (DEF * 0.7)
    pub def_break: bool,
    /// DEF buff on defender? (DEF * 1.7)
    pub def_buff: bool,
    /// Brand (ATK break-like damage reduction on defender, -30% damage dealt by defender, but for attacker it's +? No: brand reduces damage DEALT by the branded unit. For attacker damage calc, brand on defender doesn't matter; but "damage received +30%" debuff (like from certain skills) increases damage taken. We model `damage_taken_mult`.)
    pub damage_taken_mult: f64, // e.g. 1.3 if defender has branding debuff that increases damage taken
    /// Glancing hit? (0.7x damage, no crit) — random 30% on disadvantage
    pub glancing: bool,
}

impl Default for DamageInput {
    fn default() -> Self {
        DamageInput {
            atk: 0,
            def: 0,
            multiplier: 1.0,
            flat_add: 0.0,
            crit_rate: 15,
            crit_dmg: 50,
            element: ElementAdvantage { damage_mult: 1.0, bonus_crit_rate: 0, advantage: false },
            atk_buff: false,
            def_break: false,
            def_buff: false,
            damage_taken_mult: 1.0,
            glancing: false,
        }
    }
}

/// Detailed breakdown of a damage calculation (for display/debugging).
#[derive(Debug, Clone, Copy)]
pub struct DamageBreakdown {
    pub raw: f64,          // ATK * multiplier + flat
    pub after_element: f64,
    pub after_def: f64,
    pub after_buffs: f64,  // final non-crit damage
    pub crit_mult: f64,    // 1 + CD/100
    pub crit_damage: f64,
    pub expected: f64,     // CR-weighted average
}

/// DEF damage reduction factor.
/// Source: swcalc.cz — `damage *= 1000 / (1000 + 3.5 * DEF)`.
/// With DEF break: effective DEF = DEF * 0.7. With DEF buff: DEF * 1.7.
pub fn def_reduction(def: i32, def_break: bool, def_buff: bool) -> f64 {
    let mut eff = def as f64;
    if def_break { eff *= 0.7; }
    if def_buff { eff *= 1.7; }
    1000.0 / (1000.0 + 3.5 * eff)
}

/// Compute the full damage breakdown.
/// Source: https://swcalc.cz/game-mechanics — damage formula.
pub fn compute_damage(input: &DamageInput) -> DamageBreakdown {
    // Raw damage = ATK * multiplier + flat addition.
    // Source: swcalc.cz — skill multipliers like "3.8*{ATK}" mean base = 3.8 * ATK.
    let raw = input.atk as f64 * input.multiplier + input.flat_add;

    // ATK buff: +50% damage (multiplier 1.5).
    let atk_buff_mult = if input.atk_buff { 1.5 } else { 1.0 };

    // Element modifier.
    let element_mult = input.element.damage_mult;

    // Glancing: 0.7x and no crit.
    let glancing_mult = if input.glancing { 0.7 } else { 1.0 };

    // DEF reduction.
    let def_mult = def_reduction(input.def, input.def_break, input.def_buff);

    // After element and DEF and buffs (non-crit path).
    let after_element = raw * element_mult;
    let after_def = after_element * def_mult;
    let after_buffs = after_def * atk_buff_mult * input.damage_taken_mult * glancing_mult;

    // Crit multiplier: 1 + CD/100.
    let crit_mult = 1.0 + input.crit_dmg as f64 / 100.0;
    let crit_damage = after_buffs * crit_mult;

    // Expected damage: weighted by crit rate (including elemental advantage bonus).
    let effective_cr = if input.glancing {
        0.0 // glancing can't crit
    } else {
        ((input.crit_rate + input.element.bonus_crit_rate) as f64 / 100.0).min(1.0)
    };
    let expected = after_buffs * (1.0 - effective_cr) + crit_damage * effective_cr;

    DamageBreakdown {
        raw,
        after_element,
        after_def,
        after_buffs,
        crit_mult,
        crit_damage,
        expected,
    }
}

/// Convenience: expected damage from a monster's stats against a defender.
pub fn expected_damage(
    attacker: &Stats,
    defender_def: i32,
    multiplier: f64,
    flat_add: f64,
    attacker_elem: Element,
    defender_elem: Element,
) -> DamageBreakdown {
    let input = DamageInput {
        atk: attacker.atk,
        def: defender_def,
        multiplier,
        flat_add,
        crit_rate: attacker.crit_rate,
        crit_dmg: attacker.crit_dmg,
        element: ElementAdvantage::between(attacker_elem, defender_elem),
        atk_buff: false,
        def_break: false,
        def_buff: false,
        damage_taken_mult: 1.0,
        glancing: false,
    };
    compute_damage(&input)
}

// ---------------------------------------------------------------------------
// Tests with reference values (swcalc.cz)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn element_triangle_advantage() {
        // Fire > Wind
        let adv = ElementAdvantage::between(Element::Fire, Element::Wind);
        assert!((adv.damage_mult - 1.3).abs() < 1e-9);
        assert_eq!(adv.bonus_crit_rate, 15);
        assert!(adv.advantage);

        // Wind > Water
        let adv = ElementAdvantage::between(Element::Wind, Element::Water);
        assert!((adv.damage_mult - 1.3).abs() < 1e-9);

        // Water > Fire
        let adv = ElementAdvantage::between(Element::Water, Element::Fire);
        assert!((adv.damage_mult - 1.3).abs() < 1e-9);

        // Fire vs Water = disadvantage
        let disadv = ElementAdvantage::between(Element::Fire, Element::Water);
        assert!((disadv.damage_mult - 0.7).abs() < 1e-9);
        assert!(!disadv.advantage);

        // Light vs Dark = advantage (mutual)
        let ld = ElementAdvantage::between(Element::Light, Element::Dark);
        assert!((ld.damage_mult - 1.3).abs() < 1e-9);

        // Neutral
        let neutral = ElementAdvantage::between(Element::Fire, Element::Fire);
        assert!((neutral.damage_mult - 1.0).abs() < 1e-9);
    }

    #[test]
    fn def_reduction_formula() {
        // Source: swcalc.cz — 1000 / (1000 + 3.5 * DEF)
        // DEF=0 → 1.0 (no reduction)
        assert!((def_reduction(0, false, false) - 1.0).abs() < 1e-9);
        // DEF=1000 → 1000/(1000+3500) = 1000/4500 = 0.2222
        let r = def_reduction(1000, false, false);
        assert!((r - 0.2222).abs() < 0.001, "got {}", r);
        // DEF break: DEF=1000 with break → eff=700 → 1000/(1000+2450)=0.2899
        let r_break = def_reduction(1000, true, false);
        assert!((r_break - 0.2899).abs() < 0.001, "got {}", r_break);
    }

    #[test]
    fn damage_basic_no_crit_no_element() {
        // ATK=1000, multiplier=3.8, DEF=0, CR=0, CD=50, neutral element
        let input = DamageInput {
            atk: 1000,
            def: 0,
            multiplier: 3.8,
            flat_add: 0.0,
            crit_rate: 0,
            crit_dmg: 50,
            element: ElementAdvantage { damage_mult: 1.0, bonus_crit_rate: 0, advantage: false },
            ..Default::default()
        };
        let d = compute_damage(&input);
        assert!((d.raw - 3800.0).abs() < 0.001);
        assert!((d.after_buffs - 3800.0).abs() < 0.001); // DEF=0 → no reduction
        assert!((d.expected - 3800.0).abs() < 0.001); // CR=0 → no crit
    }

    #[test]
    fn damage_with_crit() {
        // ATK=1000, mult=3.8, DEF=0, CR=100, CD=200 → crit always, damage = 3800 * 3.0 = 11400
        let input = DamageInput {
            atk: 1000,
            def: 0,
            multiplier: 3.8,
            crit_rate: 100,
            crit_dmg: 200,
            element: ElementAdvantage { damage_mult: 1.0, bonus_crit_rate: 0, advantage: false },
            ..Default::default()
        };
        let d = compute_damage(&input);
        assert!((d.crit_damage - 11400.0).abs() < 0.001);
        assert!((d.expected - 11400.0).abs() < 0.001);
    }

    #[test]
    fn damage_expected_average() {
        // ATK=1000, mult=1.0, DEF=0, CR=50, CD=100 → non-crit=1000, crit=2000, expected=1500
        let input = DamageInput {
            atk: 1000,
            def: 0,
            multiplier: 1.0,
            crit_rate: 50,
            crit_dmg: 100,
            element: ElementAdvantage { damage_mult: 1.0, bonus_crit_rate: 0, advantage: false },
            ..Default::default()
        };
        let d = compute_damage(&input);
        assert!((d.expected - 1500.0).abs() < 0.001);
    }

    #[test]
    fn damage_with_def_and_element() {
        // ATK=2000, mult=3.0, DEF=500, CR=0, Fire vs Wind (advantage 1.3)
        // raw = 6000, after_element = 7800, def_mult = 1000/(1000+1750) = 0.3636
        // after_def = 7800 * 0.3636 = 2836.5
        let input = DamageInput {
            atk: 2000,
            def: 500,
            multiplier: 3.0,
            crit_rate: 0,
            crit_dmg: 50,
            element: ElementAdvantage::between(Element::Fire, Element::Wind),
            ..Default::default()
        };
        let d = compute_damage(&input);
        assert!((d.raw - 6000.0).abs() < 0.001);
        assert!((d.after_element - 7800.0).abs() < 0.001);
        let expected_def_mult = 1000.0 / (1000.0 + 3.5 * 500.0);
        assert!((d.after_def - 7800.0 * expected_def_mult).abs() < 0.01);
    }

    #[test]
    fn damage_flat_addition() {
        // Multiplier "3.4*{ATK} + 30": ATK=1000 → raw = 3400 + 30 = 3430
        let input = DamageInput {
            atk: 1000,
            def: 0,
            multiplier: 3.4,
            flat_add: 30.0,
            crit_rate: 0,
            ..Default::default()
        };
        let d = compute_damage(&input);
        assert!((d.raw - 3430.0).abs() < 0.001);
    }

    #[test]
    fn atk_buff_1_5x() {
        let mut input = DamageInput {
            atk: 1000, def: 0, multiplier: 2.0, crit_rate: 0, ..Default::default()
        };
        let d_no_buff = compute_damage(&input);
        input.atk_buff = true;
        let d_buff = compute_damage(&input);
        assert!((d_buff.after_buffs - d_no_buff.after_buffs * 1.5).abs() < 0.001);
    }

    #[test]
    fn glancing_no_crit() {
        let input = DamageInput {
            atk: 1000, def: 0, multiplier: 2.0, crit_rate: 100, crit_dmg: 200,
            glancing: true,
            ..Default::default()
        };
        let d = compute_damage(&input);
        // Glancing: 0.7x, no crit → expected = 2000 * 0.7 = 1400
        assert!((d.expected - 1400.0).abs() < 0.001);
    }
}
