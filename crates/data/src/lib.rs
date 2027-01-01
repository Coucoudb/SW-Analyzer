//! Embedded bestiary data (SWFarm): base stats, elements, archetypes, skills
//! with damage multipliers and leader skills.
//!
//! The data lives in [`bestiary.json`] (generated from the public SWFarm API
//! `https://swarfarm.com/api/v2/`, see the repo-level generation script) and is
//! loaded at compile time with `include_str!` so the app stays 100 % offline.
//!
//! Keys are Com2Us ids (`unit_master_id` in SWEX, `com2us_id` in SWFarm), so
//! lookup is a single map access.
//!
//! This crate is pure Rust: no `web-sys`.

use serde::{Deserialize, Deserializer};
use std::collections::BTreeMap;
use std::sync::LazyLock;

/// Désérialise un champ qui peut être soit une valeur JSON native, soit une
/// chaîne contenant du JSON (cas de `multiplier_raw` dans bestiary.json :
/// `"[[\"ATK\", \"*\", 3.6]]"`).
fn parse_json_string_opt<'de, D>(deserializer: D) -> Result<Option<serde_json::Value>, D::Error>
where
    D: Deserializer<'de>,
{
    let opt = Option::<serde_json::Value>::deserialize(deserializer)?;
    Ok(opt.map(|v| match v {
        serde_json::Value::String(s) => {
            serde_json::from_str(&s).unwrap_or(serde_json::Value::String(s))
        }
        other => other,
    }))
}

/// Raw JSON embedded at compile time.
const BESTIARY_JSON: &str = include_str!("../bestiary.json");
/// Raw skill data (extracted from bestiary.json) with human-readable names.
const SKILL_JSON: &str = include_str!("../skill.json");

// ---------------------------------------------------------------------------
// Deserialized shapes (mirrors of bestiary.json)
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
struct BestiaryFile {
    monsters: BTreeMap<u32, MonsterEntry>,
    skills: BTreeMap<u32, SkillEntry>,
    #[allow(dead_code)]
    leader_skills: Vec<LeaderSkillEntry>,
}

#[derive(Debug, Deserialize)]
struct MonsterEntry {
    name: String,
    #[allow(dead_code)]
    slug: String,
    /// Nom du fichier image local, e.g. `unit_icon_0065_1_4.png`. L'image est
    /// téléchargée dans `crates/app/public/monsters/` par
    /// `scripts/download_monster_images.py` et servie depuis `/monsters/`.
    #[serde(default)]
    image_filename: Option<String>,
    element: u8,
    archetype: u8,
    base_stars: u8,
    base_hp: u32,
    base_attack: u32,
    base_defense: u32,
    speed: u32,
    crit_rate: u32,
    crit_damage: u32,
    resistance: u32,
    accuracy: u32,
    max_lvl_hp: u32,
    max_lvl_attack: u32,
    max_lvl_defense: u32,
    skills: Vec<u32>,
    leader_skill: Option<LeaderSkillEntry>,
}

/// Une entrée de skill depuis skill.json.
#[derive(Debug, Deserialize)]
struct SkillEntry {
    #[allow(dead_code)]
    name: String,
    /// Description lisible de la compétence (ex: "Bites your enemy...").
    #[serde(default)]
    description: String,
    /// -1 for passives / unused skills; stored as-is.
    slot: i32,
    passive: bool,
    cooltime: Option<u32>,
    max_level: u32,
    multiplier: Option<String>,
    /// Dans le bestiary.json original, `multiplier_raw` est une chaîne JSON
    /// stringifiée (ex. `"[[\"ATK\", \"*\", 3.6]]"`) ; on la parse à la volée.
    #[serde(default, deserialize_with = "parse_json_string_opt")]
    multiplier_raw: Option<serde_json::Value>,
    #[serde(default)]
    scales_with: Vec<String>,
    /// Progression des bonus par niveau (ex: ["Damage +5%", "Damage +15%"]).
    #[serde(default)]
    levelup: Vec<String>,
    /// Effets de la compétence (ex: ["Self-Heal", "Multiplier Formula"]).
    #[serde(default)]
    effects: Vec<String>,
}

