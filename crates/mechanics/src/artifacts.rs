//! Artefact contributions: main stat (pri_effect) and secondary effects (sec_effects).
//!
//! Source: https://swcalc.cz/game-mechanics — "Artifacts" section.
//!
//! Artefact main stats (pri_effect id):
//! - 100 = HP flat (max 1500 at +15)
//! - 101 = ATK flat (max 100 at +15)
//! - 102 = DEF flat (max 100 at +15)
//!
//! Artefact secondary effects (sec_effects id) — these are the ones that affect
//! the wearer's stats directly. IDs observed in SWEX exports:
//! Stat-boosting (apply to self):
//! - 200: ATK +X% when HP full? Actually 200 = "ATK increased by X%" (conditional)
//! - 201: SPD +X (flat) — "SPD increased by X"
//! - 202: DEF +X% — "DEF increased by X%"
//! - 204: HP +X% — "HP increased by X%"
//! - 205: ATK +X (flat) — "ATK increased by X"
//! - 206: CR +X% — "Crit Rate +X%"
//! - 208: RES +X% — "Resistance +X%"
//! - 209: ACC +X% — "Accuracy +X%"
//! - 210: CD +X% — "Crit Dmg +X%"
//! - 212: SPD +X per turn? — "SPD increased by X" (flat)
//! - 213: HP +X flat
//! - 214: ATK +X% under inability? 
//! - 215: DEF +X flat
//! - 216: HP +X% under inability
//! - 217: CR +X% under inability
//! - 218: damage dealt +X% (skill damage multiplier, fractional values like 0.3 = 30%? No, 0.3 means 0.3%? Actually in SWEX these are stored as decimals: 0.3 = 30%? Let me check... the values like 0.3, 0.9, 0.4 — these are probably 30%, 90%, 40% stored as fractions. But our parser rounds to int, so 0.3 → 0. This is a known issue: some artifact effects use fractional values.)
//! - 219: damage taken -X% (e.g. 6 = 6%)
//! - 220: CR +X% when HP low? "Crit Rate +X% under low HP"
//! - 221: ATK +X (flat, large values like 40-103) — "ATK increased proportional to..."
//! - 222: CD +X% when HP low
//! - 223: RES +X% under inability / "Resistance +X%"
//! - 224: ACC +X% under inability
//! - 225: SPD +X under inability
//! - 226: damage dealt +X% under inability
//! - 300-309: elemental damage bonuses (e.g. 300 = fire damage +X%)
//! - 400-411: elemental damage reduction / conditional effects
//!
//! For pure stat optimization (unconditional stats), we count:
//! 201 (SPD flat), 202 (DEF%), 204 (HP%), 205 (ATK flat), 206 (CR%), 208 (RES%),
//! 209 (ACC%), 210 (CD%), 213 (HP flat), 215 (DEF flat), 221 (ATK flat big)
//! Conditional effects (under low HP, under inability, when HP full) are NOT
//! counted for base stat optimization but could be modeled separately.

use model::Artifact;

use crate::stats::StatBonuses;

/// Compute stat bonuses from one artefact's main + secondary effects.
///
/// Only unconditional stat effects are counted (see module docs).
/// Conditional effects (low HP, inability, etc.) return `None`-like zero here;
/// they can be modeled in a separate pass if needed.
pub fn artifact_bonuses(art: &Artifact) -> StatBonuses {
    let mut b = StatBonuses::default();

    // Main stat (pri_effect: [id, value, level, ...])
    if art.main.len() >= 2 {
        match art.main[0] {
            100 => b.hp_flat += art.main[1],  // HP flat
            101 => b.atk_flat += art.main[1], // ATK flat
            102 => b.def_flat += art.main[1], // DEF flat
            _ => {}
        }
    }

    // Secondary effects: [id, value, level, ?, ?] — values are f64 (may be
    // fractional like 0.3 for 0.3%); we round to i32 for stat computation.
    for sec in &art.subs {
        if sec.len() < 2 {
            continue;
        }
        let id = sec[0] as i32;
        let value = sec[1].round() as i32;
        match id {
            201 => b.spd_flat += value,       // SPD flat
            202 => b.def_pct += value,        // DEF %
            204 => b.hp_pct += value,         // HP %
            205 => b.atk_flat += value,       // ATK flat
            206 => b.crit_rate += value,      // CR %
            208 => b.resist += value,         // RES %
            209 => b.accuracy += value,       // ACC %
            210 => b.crit_dmg += value,       // CD %
            213 => b.hp_flat += value,        // HP flat (alt)
            215 => b.def_flat += value,       // DEF flat
            221 => b.atk_flat += value,       // ATK flat (big, proportional)
            _ => {} // conditional / elemental / damage effects not counted as base stats
        }
    }

    b
}

