//! Integration tests: validate mechanics against an embedded SWEX fixture and
//! the embedded bestiary, using Leah (24914) as the reference monster.
//!
//! Reference values come from the in-game display and swcalc.cz formulas:
//! - SWEX stores base stats at max level: `con = HP_max / 15`, `atk = ATK_max`,
//!   `def = DEF_max`, `spd = SPD_base`.
//! - Final stats = base + runes + sets + artifacts (+ leader), with the formulas
//!   implemented in this crate.

use crate::artifacts::artifacts_bonuses;
use crate::runes::RuneBonuses;
use crate::stats::{BaseStats, LeaderPct, StatBonuses, compute_final_stats};
use model::{PlayerBox, Rune};

const SAMPLE_LEAH_BOX: &str = r#"{
  "command": "HubUserLogin",
  "ret_code": 0,
  "wizard_id": 3545835,
  "tvalue": 1796469140,
  "unit_list": [
    {
      "unit_id": 16909596150,
      "unit_master_id": 24914,
      "unit_level": 40,
      "class": 6,
      "attribute": 4,
      "con": 670, "atk": 769, "def": 538, "spd": 120,
      "critical_rate": 15, "critical_damage": 50, "resist": 15, "accuracy": 0,
      "skills": [[14804, 5], [14809, 6]],
      "runes": [
        {"rune_id": 1, "occupied_type": 1, "occupied_id": 16909596150,
         "slot_no": 1, "rank": 5, "class": 6, "set_id": 3, "upgrade_limit": 15,
         "upgrade_curr": 15, "pri_eff": [3, 160], "prefix_eff": [0, 0],
         "sec_eff": [[8, 25, 0, 5], [9, 12, 0, 0], [4, 20, 0, 5], [10, 14, 0, 0]]},
        {"rune_id": 2, "occupied_type": 1, "occupied_id": 16909596150,
         "slot_no": 2, "rank": 5, "class": 6, "set_id": 3, "upgrade_limit": 15,
         "upgrade_curr": 15, "pri_eff": [8, 42], "prefix_eff": [0, 0],
         "sec_eff": [[4, 18, 0, 4], [9, 11, 0, 0], [10, 15, 0, 0], [2, 10, 0, 0]]},
        {"rune_id": 3, "occupied_type": 1, "occupied_id": 16909596150,
         "slot_no": 3, "rank": 5, "class": 6, "set_id": 3, "upgrade_limit": 15,
         "upgrade_curr": 15, "pri_eff": [5, 160], "prefix_eff": [0, 0],
         "sec_eff": [[8, 22, 0, 4], [9, 10, 0, 0], [10, 12, 0, 0], [2, 12, 0, 0]]},
        {"rune_id": 4, "occupied_type": 1, "occupied_id": 16909596150,
         "slot_no": 4, "rank": 5, "class": 6, "set_id": 4, "upgrade_limit": 15,
         "upgrade_curr": 15, "pri_eff": [10, 80], "prefix_eff": [0, 0],
         "sec_eff": [[8, 20, 0, 4], [9, 12, 0, 0], [4, 15, 0, 4], [2, 10, 0, 0]]},
        {"rune_id": 5, "occupied_type": 1, "occupied_id": 16909596150,
         "slot_no": 5, "rank": 5, "class": 6, "set_id": 3, "upgrade_limit": 15,
         "upgrade_curr": 15, "pri_eff": [1, 2448], "prefix_eff": [0, 0],
         "sec_eff": [[8, 21, 0, 4], [9, 11, 0, 0], [4, 14, 0, 3], [10, 13, 0, 0]]},
        {"rune_id": 6, "occupied_type": 1, "occupied_id": 16909596150,
         "slot_no": 6, "rank": 5, "class": 6, "set_id": 4, "upgrade_limit": 15,
         "upgrade_curr": 15, "pri_eff": [4, 63], "prefix_eff": [0, 0],
         "sec_eff": [[8, 19, 0, 4], [9, 10, 0, 0], [10, 14, 0, 0], [2, 12, 0, 0]]}
      ],
      "artifacts": [
        {"rid": 413933125, "occupied_id": 16909596150, "slot": 1, "type": 1,
         "attribute": 4, "rank": 5, "level": 15,
         "pri_effect": [101, 100, 15, 0, 0],
         "sec_effects": [[219, 4, 0, 0, 0]]},
        {"rid": 413933126, "occupied_id": 16909596150, "slot": 2, "type": 1,
         "attribute": 4, "rank": 5, "level": 15,
         "pri_effect": [100, 1500, 15, 0, 0],
         "sec_effects": [[221, 10, 0, 0, 0]]}
      ]
    }
  ],
  "runes": [],
  "artifacts": []
}"#;

/// Load the self-contained SWEX fixture containing Leah with 6 runes and 2 artifacts.
fn load_sample_box() -> PlayerBox {
    PlayerBox::from_swx_json(SAMPLE_LEAH_BOX).expect("sample SWEX parses")
}

/// Leah (24914) reference: from SWEX export, base stats at level 40 (6★):
/// con=670 → HP_base = 670*15 = 10050, atk=769, def=538, spd=120,
/// cr=15, cd=50, res=15, acc=0.
/// Bestiary: base_hp=7380, max_lvl_hp=10050, base_atk=565, max_lvl_atk=769,
/// base_def=396, max_lvl_def=538, spd=120, 5 natural stars.
const LEAH_MASTER_ID: u32 = 24914;