/// Wrapper for skill.json: a map of skill id -> skill entry.
#[derive(Debug, Deserialize)]
struct SkillFile {
    skills: BTreeMap<u32, SkillEntry>,
}

#[derive(Debug, Deserialize)]
struct LeaderSkillEntry {
    attribute: String,
    amount: u32,
    area: String,
    element: Option<String>,
}

// ---------------------------------------------------------------------------
// Public domain types
// ---------------------------------------------------------------------------

/// Static bestiary entry for one monster family (keyed by `unit_master_id`).
#[derive(Debug, Clone)]
pub struct BestiaryMonster {
    pub master_id: u32,
    pub name: String,
    /// Nom du fichier image local (`unit_icon_XXXX_Y_Z.png`), si connu.
    pub image_filename: Option<String>,
    pub element: u8,    // 1 water, 2 fire, 3 wind, 4 light, 5 dark
    pub archetype: u8,  // 1 attack, 2 defense, 3 hp, 4 support, 5 material
    pub base_stars: u8,
    /// Base stats at level 1 (unawakened values from SWFarm).
    pub base_hp: u32,
    pub base_attack: u32,
    pub base_defense: u32,
    pub base_speed: u32,
    pub base_crit_rate: u32,
    pub base_crit_dmg: u32,
    pub base_resist: u32,
    pub base_accuracy: u32,
    /// Stats at max level for the natural star grade (level scaling reference).
    pub max_lvl_hp: u32,
    pub max_lvl_attack: u32,
    pub max_lvl_defense: u32,
    /// Skill master ids (Com2Us) in slot order.
    pub skill_ids: Vec<u32>,
    pub leader_skill: Option<LeaderSkill>,
}

#[derive(Debug, Clone)]
pub struct LeaderSkill {
    pub attribute: String,
    pub amount: u32,
    pub area: String, // "General" or element-restricted
    pub element: Option<String>,
}

#[derive(Debug, Clone)]
pub struct BestiarySkill {
    pub skill_id: u32,
    /// Human-readable skill name (from skill.json).
    pub name: String,
    /// Description lisible de la compétence (ex: "Bites your enemy...").
    pub description: String,
    /// -1 for passives / unused skills.
    pub slot: i32,
    pub passive: bool,
    pub cooltime: Option<u32>,
    pub max_level: u32,
    /// Human-readable formula, e.g. `"3.8*{ATK}"`.
    pub multiplier: Option<String>,
    /// Machine-readable multiplier tree, e.g. `[["ATK","*",3.8]]`.
    pub multiplier_raw: Option<serde_json::Value>,
    pub scales_with: Vec<String>,
    /// Progression des bonus par niveau (ex: ["Damage +5%", "Damage +15%"]).
    pub levelup: Vec<String>,
    /// Effets de la compétence (ex: ["Self-Heal", "Multiplier Formula"]).
    pub effects: Vec<String>,
}

/// The full embedded bestiary, parsed once (lazy) and shared.
pub struct Bestiary {
    monsters: BTreeMap<u32, BestiaryMonster>,
    skills: BTreeMap<u32, BestiarySkill>,
    leader_skills: Vec<LeaderSkill>,
}