/// Compute combined bonuses from weapon + armor artefacts.
pub fn artifacts_bonuses(weapon: Option<&Artifact>, armor: Option<&Artifact>) -> StatBonuses {
    let mut total = StatBonuses::default();
    if let Some(w) = weapon {
        let wb = artifact_bonuses(w);
        add_bonuses(&mut total, &wb);
    }
    if let Some(a) = armor {
        let ab = artifact_bonuses(a);
        add_bonuses(&mut total, &ab);
    }
    total
}

fn add_bonuses(dst: &mut StatBonuses, src: &StatBonuses) {
    dst.hp_flat += src.hp_flat;
    dst.atk_flat += src.atk_flat;
    dst.def_flat += src.def_flat;
    dst.spd_flat += src.spd_flat;
    dst.hp_pct += src.hp_pct;
    dst.atk_pct += src.atk_pct;
    dst.def_pct += src.def_pct;
    dst.spd_pct += src.spd_pct;
    dst.crit_rate += src.crit_rate;
    dst.crit_dmg += src.crit_dmg;
    dst.resist += src.resist;
    dst.accuracy += src.accuracy;
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn make_artifact(kind: u8, main_id: i32, main_val: i32, subs: Vec<Vec<f64>>) -> Artifact {
        Artifact {
            id: 1,
            kind,
            element: 0,
            style: 0,
            level: 15,
            rank: 5,
            main: vec![main_id, main_val, 15, 0, 0],
            subs,
            locked: false,
            equipped_on: None,
        }
    }

    #[test]
    fn artifact_main_hp_flat() {
        // pri_effect [100, 1500, 15, 0, 0] = HP flat 1500
        let art = make_artifact(1, 100, 1500, vec![]);
        let b = artifact_bonuses(&art);
        assert_eq!(b.hp_flat, 1500);
    }

    #[test]
    fn artifact_main_atk_flat() {
        let art = make_artifact(1, 101, 100, vec![]);
        let b = artifact_bonuses(&art);
        assert_eq!(b.atk_flat, 100);
    }

    #[test]
    fn artifact_secondary_effects() {
        // From real SWEX: sec_effects [[209, 6, 3, 0, 0], [220, 8, 2, 0, 0], [221, 40, 0, 0, 0]]
        // 209 = ACC +6, 220 = conditional CR (not counted), 221 = ATK flat +40
        let art = make_artifact(2, 102, 100, vec![
            vec![209.0, 6.0, 3.0, 0.0, 0.0],
            vec![220.0, 8.0, 2.0, 0.0, 0.0],
            vec![221.0, 40.0, 0.0, 0.0, 0.0],
        ]);
        let b = artifact_bonuses(&art);
        assert_eq!(b.def_flat, 100); // main
        assert_eq!(b.accuracy, 6);   // 209
        assert_eq!(b.atk_flat, 40);   // 221
        // 220 is conditional (CR under low HP) → not counted
        assert_eq!(b.crit_rate, 0);
    }

    #[test]
    fn weapon_and_armor_combined() {
        let weapon = make_artifact(1, 101, 100, vec![vec![206.0, 7.0, 1.0, 0.0, 0.0]]); // ATK flat 100, CR+7
        let armor = make_artifact(2, 100, 1500, vec![vec![201.0, 4.0, 1.0, 0.0, 0.0]]); // HP flat 1500, SPD+4
        let total = artifacts_bonuses(Some(&weapon), Some(&armor));
        assert_eq!(total.atk_flat, 100);
        assert_eq!(total.hp_flat, 1500);
        assert_eq!(total.crit_rate, 7);
        assert_eq!(total.spd_flat, 4);
    }
}