#[test]
fn leah_base_stats_match_swex() {
    // SWEX: con=670 → HP = 10050; atk=769; def=538; spd=120
    let b = BaseStats::at_level(
        7380, 10050,  // hp
        565, 769,     // atk
        396, 538,     // def
        120,          // spd
        15, 50, 15, 0, // cr, cd, res, acc
        5, 6, 40,     // 5 natural stars, awakened to 6★, level 40
    );
    assert_eq!(b.hp, 10050, "HP base at lvl 40 = con*15 = 670*15");
    assert_eq!(b.atk, 769);
    assert_eq!(b.def, 538);
    assert_eq!(b.spd, 120);
    assert_eq!(b.crit_rate, 15);
    assert_eq!(b.crit_dmg, 50);
}

#[test]
fn leah_full_build_stats_calculated() {
    let bx = load_sample_box();
    let leah = bx.monsters.iter().find(|m| m.master_id == LEAH_MASTER_ID)
        .expect("Leah in box");

    // Gather equipped runes (6, one per slot).
    let runes: Vec<&Rune> = bx.runes_of(leah.unit_id).collect();
    assert_eq!(runes.len(), 6, "Leah has 6 equipped runes");

    // Compute rune bonuses.
    let rune_bonuses = RuneBonuses::from_runes(&runes, None);

    // Compute artifact bonuses.
    let artifacts: Vec<&model::Artifact> = bx.artifacts.iter()
        .filter(|a| a.equipped_on == Some(leah.unit_id))
        .collect();
    assert_eq!(artifacts.len(), 2, "Leah has 2 artifacts");
    let weapon = artifacts.iter().find(|a| a.kind == 1).copied();
    let armor = artifacts.iter().find(|a| a.kind == 2).copied();
    let art_bonuses = artifacts_bonuses(weapon, armor);

    // Merge all bonuses.
    let mut total = StatBonuses::default();
    rune_bonuses.merge_into(&mut total);
    total.hp_flat += art_bonuses.hp_flat;
    total.atk_flat += art_bonuses.atk_flat;
    total.def_flat += art_bonuses.def_flat;
    total.spd_flat += art_bonuses.spd_flat;
    total.hp_pct += art_bonuses.hp_pct;
    total.atk_pct += art_bonuses.atk_pct;
    total.def_pct += art_bonuses.def_pct;
    total.crit_rate += art_bonuses.crit_rate;
    total.crit_dmg += art_bonuses.crit_dmg;
    total.resist += art_bonuses.resist;
    total.accuracy += art_bonuses.accuracy;

    // Base stats at level 40.
    let base = BaseStats::at_level(
        7380, 10050, 565, 769, 396, 538, 120, 15, 50, 15, 0, 5, 6, 40,
    );

    // No leader skill for this test (Leah has none in bestiary anyway).
    let leader = LeaderPct::default();
    let final_stats = compute_final_stats(base, &total, &leader);

    // Verify key stats are in a sane range (Leah is a well-runed DD):
    // HP should be > 15000, ATK > 2000, SPD > 200 (Swift), CR > 70, CD > 120
    assert!(final_stats.hp > 15000, "HP = {}", final_stats.hp);
    assert!(final_stats.atk > 2000, "ATK = {}", final_stats.atk);
    assert!(final_stats.spd >= 200, "SPD = {} (Swift 4pc expected)", final_stats.spd);
    assert!(final_stats.crit_rate >= 70, "CR = {} (Blade 2pc expected)", final_stats.crit_rate);
    assert!(final_stats.crit_dmg >= 120, "CD = {}", final_stats.crit_dmg);

    // Swift 4pc check: 4 runes of set 3 (Swift).
    let swift_count = runes.iter().filter(|r| r.set == model::RuneSet::Swift).count();
    assert_eq!(swift_count, 4, "Leah has 4 Swift runes");
    // With Swift, SPD = (120 + spd_flat) * 1.25
    let expected_spd_min = (120 + 40) * 5 / 4; // at least 40 flat SPD from slot 2
    assert!(final_stats.spd >= expected_spd_min as i32, "SPD {} >= {}", final_stats.spd, expected_spd_min);
}

#[test]
fn all_bestiary_monsters_have_valid_final_stats() {
    // For every monster in the embedded bestiary with valid base stats, applying
    // a 6-rune build must not panic and must produce positive HP/ATK/DEF/SPD.
    let bx = load_sample_box();
    let sample_runes: Vec<&Rune> = bx.runes.iter().take(6).collect();
    assert_eq!(sample_runes.len(), 6);
    let rb = RuneBonuses::from_runes(&sample_runes, None);
    let mut total = StatBonuses::default();
    rb.merge_into(&mut total);

    let mut checked = 0;
    for entry in data::Bestiary::global().monsters() {
        if entry.max_lvl_hp == 0 || entry.max_lvl_attack == 0 || entry.max_lvl_defense == 0 || entry.base_speed == 0 {
            continue;
        }
        let base = BaseStats::at_level(
            entry.base_hp, entry.max_lvl_hp,
            entry.base_attack, entry.max_lvl_attack,
            entry.base_defense, entry.max_lvl_defense,
            entry.base_speed,
            entry.base_crit_rate, entry.base_crit_dmg, entry.base_resist, entry.base_accuracy,
            entry.base_stars, 6, 40,
        );
        let stats = compute_final_stats(base, &total, &LeaderPct::default());
        assert!(stats.hp > 0, "{} HP=0", entry.name);
        assert!(stats.atk > 0, "{} ATK=0", entry.name);
        assert!(stats.def > 0, "{} DEF=0", entry.name);
        assert!(stats.spd > 0, "{} SPD=0", entry.name);
        assert!((0..=100).contains(&stats.crit_rate));
        assert!(stats.crit_dmg >= 50);
        checked += 1;
    }
    assert!(checked > 2000, "checked {} monsters", checked);
}