impl Bestiary {
    /// Parse the embedded JSON (done once, on first access).
    ///
    /// `base_stars` is normalized at load time: every entry of a monster
    /// family gets the `base_stars` of the family's UNAWAKENED base form
    /// (the entry whose `master_id` has awakening digit 0), which is the
    /// monster's NATURAL star grade. SWFarm stores the star grade of each
    /// awakened form under a different `slug` (e.g. `18601-water-sage-woosa`
    /// = 5★ vs `18601-water-pioneer-woosa` = 6★), so keying by slug is not
    /// enough. Instead the family key is derived from the master_id itself:
    /// for 5-digit ids `ABC DE` → family = `ABC*10 + E` (strips the awakening
    /// digit `D`). E.g. 18601 and 18611 both map to family 1861 → natural 5★.
    pub fn global() -> &'static Bestiary {
        static BESTIARY: LazyLock<Bestiary> = LazyLock::new(|| {
            let raw: BestiaryFile =
                serde_json::from_str(BESTIARY_JSON).expect("embedded bestiary.json is valid");
            /// Family key from a Com2Us master_id: strip the awakening digit
            /// (hundreds place of a 5-digit id). 6-digit ids are left as-is.
            fn family_key(master_id: u32) -> u32 {
                if master_id >= 100_000 {
                    master_id
                } else {
                    (master_id / 100) * 10 + (master_id % 10)
                }
            }
            // Natural stars per family = base_stars of the lowest master_id
            // in the family (the unawakened base form, awakening digit 0).
            let mut natural_by_family: BTreeMap<u32, u8> = BTreeMap::new();
            {
                let mut sorted: Vec<(&u32, &MonsterEntry)> = raw.monsters.iter().collect();
                sorted.sort_by_key(|(id, _)| *id);
                for (id, m) in sorted {
                    natural_by_family
                        .entry(family_key(*id))
                        .or_insert(m.base_stars);
                }
            }
            let monsters = raw
                .monsters
                .into_iter()
                .map(|(id, m)| {
                    let base_stars = natural_by_family
                        .get(&family_key(id))
                        .copied()
                        .unwrap_or(m.base_stars);
                    let leader_skill = m.leader_skill.map(|l| LeaderSkill {
                        attribute: l.attribute,
                        amount: l.amount,
                        area: l.area,
                        element: l.element,
                    });
                    (
                        id,
                        BestiaryMonster {
                            master_id: id,
                            name: m.name,
                            image_filename: m.image_filename,
                            element: m.element,
                            archetype: m.archetype,
                            base_stars,
                            base_hp: m.base_hp,
                            base_attack: m.base_attack,
                            base_defense: m.base_defense,
                            base_speed: m.speed,
                            base_crit_rate: m.crit_rate,
                            base_crit_dmg: m.crit_damage,
                            base_resist: m.resistance,
                            base_accuracy: m.accuracy,
                            max_lvl_hp: m.max_lvl_hp,
                            max_lvl_attack: m.max_lvl_attack,
                            max_lvl_defense: m.max_lvl_defense,
                            skill_ids: m.skills,
                            leader_skill,
                        },
                    )
                })
                .collect();
            let skill_file: SkillFile =
                serde_json::from_str(SKILL_JSON).expect("embedded skill.json is valid");
            let skills = raw
                .skills
                .into_iter()
                .map(|(id, s)| {
                    let skill_info = skill_file
                        .skills
                        .get(&id);
                    let name = skill_info
                        .map(|e| e.name.clone())
                        .unwrap_or_else(|| format!("Compétence {}", id));
                    (
                        id,
                        BestiarySkill {
                            skill_id: id,
                            name,
                            description: skill_info.map(|e| e.description.clone()).unwrap_or_default(),
                            slot: s.slot,
                            passive: s.passive,
                            cooltime: s.cooltime,
                            max_level: s.max_level,
                            multiplier: s.multiplier,
                            multiplier_raw: s.multiplier_raw,
                            scales_with: s.scales_with,
                            levelup: skill_info.map(|e| e.levelup.clone()).unwrap_or_default(),
                            effects: skill_info.map(|e| e.effects.clone()).unwrap_or_default(),
                        },
                    )
                })
                .collect();
            let leader_skills = raw
                .leader_skills
                .into_iter()
                .map(|l| LeaderSkill {
                    attribute: l.attribute,
                    amount: l.amount,
                    area: l.area,
                    element: l.element,
                })
                .collect();
            Bestiary { monsters, skills, leader_skills }
        });
        &BESTIARY
    }

    /// Lookup a monster family by `unit_master_id` (SWEX) == SWFarm `com2us_id`.
    pub fn monster(&self, master_id: u32) -> Option<&BestiaryMonster> {
        self.monsters.get(&master_id)
    }

    /// Lookup a skill by its Com2Us id.
    pub fn skill(&self, skill_id: u32) -> Option<&BestiarySkill> {
        self.skills.get(&skill_id)
    }

    pub fn monster_count(&self) -> usize {
        self.monsters.len()
    }

    pub fn skill_count(&self) -> usize {
        self.skills.len()
    }

    /// All leader skills (attribute, amount, area, element).
    pub fn leader_skills(&self) -> &[LeaderSkill] {
        &self.leader_skills
    }

    pub fn leader_skill_count(&self) -> usize {
        self.leader_skills.len()
    }

    /// Iterate all monster families.
    pub fn monsters(&self) -> impl Iterator<Item = &BestiaryMonster> {
        self.monsters.values()
    }
}

/// Resolve a SWEX monster instance to its bestiary entry, if known.
///
/// `unit_master_id` in SWEX is the Com2Us family id (`com2us_id` in SWFarm),
/// e.g. 24914 = Leah.
pub fn bestiary_entry(master_id: u32) -> Option<&'static BestiaryMonster> {
    Bestiary::global().monster(master_id)
}

/// Base URL des icônes de monstres servies en local (téléchargées par
/// `scripts/download_monster_images.py` dans `public/monsters/`, copiées dans
/// `dist/monsters/` par Trunk au build). L'app est ainsi 100 % autonome,
/// sans dépendance à swarfarm.com.
pub const MONSTER_ICON_BASE: &str = "/monsters/";

/// URL locale de l'icône d'un monstre, ex.
/// `/monsters/unit_icon_0065_1_4.png` (fichier statique servi depuis `dist/`).
/// Returns `None` when the bestiary entry has no image.
pub fn monster_image_url(master_id: u32) -> Option<String> {
    bestiary_entry(master_id)
        .and_then(|e| e.image_filename.as_ref())
        .map(|fn_name| format!("{}{}", MONSTER_ICON_BASE, fn_name))
}

/// Convenience: base stats of a monster at max level for its natural stars.
/// SW level scaling: stat(level) = base + (max_lvl - base) * (level-1) / (max_level-1),
/// with max_level = 10 + 5 * base_stars (6-star => 40). This matches the values
/// shown in game and is used by `mechanics`.
pub fn stat_at_level(base: u32, max_lvl_stat: u32, base_stars: u8, level: u16) -> u32 {
    let max_level = 10 + 5 * base_stars as u32;
    if level as u32 >= max_level {
        return max_lvl_stat;
    }
    if level <= 1 {
        return base;
    }
    let frac = (level as u32 - 1) as f64 / (max_level - 1) as f64;
    (base as f64 + (max_lvl_stat as f64 - base as f64) * frac).round() as u32
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bestiary_loads() {
        let b = Bestiary::global();
        assert!(b.monster_count() > 3000, "full bestiary loaded: {}", b.monster_count());
        assert!(b.skill_count() > 5000);
    }

    #[test]
    fn base_stars_is_natural_rarity_of_family() {
        let b = Bestiary::global();
        // Leah (24914, light Blade Dancer) is NATURAL 4★: the whole family
        // (slug 24904-light-blade-dancer-leah) must report base_stars = 4,
        // even though the awakened form 24914 was stored as 5★ by SWFarm.
        let leah = b.monster(24914).unwrap();
        assert_eq!(leah.base_stars, 4, "Leah natural stars");
        let base_form = b.monster(24904).unwrap();
        assert_eq!(base_form.base_stars, 4);
        // Dagora water (10731, awakened 6★ form) is NATURAL 3★.
        let dagora = b.monster(10731).unwrap();
        assert_eq!(dagora.base_stars, 3, "Dagora natural stars");
        // Veromos (19215, awakened form) is NATURAL 5★ (ifrit family).
        let veromos = b.monster(19215).unwrap();
        assert_eq!(veromos.base_stars, 5, "Veromos natural stars");
        // Belladeon (11014) natural 3★.
        assert_eq!(b.monster(11014).unwrap().base_stars, 3);
        // Chasun (18313) natural 4★.
        assert_eq!(b.monster(18313).unwrap().base_stars, 4);
        // Awakened forms whose SWFarm slug differs from the base form must
        // still inherit the family's natural stars (family key strips the
        // awakening digit): Woosa 18611 → family 1861 (base 18601 = 5★).
        assert_eq!(b.monster(18611).unwrap().base_stars, 5, "Woosa natural 5★");
        assert_eq!(b.monster(18612).unwrap().base_stars, 5, "Chiwu natural 5★");
        assert_eq!(b.monster(18613).unwrap().base_stars, 5, "Pungbaek natural 5★");
        assert_eq!(b.monster(35513).unwrap().base_stars, 5, "Dr. Christoph natural 5★");
        assert_eq!(b.monster(25711).unwrap().base_stars, 5, "Liam natural 5★");
        assert_eq!(b.monster(27314).unwrap().base_stars, 5, "Altaïr natural 5★");
    }

    #[test]
    fn known_monsters_present() {
        let b = Bestiary::global();
        // 24914 = Leah (present in the real player export), 11314 = Elpuria (light ifrit... actually wind serpent? just check presence)
        let leah = b.monster(24914).expect("Leah (24914)");
        assert_eq!(leah.name, "Leah");
        assert_eq!(leah.element, 4); // Light
        assert!(!leah.skill_ids.is_empty());
        let s = b.skill(leah.skill_ids[0]).expect("first skill of Leah");
        assert!(s.multiplier.is_some(), "Leah S1 has a damage multiplier");
    }

    #[test]
    fn level_scaling_matches_reference() {
        // Forest Keeper fire (12302): base_hp 1170, max_lvl_hp 6420 at 1 star (max lvl 15)
        let b = Bestiary::global();
        let fk = b.monster(12302).unwrap();
        assert_eq!(stat_at_level(fk.base_hp, fk.max_lvl_hp, fk.base_stars, 1), fk.base_hp);
        assert_eq!(stat_at_level(fk.base_hp, fk.max_lvl_hp, fk.base_stars, 15), fk.max_lvl_hp);
        // Mid-level is strictly between.
        let mid = stat_at_level(fk.base_hp, fk.max_lvl_hp, fk.base_stars, 8);
        assert!(mid > fk.base_hp && mid < fk.max_lvl_hp);
    }

    /// Every `skill_id` referenced by a monster in the embedded bestiary
    /// must resolve in `Bestiary::skill`.
    #[test]
    fn all_bestiary_monsters_resolve_skills() {
        let b = Bestiary::global();
        let mut checked_monsters = 0;
        let mut checked_skills = 0;
        for m in b.monsters() {
            for &sid in &m.skill_ids {
                assert!(
                    b.skill(sid).is_some(),
                    "skill {} on monster {} ({}) not in bestiary",
                    sid,
                    m.master_id,
                    m.name
                );
                checked_skills += 1;
            }
            checked_monsters += 1;
        }
        assert!(checked_monsters > 3000);
        assert!(checked_skills > 5000);
    }

    #[test]
    fn leader_skill_table_available() {
        // SWFarm's monster list endpoint currently returns `leader_skill: null`
        // for every monster, so per-monster leader skills are not wired yet;
        // the standalone leader-skill table (260 entries) is embedded and
        // queryable through `Bestiary::leader_skills()`.
        let b = Bestiary::global();
        assert!(b.leader_skill_count() >= 260);
        let first = &b.leader_skills()[0];
        assert!(!first.attribute.is_empty());
        assert!(first.amount > 0);
    }
}
