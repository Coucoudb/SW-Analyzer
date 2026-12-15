//! Data model for Summoners War entities: runes, artefacts, monster
//! instances and the player box, parsed from the SWEX JSON export.
//!
//! Wire structs (`Swx*`) mirror the SWEX JSON exactly (serde, `#[serde(default)]`
//! so missing keys never break parsing); domain structs (`Rune`, `Artifact`,
//! `Monster`, `PlayerBox`) are the compact representation used by the engine.
//!
//! This crate is pure Rust: no `web-sys`, it compiles natively for tests.

use serde::{Deserialize, Serialize};
use std::borrow::Cow;

// ---------------------------------------------------------------------------
// Robust text decoding / JSON sanitizing
//
// Browser file reading (`FileReader.read_as_text`) and SWEX exports do not
// always agree on encoding, and some exports contain raw control characters
// inside JSON strings (e.g. a `wizard_name` with `ℬℒ~` prefixes is fine, but
// a stray 0x00-0x1F byte makes serde_json fail with "EOF while parsing a
// string"). The helpers below normalize the raw bytes into a parseable
// UTF-8 JSON document without altering string values.
// ---------------------------------------------------------------------------

/// Decode raw file bytes into text, handling UTF-8 / UTF-16 / UTF-32 BOMs and
/// BOM-less UTF-16 heuristics. Returns UTF-8 text (BOM stripped).
pub fn decode_swx_bytes(bytes: &[u8]) -> Result<Cow<'_, str>, String> {
    // UTF-8 BOM
    if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return std::str::from_utf8(rest)
            .map(Cow::Borrowed)
            .map_err(|e| format!("UTF-8 invalide après le BOM : {e}"));
    }
    // UTF-32LE BOM (FF FE 00 00) must be tested before UTF-16LE (FF FE).
    if bytes.starts_with(&[0xFF, 0xFE, 0x00, 0x00]) {
        return decode_utf32(&bytes[4..], true);
    }
    // UTF-32BE BOM
    if bytes.starts_with(&[0x00, 0x00, 0xFE, 0xFF]) {
        return decode_utf32(&bytes[4..], false);
    }
    // UTF-16LE BOM
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        return decode_utf16(rest, true);
    }
    // UTF-16BE BOM
    if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        return decode_utf16(rest, false);
    }
    // BOM-less UTF-16 heuristic: JSON starts with '{' (0x7B) or '[' (0x5B),
    // so in UTF-16 one of the first two bytes is 0x00.
    if bytes.len() >= 4 && (bytes[0] == 0x00 || bytes[1] == 0x00) {
        // Count NULs on even vs odd positions over a sample window.
        let window = &bytes[..bytes.len().min(4096)];
        let even_nuls = window.iter().step_by(2).filter(|&&b| b == 0).count();
        let odd_nuls = window.iter().skip(1).step_by(2).filter(|&&b| b == 0).count();
        let pairs = window.len() / 2;
        if even_nuls * 3 > pairs && odd_nuls * 10 < pairs {
            return decode_utf16(bytes, false); // big-endian: 00 7B
        }
        if odd_nuls * 3 > pairs && even_nuls * 10 < pairs {
            return decode_utf16(bytes, true); // little-endian: 7B 00
        }
    }
    // Default: UTF-8 (what SWEX normally produces).
    std::str::from_utf8(bytes)
        .map(Cow::Borrowed)
        .map_err(|e| format!("Le fichier n'est pas de l'UTF-8 valide : {e}"))
}

fn decode_utf16(units: &[u8], little_endian: bool) -> Result<Cow<'static, str>, String> {
    if units.len() % 2 != 0 {
        return Err("UTF-16 tronqué (nombre impair d'octets)".into());
    }
    let mut v: Vec<u16> = Vec::with_capacity(units.len() / 2);
    for pair in units.chunks(2) {
        let u = if little_endian {
            u16::from_le_bytes([pair[0], pair[1]])
        } else {
            u16::from_be_bytes([pair[0], pair[1]])
        };
        v.push(u);
    }
    String::from_utf16(&v)
        .map(Cow::Owned)
        .map_err(|e| format!("UTF-16 invalide : {e}"))
}

fn decode_utf32(units: &[u8], little_endian: bool) -> Result<Cow<'static, str>, String> {
    if units.len() % 4 != 0 {
        return Err("UTF-32 tronqué (taille non multiple de 4)".into());
    }
    let mut out = String::with_capacity(units.len() / 4);
    for quad in units.chunks(4) {
        let n = if little_endian {
            u32::from_le_bytes([quad[0], quad[1], quad[2], quad[3]])
        } else {
            u32::from_be_bytes([quad[0], quad[1], quad[2], quad[3]])
        };
        let ch = char::from_u32(n).ok_or_else(|| format!("point de code UTF-32 invalide : U+{n:08X}"))?;
        out.push(ch);
    }
    Ok(Cow::Owned(out))
}

/// Replace raw control characters (< U+0020) that are illegal in JSON:
/// inside a string they become their `\u00XX` escape (value preserved),
/// outside a string they become a plain space (structural position).
/// `\t`, `\n`, `\r` are legal JSON whitespace and are left untouched.
pub fn sanitize_json_control_chars(input: &str) -> Cow<'_, str> {
    let needs_fix = input
        .bytes()
        .any(|b| b < 0x20 && b != b'\t' && b != b'\n' && b != b'\r');
    if !needs_fix {
        return Cow::Borrowed(input);
    }
    let mut out = String::with_capacity(input.len());
    let mut in_string = false;
    let mut escaped = false;
    for ch in input.chars() {
        let code = ch as u32;
        if in_string {
            if escaped {
                out.push(ch);
                escaped = false;
            } else if ch == '\\' {
                out.push(ch);
                escaped = true;
            } else if ch == '"' {
                out.push(ch);
                in_string = false;
            } else if code < 0x20 {
                // Illegal raw control char inside a string: escape it so the
                // parser accepts it and the value is preserved verbatim.
                out.push_str(&format!("\\u{code:04x}"));
            } else {
                out.push(ch);
            }
        } else if ch == '"' {
            in_string = true;
            out.push(ch);
        } else if code < 0x20 && ch != '\t' && ch != '\n' && ch != '\r' {
            out.push(' ');
        } else {
            out.push(ch);
        }
    }
    Cow::Owned(out)
}

// ---------------------------------------------------------------------------
// Enumerations (SWEX numeric ids kept as-is; see `data` crate / SWEX docs)
// ---------------------------------------------------------------------------

/// Rune set (`set_id` in SWEX).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(from = "u8", into = "u8")]
#[repr(u8)]
pub enum RuneSet {
    Energy = 1,
    Guard = 2,
    Swift = 3,
    Blade = 4,
    Rage = 5,
    Focus = 6,
    Endure = 7,
    Fatal = 8,
    Despair = 10,
    Vampire = 11,
    Violent = 13,
    Nemesis = 14,
    Will = 15,
    Shield = 16,
    Revenge = 17,
    Destroy = 18,
    Fight = 19,
    Determination = 20,
    Enhance = 21,
    Accuracy = 22,
    Tolerance = 23,
    Intangible = 24,
    Fight2 = 25, // second "Fight"-style set id seen in exports
    Other(u8),
}

impl From<u8> for RuneSet {
    fn from(v: u8) -> Self {
        match v {
            1 => RuneSet::Energy,
            2 => RuneSet::Guard,
            3 => RuneSet::Swift,
            4 => RuneSet::Blade,
            5 => RuneSet::Rage,
            6 => RuneSet::Focus,
            7 => RuneSet::Endure,
            8 => RuneSet::Fatal,
            10 => RuneSet::Despair,
            11 => RuneSet::Vampire,
            13 => RuneSet::Violent,
            14 => RuneSet::Nemesis,
            15 => RuneSet::Will,
            16 => RuneSet::Shield,
            17 => RuneSet::Revenge,
            18 => RuneSet::Destroy,
            19 => RuneSet::Fight,
            20 => RuneSet::Determination,
            21 => RuneSet::Enhance,
            22 => RuneSet::Accuracy,
            23 => RuneSet::Tolerance,
            24 => RuneSet::Intangible,
            25 => RuneSet::Fight2,
            other => RuneSet::Other(other),
        }
    }
}

impl From<RuneSet> for u8 {
    fn from(s: RuneSet) -> u8 {
        match s {
            RuneSet::Energy => 1,
            RuneSet::Guard => 2,
            RuneSet::Swift => 3,
            RuneSet::Blade => 4,
            RuneSet::Rage => 5,
            RuneSet::Focus => 6,
            RuneSet::Endure => 7,
            RuneSet::Fatal => 8,
            RuneSet::Despair => 10,
            RuneSet::Vampire => 11,
            RuneSet::Violent => 13,
            RuneSet::Nemesis => 14,
            RuneSet::Will => 15,
            RuneSet::Shield => 16,
            RuneSet::Revenge => 17,
            RuneSet::Destroy => 18,
            RuneSet::Fight => 19,
            RuneSet::Determination => 20,
            RuneSet::Enhance => 21,
            RuneSet::Accuracy => 22,
            RuneSet::Tolerance => 23,
            RuneSet::Intangible => 24,
            RuneSet::Fight2 => 25,
            RuneSet::Other(v) => v,
        }
    }
}

impl RuneSet {
    /// Set bonus size: 4-piece sets vs 2-piece sets (SW mechanics).
    pub fn pieces_for_bonus(self) -> u8 {
        match self {
            RuneSet::Violent | RuneSet::Despair | RuneSet::Rage | RuneSet::Vampire
            | RuneSet::Fatal | RuneSet::Swift => 4,
            _ => 2,
        }
    }
}

/// Rune / substat stat type (`pri_eff[0]`, `sec_eff[i][0]`, `prefix_eff[0]`).
/// Ids 1-12 as in SWEX; percentages vs flat values are distinguished by id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(from = "u8", into = "u8")]
#[repr(u8)]
pub enum StatType {
    HpFlat = 1,
    HpPct = 2,
    AtkFlat = 3,
    AtkPct = 4,
    DefFlat = 5,
    DefPct = 6,
    Spd = 8,
    CritRate = 9,
    CritDmg = 10,
    Resist = 11,
    Accuracy = 12,
    Other(u8),
}

impl From<u8> for StatType {
    fn from(v: u8) -> Self {
        match v {
            1 => StatType::HpFlat,
            2 => StatType::HpPct,
            3 => StatType::AtkFlat,
            4 => StatType::AtkPct,
            5 => StatType::DefFlat,
            6 => StatType::DefPct,
            8 => StatType::Spd,
            9 => StatType::CritRate,
            10 => StatType::CritDmg,
            11 => StatType::Resist,
            12 => StatType::Accuracy,
            other => StatType::Other(other),
        }
    }
}

impl From<StatType> for u8 {
    fn from(s: StatType) -> u8 {
        match s {
            StatType::HpFlat => 1,
            StatType::HpPct => 2,
            StatType::AtkFlat => 3,
            StatType::AtkPct => 4,
            StatType::DefFlat => 5,
            StatType::DefPct => 6,
            StatType::Spd => 8,
            StatType::CritRate => 9,
            StatType::CritDmg => 10,
            StatType::Resist => 11,
            StatType::Accuracy => 12,
            StatType::Other(v) => v,
        }
    }
}

impl StatType {
    /// True when the value is a percentage (applies to base stats).
    pub fn is_percent(self) -> bool {
        matches!(
            self,
            StatType::HpPct | StatType::AtkPct | StatType::DefPct | StatType::CritRate | StatType::CritDmg | StatType::Resist | StatType::Accuracy
        )
    }
}

/// Monster element (`attribute` in SWEX).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(from = "u8", into = "u8")]
#[repr(u8)]
pub enum Element {
    Water = 1,
    Fire = 2,
    Wind = 3,
    Light = 4,
    Dark = 5,
    Other(u8),
}

impl From<u8> for Element {
    fn from(v: u8) -> Self {
        match v {
            1 => Element::Water,
            2 => Element::Fire,
            3 => Element::Wind,
            4 => Element::Light,
            5 => Element::Dark,
            other => Element::Other(other),
        }
    }
}

impl From<Element> for u8 {
    fn from(e: Element) -> u8 {
        match e {
            Element::Water => 1,
            Element::Fire => 2,
            Element::Wind => 3,
            Element::Light => 4,
            Element::Dark => 5,
            Element::Other(v) => v,
        }
    }
}

/// Artefact type (`unit_style` in SWEX) : attaque, défense, PV ou support.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(from = "u8", into = "u8")]
#[repr(u8)]
pub enum ArtifactStyle {
    Attack = 1,
    Defense = 2,
    Hp = 3,
    Support = 4,
    Other(u8),
}

impl From<u8> for ArtifactStyle {
    fn from(v: u8) -> Self {
        match v {
            1 => ArtifactStyle::Attack,
            2 => ArtifactStyle::Defense,
            3 => ArtifactStyle::Hp,
            4 => ArtifactStyle::Support,
            other => ArtifactStyle::Other(other),
        }
    }
}

impl From<ArtifactStyle> for u8 {
    fn from(s: ArtifactStyle) -> u8 {
        match s {
            ArtifactStyle::Attack => 1,
            ArtifactStyle::Defense => 2,
            ArtifactStyle::Hp => 3,
            ArtifactStyle::Support => 4,
            ArtifactStyle::Other(v) => v,
        }
    }
}

// ---------------------------------------------------------------------------
// SWEX wire structs
// ---------------------------------------------------------------------------

/// `[type, value]` effect pair used by `pri_eff` / `prefix_eff`.
/// SWEX encodes it as a 2-element JSON array `[type, value]`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "EffectTuple", into = "EffectTuple")]
pub struct Effect {
    pub typ: u8,
    pub value: i32,
}

/// Helper so `#[serde(from)]` works with arrays of any length >= 2.
#[derive(Serialize, Deserialize)]
struct EffectTuple(#[serde(deserialize_with = "de_pair")] (u8, i32));

fn de_pair<'de, D>(d: D) -> Result<(u8, i32), D::Error>
where
    D: serde::Deserializer<'de>,
{
    let v = Vec::<i32>::deserialize(d)?;
    let get = |i: usize| v.get(i).copied().unwrap_or(0);
    Ok((get(0) as u8, get(1)))
}

impl From<EffectTuple> for Effect {
    fn from(t: EffectTuple) -> Self {
        Effect { typ: t.0.0, value: t.0.1 }
    }
}

impl From<Effect> for EffectTuple {
    fn from(e: Effect) -> Self {
        EffectTuple((e.typ, e.value))
    }
}

/// `[type, value, innate, grind, gem]` substat used by `sec_eff`.
/// SWEX encodes it as a JSON array (trailing fields may be absent).
///
/// - index 2 (`innate`) : 1 when the line was modified by a gem/enchantment.
/// - index 3 (`grind`)  : grindstone bonus applied to this line.
/// - index 4 (`gem`)    : **0 when the line is NOT gemmed**; when the line IS
///   gemmed (`innate == 1`), `gem` holds the value added by the gem (the
///   SWEX export stores the post-gem value in `value`). The pre-gem value
///   is therefore `value - gem` when `gem > 0`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "Vec<i32>", into = "Vec<i32>")]
pub struct SubEffect {
    pub typ: u8,
    pub value: i32,
    pub innate: u8,
    pub grind: u8,
    /// Value added by the gem/enchantment (0 = line not gemmed).
    pub gem: i32,
}

impl SubEffect {
    /// True when this line was modified by a gem/enchantment.
    pub fn is_gemmed(&self) -> bool {
        self.innate == 1 && self.gem > 0
    }

    /// Gem-added portion of the line: `gem` when the line is gemmed
    /// (`innate == 1` and `gem > 0`), else 0.
    pub fn gem_delta(&self) -> i32 {
        if self.is_gemmed() {
            self.gem
        } else {
            0
        }
    }

    /// Pre-gem (original) value of the line: `value - gem` when gemmed, else
    /// `value`.
    pub fn base_value(&self) -> i32 {
        if self.is_gemmed() {
            self.value - self.gem
        } else {
            self.value
        }
    }
}

impl From<Vec<i32>> for SubEffect {
    fn from(v: Vec<i32>) -> Self {
        let get = |i: usize| v.get(i).copied().unwrap_or(0);
        SubEffect {
            typ: get(0) as u8,
            value: get(1),
            innate: get(2) as u8,
            grind: get(3) as u8,
            gem: get(4),
        }
    }
}

impl From<SubEffect> for Vec<i32> {
    fn from(s: SubEffect) -> Self {
        vec![s.typ as i32, s.value, s.innate as i32, s.grind as i32, s.gem]
    }
}

/// Deserialize a JSON array of numbers (ints or floats) into `Vec<i32>`,
/// rounding floats to the nearest integer.
fn de_num_vec<'de, D>(d: D) -> Result<Vec<i32>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let v = Option::<Vec<serde_json::Number>>::deserialize(d)?.unwrap_or_default();
    Ok(v.iter().map(num_to_i32).collect())
}

fn de_num_vecvec<'de, D>(d: D) -> Result<Vec<Vec<i32>>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let v = Option::<Vec<Vec<serde_json::Number>>>::deserialize(d)?.unwrap_or_default();
    Ok(v.iter().map(|row| row.iter().map(num_to_i32).collect()).collect())
}

/// Deserialize a JSON array of arrays of numbers into `Vec<Vec<f64>>`,
/// keeping fractional values (e.g. `0.3` for `0.3%` artifact sub-effects).
fn de_num_vecvec_f64<'de, D>(d: D) -> Result<Vec<Vec<f64>>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let v = Option::<Vec<Vec<serde_json::Number>>>::deserialize(d)?.unwrap_or_default();
    Ok(v.iter().map(|row| row.iter().map(num_to_f64).collect()).collect())
}

fn num_to_i32(n: &serde_json::Number) -> i32 {
    if let Some(i) = n.as_i64() {
        i as i32
    } else if let Some(f) = n.as_f64() {
        f.round() as i32
    } else {
        0
    }
}

fn num_to_f64(n: &serde_json::Number) -> f64 {
    if let Some(i) = n.as_i64() {
        i as f64
    } else if let Some(f) = n.as_f64() {
        f
    } else {
        0.0
    }
}

/// One rune exactly as found in SWEX (`runes[]` or embedded in `unit_list[].runes[]`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SwxRune {
    pub rune_id: u64,
    #[serde(default)]
    pub wizard_id: u64,
    /// 1 = equipped on a monster, 2 = in inventory.
    #[serde(default)]
    pub occupied_type: u8,
    /// Monster `unit_id` when `occupied_type == 1`, else 0.
    #[serde(default)]
    pub occupied_id: u64,
    /// Slot 1-6.
    pub slot_no: u8,
    /// Star rank (1-6); SWEX also uses 15/16 for ancient runes.
    #[serde(default)]
    pub rank: u8,
    /// Rune grade (class) 1-6; SWEX also uses 15/16 for ancient.
    #[serde(default)]
    pub class: u8,
    pub set_id: u8,
    #[serde(default)]
    pub upgrade_limit: u8,
    #[serde(default)]
    pub upgrade_curr: u8,
    /// Raw base value (encoded: flat/pct value of the main stat).
    #[serde(default)]
    pub base_value: i32,
    #[serde(default)]
    pub sell_value: i32,
    pub pri_eff: Effect,
    #[serde(default)]
    pub prefix_eff: Effect,
    #[serde(default)]
    pub sec_eff: Vec<SubEffect>,
    /// Ancient flag / extra rarity marker.
    #[serde(default)]
    pub extra: u8,
}

/// One artefact as found in SWEX (`artifacts[]` or `unit_list[].artifacts[]`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SwxArtifact {
    pub rid: u64,
    #[serde(default)]
    pub wizard_id: u64,
    /// 0 = inventory; 1/2 = equipped (weapon slot / armor slot) via `occupied_id`.
    #[serde(default)]
    pub occupied_id: u64,
    #[serde(default)]
    pub slot: u8,
    /// 1 = weapon (left), 2 = armor (right). SWEX key is `type`.
    #[serde(rename = "type", alias = "typ")]
    pub typ: u8,
    /// Element of the artefact (0 = none); 98 seen for special ones.
    #[serde(default)]
    pub attribute: u8,
    #[serde(default)]
    pub unit_style: u8,
    #[serde(default)]
    pub natural_rank: u8,
    #[serde(default)]
    pub rank: u8,
    #[serde(default)]
    pub level: u8,
    /// `[effect_id, value, level, ?, ?]` main effect (100/101/102 = flat HP/ATK/DEF).
    #[serde(default, deserialize_with = "de_num_vec")]
    pub pri_effect: Vec<i32>,
    /// Secondary effects; SWEX emits fractional values (e.g. `0.3` for `0.3%`)
    /// for percent-based rolls, so we keep them as `f64` to preserve precision.
    #[serde(default, deserialize_with = "de_num_vecvec_f64")]
    pub sec_effects: Vec<Vec<f64>>,
    #[serde(default)]
    pub locked: u8,
    #[serde(default)]
    pub source: u32,
    #[serde(default)]
    pub extra: Vec<i32>,
    #[serde(default)]
    pub date_add: String,
    #[serde(default)]
    pub date_mod: String,
}

/// One relic as embedded in `unit_list[].relics[]`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SwxRelic {
    pub rid: u64,
    #[serde(default)]
    pub wizard_id: u64,
    /// Relic type (1 = arme, etc.).
    #[serde(default)]
    pub r#type: u8,
    #[serde(default)]
    pub upgrade_curr: u8,
    #[serde(default)]
    pub durability: u32,
    #[serde(default)]
    pub locked: u8,
    /// `[effect_id, value]` main effect.
    #[serde(default)]
    pub pri_effect: Vec<i32>,
    /// `[effect_id, value, level]` secondary effect.
    #[serde(default)]
    pub sec_effect: Vec<i32>,
    #[serde(default)]
    pub source: u32,
    #[serde(default)]
    pub extra: Vec<serde_json::Value>,
}

/// One monster instance in `unit_list[]`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SwxUnit {
    pub unit_id: u64,
    #[serde(default)]
    pub wizard_id: u64,
    /// Bestiary id (`unit_master_id`, e.g. 24914 = Leah).
    pub unit_master_id: u32,
    #[serde(default)]
    pub unit_level: u16,
    /// Star class (awakened grade) 1-6.
    #[serde(default)]
    pub class: u8,
    #[serde(default)]
    pub attribute: u8,
    // Current stats at `unit_level` (as displayed in game, runes included).
    #[serde(default)]
    pub con: i32,
    #[serde(default)]
    pub atk: i32,
    #[serde(default)]
    pub def: i32,
    #[serde(default)]
    pub spd: i32,
    #[serde(default)]
    pub critical_rate: i32,
    #[serde(default)]
    pub critical_damage: i32,
    #[serde(default)]
    pub resist: i32,
    #[serde(default)]
    pub accuracy: i32,
    #[serde(default)]
    pub experience: u64,
    /// `[[skill_master_id, level], ...]`
    #[serde(default)]
    pub skills: Vec<Vec<i32>>,
    #[serde(default)]
    pub runes: Vec<SwxRune>,
    #[serde(default)]
    pub artifacts: Vec<SwxArtifact>,
    #[serde(default)]
    pub relics: Vec<SwxRelic>,
    #[serde(default)]
    pub homunculus: u8,
    #[serde(default)]
    pub homunculus_name: String,
    #[serde(default)]
    pub costume_master_id: u32,
    #[serde(default)]
    pub create_time: String,
    #[serde(default)]
    pub source: u8,
}

/// Top-level SWEX export (`HubUserLogin` response). Only the keys used by the
/// optimizer are strongly typed; everything else is ignored.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SwxExport {
    #[serde(default)]
    pub command: String,
    #[serde(default)]
    pub ret_code: i32,
    #[serde(default)]
    pub wizard_id: u64,
    #[serde(default)]
    pub wizard_info: Option<serde_json::Value>,
    #[serde(default)]
    pub account_info: Option<serde_json::Value>,
    /// Monsters owned (each embeds its equipped runes & artefacts).
    #[serde(default)]
    pub unit_list: Vec<SwxUnit>,
    /// Runes in inventory (`occupied_type == 2`).
    #[serde(default)]
    pub runes: Vec<SwxRune>,
    /// Artefacts in inventory (`slot == 0`).
    #[serde(default)]
    pub artifacts: Vec<SwxArtifact>,
    /// Relics in inventory (not equipped on any monster), under the top-level
    /// `relics` key of the SWEX export. Equipped ones are embedded in
    /// `unit_list[].relics[]`.
    #[serde(default)]
    pub relics: Vec<SwxRelic>,
    #[serde(default)]
    pub rune_lock_list: Vec<serde_json::Value>,
    #[serde(default)]
    pub inventory_info: Vec<serde_json::Value>,
    #[serde(default)]
    pub tvalue: i64,
    #[serde(default)]
    pub tvaluelocal: i64,
}

// ---------------------------------------------------------------------------
// Domain structs (compact representation used by the engine)
// ---------------------------------------------------------------------------

/// A rune in domain form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rune {
    pub id: u64,
    pub slot: u8, // 1-6
    pub set: RuneSet,
    pub stars: u8,
    pub grade: u8, // class
    pub level: u8, // upgrade_curr
    pub max_level: u8, // upgrade_limit
    pub main: Effect,
    pub innate: Effect, // prefix_eff
    pub subs: Vec<SubEffect>,
    pub sell_value: i32,
    /// Monster `unit_id` this rune is equipped on, `None` if free.
    pub equipped_on: Option<u64>,
    pub ancient: bool, // extra / rank >= 15 markers
}

impl Rune {
    pub fn from_swx(r: &SwxRune) -> Self {
        let equipped_on = if r.occupied_type == 1 && r.occupied_id != 0 {
            Some(r.occupied_id)
        } else {
            None
        };
        Rune {
            id: r.rune_id,
            slot: r.slot_no,
            set: RuneSet::from(r.set_id),
            stars: r.rank,
            grade: r.class,
            level: r.upgrade_curr,
            max_level: r.upgrade_limit,
            main: r.pri_eff,
            innate: r.prefix_eff,
            subs: r.sec_eff.clone(),
            sell_value: r.sell_value,
            equipped_on,
            ancient: r.rank >= 15 || r.class >= 15,
        }
    }
}

/// An artefact in domain form.
#[derive(Debug, Clone, PartialEq)]
pub struct Artifact {
    pub id: u64,
    /// 1 = weapon, 2 = armor.
    pub kind: u8,
    /// Element of the artefact (0 = none, 1-5 = water/fire/wind/light/dark).
    pub element: u8,
    /// Artefact type/style: attack, defense, HP or support.
    pub style: u8,
    pub level: u8,
    pub rank: u8,
    /// Main effect `[id, value, level, ..]`; id 100/101/102 = HP/ATK/DEF flat.
    pub main: Vec<i32>,
    /// Secondary effects with fractional precision preserved (`0.3` = `0.3%`).
    pub subs: Vec<Vec<f64>>,
    pub locked: bool,
    pub equipped_on: Option<u64>,
}

impl Artifact {
    pub fn from_swx(a: &SwxArtifact) -> Self {
        let equipped_on = if a.occupied_id != 0 { Some(a.occupied_id) } else { None };
        Artifact {
            id: a.rid,
            kind: a.typ,
            element: a.attribute,
            style: a.unit_style,
            level: a.level,
            rank: a.rank,
            main: a.pri_effect.clone(),
            subs: a.sec_effects.clone(),
            locked: a.locked != 0,
            equipped_on,
        }
    }
}

/// A relic owned by the player (attached to a monster).
#[derive(Debug, Clone, PartialEq)]
pub struct Relic {
    pub id: u64,
    pub kind: u8,
    pub level: u8,
    pub durability: u32,
    pub locked: bool,
    pub main: Vec<i32>,
    pub sub: Vec<i32>,
    pub equipped_on: Option<u64>,
}

impl Relic {
    /// Build a relic from a SWEX entry. `unit_id` is `Some` when the relic is
    /// embedded in `unit_list[].relics[]` (equipped), `None` when it comes from
    /// the top-level `relic_list` (inventory).
    pub fn from_swx(r: &SwxRelic, unit_id: Option<u64>) -> Self {
        Relic {
            id: r.rid,
            kind: r.r#type,
            level: r.upgrade_curr,
            durability: r.durability,
            locked: r.locked != 0,
            main: r.pri_effect.clone(),
            sub: r.sec_effect.clone(),
            equipped_on: unit_id,
        }
    }
}

/// A monster owned by the player, with its equipped gear.
#[derive(Debug, Clone)]
pub struct Monster {
    pub unit_id: u64,
    pub master_id: u32,
    pub level: u16,
    pub stars: u8,
    pub element: Element,
    // In-game stats at current level (runes included).
    pub hp: i32,
    pub atk: i32,
    pub def: i32,
    pub spd: i32,
    pub crit_rate: i32,
    pub crit_dmg: i32,
    pub resist: i32,
    pub accuracy: i32,
    /// `[[skill_master_id, level], ...]`
    pub skills: Vec<(u32, u8)>,
    pub rune_ids: Vec<u64>,
    pub artifact_ids: Vec<u64>,
    pub relic_ids: Vec<u64>,
}

impl Monster {
    pub fn from_swx(u: &SwxUnit, runes: &[u64], artifacts: &[u64], relics: &[u64]) -> Self {
        Monster {
            unit_id: u.unit_id,
            master_id: u.unit_master_id,
            level: u.unit_level,
            stars: u.class,
            element: Element::from(u.attribute),
            hp: u.con,
            atk: u.atk,
            def: u.def,
            spd: u.spd,
            crit_rate: u.critical_rate,
            crit_dmg: u.critical_damage,
            resist: u.resist,
            accuracy: u.accuracy,
            skills: u.skills.iter().filter_map(|s| {
                let id = *s.first()? as u32;
                let lvl = *s.get(1).unwrap_or(&1) as u8;
                Some((id, lvl))
            }).collect(),
            rune_ids: runes.to_vec(),
            artifact_ids: artifacts.to_vec(),
            relic_ids: relics.to_vec(),
        }
    }
}

/// Wizard (account) profile summary from `wizard_info`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct WizardInfo {
    #[serde(default)]
    pub wizard_id: u64,
    #[serde(default)]
    pub wizard_name: String,
    #[serde(default)]
    pub wizard_mana: u64,
    #[serde(default)]
    pub wizard_crystal: u64,
    #[serde(default)]
    pub wizard_crystal_paid: u64,
    #[serde(default)]
    pub wizard_last_login: String,
    #[serde(default)]
    pub wizard_last_country: String,
    #[serde(default)]
    pub wizard_last_lang: String,
    #[serde(default)]
    pub wizard_level: u32,
    #[serde(default)]
    pub experience: u64,
    #[serde(default)]
    pub wizard_energy: u32,
    #[serde(default)]
    pub energy_max: u32,
    #[serde(default)]
    pub arena_energy: u32,
    #[serde(default)]
    pub arena_energy_max: u32,
    #[serde(default)]
    pub social_point_current: u32,
    #[serde(default)]
    pub social_point_max: u32,
    #[serde(default)]
    pub honor_point: u32,
    #[serde(default)]
    pub guild_point: u32,
}

/// The whole player box: profile + monsters + all runes + artefacts + relics.
#[derive(Debug, Clone, Default)]
pub struct PlayerBox {
    pub wizard_id: u64,
    pub export_time: i64,
    pub wizard: WizardInfo,
    pub monsters: Vec<Monster>,
    /// All runes (inventory + equipped), indexed by position in this Vec.
    pub runes: Vec<Rune>,
    pub artifacts: Vec<Artifact>,
    pub relics: Vec<Relic>,
}

impl PlayerBox {
    /// Parse a SWEX JSON export (already decoded to `&str`) and build the box.
    /// Raw control characters inside strings are escaped before parsing.
    pub fn from_swx_json(json: &str) -> Result<Self, serde_json::Error> {
        let sanitized = sanitize_json_control_chars(json);
        let export: SwxExport = serde_json::from_str(&sanitized)?;
        Ok(Self::from_swx(&export))
    }

    /// Parse raw export bytes (as read from disk / browser File API).
    /// Handles UTF-8/16/32 encodings and sanitizes illegal control chars.
    pub fn from_swx_bytes(bytes: &[u8]) -> Result<Self, String> {
        let text = decode_swx_bytes(bytes)?;
        Self::from_swx_json(&text).map_err(|e| {
            let (line, col) = (e.line(), e.column());
            format!("JSON invalide (ligne {line}, colonne {col}) : {e}")
        })
    }

    pub fn from_swx(export: &SwxExport) -> Self {
        let mut runes = Vec::with_capacity(export.runes.len() + 1024);
        let mut artifacts = Vec::with_capacity(export.artifacts.len() + 512);
        let mut relics = Vec::new();
        let mut monsters = Vec::with_capacity(export.unit_list.len());

        // Inventory runes/artifacts/relics first (not equipped on any monster).
        runes.extend(export.runes.iter().map(Rune::from_swx));
        artifacts.extend(export.artifacts.iter().map(Artifact::from_swx));
        relics.extend(export.relics.iter().map(|r| Relic::from_swx(r, None)));

        // Monsters with their embedded gear (ids link back into the flat vecs).
        for u in &export.unit_list {
            let rune_ids: Vec<u64> = u.runes.iter().map(|r| r.rune_id).collect();
            let artifact_ids: Vec<u64> = u.artifacts.iter().map(|a| a.rid).collect();
            let relic_ids: Vec<u64> = u.relics.iter().map(|r| r.rid).collect();
            runes.extend(u.runes.iter().map(Rune::from_swx));
            artifacts.extend(u.artifacts.iter().map(Artifact::from_swx));
            relics.extend(u.relics.iter().map(|r| Relic::from_swx(r, Some(u.unit_id))));
            monsters.push(Monster::from_swx(u, &rune_ids, &artifact_ids, &relic_ids));
        }

        let wizard = export
            .wizard_info
            .as_ref()
            .and_then(|w| serde_json::from_value::<WizardInfo>(w.clone()).ok())
            .unwrap_or_default();

        PlayerBox {
            wizard_id: export.wizard_id,
            export_time: export.tvalue,
            wizard,
            monsters,
            runes,
            artifacts,
            relics,
        }
    }

    /// Runes not equipped on any monster.
    pub fn free_runes(&self) -> impl Iterator<Item = &Rune> {
        self.runes.iter().filter(|r| r.equipped_on.is_none())
    }

    /// All runes equipped on `unit_id`.
    pub fn runes_of(&self, unit_id: u64) -> impl Iterator<Item = &Rune> {
        self.runes.iter().filter(move |r| r.equipped_on == Some(unit_id))
    }

    pub fn monster(&self, unit_id: u64) -> Option<&Monster> {
        self.monsters.iter().find(|m| m.unit_id == unit_id)
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{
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
            {"rune_id": 36535863538, "occupied_type": 1, "occupied_id": 16909596150,
             "slot_no": 1, "rank": 5, "class": 6, "set_id": 3, "upgrade_limit": 15,
             "upgrade_curr": 15, "base_value": 421610, "sell_value": 128680,
             "pri_eff": [3, 160], "prefix_eff": [0, 0],
             "sec_eff": [[11, 6, 0, 0, 0], [9, 10, 0, 0, 0], [4, 11, 1, 5, 3], [8, 21, 0, 5, 0]], "extra": 5}
          ],
          "artifacts": [
            {"rid": 413933125, "occupied_id": 16909596150, "slot": 1, "type": 1,
             "attribute": 4, "rank": 5, "level": 15,
             "pri_effect": [100, 1500, 15, 0, 0],
             "sec_effects": [[219, 4, 0, 0, 0], [223, 15, 0, 0, 9]]}
          ],
          "relics": [
            {"rid": 900000000001, "wizard_id": 3545835, "type": 1, "upgrade_curr": 10,
             "durability": 100, "locked": 0, "pri_effect": [2, 20], "sec_effect": [8, 12]}
          ]
        }
       ],
       "relics": [
          {"rid": 900000000002, "wizard_id": 3545835, "type": 2, "upgrade_curr": 5,
           "durability": 80, "locked": 0, "pri_effect": [1, 500], "sec_effect": [9, 8]}
        ],
      "runes": [
        {"rune_id": 31207748241, "occupied_type": 2, "occupied_id": 0, "slot_no": 1,
         "rank": 5, "class": 6, "set_id": 1, "upgrade_limit": 15, "upgrade_curr": 15,
         "base_value": 361380, "sell_value": 127019, "pri_eff": [3, 160],
         "prefix_eff": [0, 0], "sec_eff": [[12, 15, 0, 0, 0], [1, 324, 0, 0, 0]], "extra": 5}
      ],
      "artifacts": [
        {"rid": 54459584, "occupied_id": 0, "slot": 0, "type": 2, "attribute": 0,
         "rank": 5, "level": 15, "pri_effect": [102, 100, 15, 0, 0],
         "sec_effects": [[209, 6, 3, 0, 0]]}
      ]
    }"#;

    #[test]
    fn parses_swx_sample() {
        let bx = PlayerBox::from_swx_json(SAMPLE).expect("parse");
        assert_eq!(bx.wizard_id, 3545835);
        assert_eq!(bx.monsters.len(), 1);
        assert_eq!(bx.runes.len(), 2); // 1 inventory + 1 equipped
        assert_eq!(bx.artifacts.len(), 1 + 1); // 1 inventory + 1 equipped
        assert_eq!(bx.relics.len(), 2); // 1 inventory (relic_list) + 1 equipped (unit_list)

        let m = &bx.monsters[0];
        assert_eq!(m.master_id, 24914);
        assert_eq!(m.element, Element::Light);
        assert_eq!(m.skills, vec![(14804, 5), (14809, 6)]);
        assert_eq!(m.rune_ids, vec![36535863538]);

        let equipped = bx.runes_of(16909596150).next().unwrap();
        assert_eq!(equipped.set, RuneSet::Swift);
        assert_eq!(equipped.slot, 1);
        assert_eq!(equipped.main, Effect { typ: 3, value: 160 });
        assert_eq!(equipped.subs.len(), 4);
        assert_eq!(equipped.subs[2].grind, 5);
        // subs[2] = [4, 11, 1, 5, 8] : gemmée (innate=1), value=11 inclut la gemme,
        // gem=8 est la valeur d'origine → la gemme a ajouté 3
        // subs[2] = [4, 11, 1, 5, 3] : gemmée (innate=1), value=11 inclut la gemme,
        // gem=3 est la part ajoutée par la gemme → valeur d'origine = 8
        assert_eq!(equipped.subs[2].innate, 1);
        assert_eq!(equipped.subs[2].is_gemmed(), true);
        assert_eq!(equipped.subs[2].gem, 3);
        assert_eq!(equipped.subs[2].gem_delta(), 3);
        assert_eq!(equipped.subs[2].base_value(), 8);

        let free: Vec<_> = bx.free_runes().collect();
        assert_eq!(free.len(), 1);
        assert_eq!(free[0].id, 31207748241);
        assert_eq!(free[0].set, RuneSet::Energy);

        // artifacts[0] = inventory artefact (slot 0), artifacts[1] = equipped one.
        let inv_art = &bx.artifacts[0];
        assert_eq!(inv_art.kind, 2);
        assert_eq!(inv_art.equipped_on, None);
        let equipped_art = &bx.artifacts[1];
        assert_eq!(equipped_art.kind, 1);
        assert_eq!(equipped_art.equipped_on, Some(16909596150));

        // relics[0] = inventory relic from top-level relic_list (not equipped),
        // relics[1] = relic embedded in unit_list (equipped on the monster).
        let inv_relic = &bx.relics[0];
        assert_eq!(inv_relic.id, 900000000002);
        assert_eq!(inv_relic.equipped_on, None);
        let equipped_relic = &bx.relics[1];
        assert_eq!(equipped_relic.id, 900000000001);
        assert_eq!(equipped_relic.equipped_on, Some(16909596150));
    }

    /// La liste d'inventaire des reliques est la clé racine `relics` du JSON SWEX.
    #[test]
    fn parses_top_level_relics_key() {
        let json = r#"{
          "relics": [
            {"rid": 100, "type": 1, "upgrade_curr": 5, "pri_effect": [100, 8], "sec_effect": [14, 250, 2]},
            {"rid": 200, "type": 2, "upgrade_curr": 7, "pri_effect": [102, 10], "sec_effect": [4, 1500, 1]},
            {"rid": 300, "type": 3, "upgrade_curr": 6, "pri_effect": [100, 9], "sec_effect": [3, 27000, 1]}
          ]
        }"#;
        let bx = PlayerBox::from_swx_json(json).expect("parse");
        let mut ids: Vec<u64> = bx.relics.iter().map(|r| r.id).collect();
        ids.sort_unstable();
        assert_eq!(ids, vec![100, 200, 300]);
        // Toutes viennent de l'inventaire (pas équipées).
        assert!(bx.relics.iter().all(|r| r.equipped_on.is_none()));
    }

    #[test]
    fn missing_keys_do_not_break_parsing() {
        // Minimal export: only the keys we require, everything else defaulted.
        let bx = PlayerBox::from_swx_json(r#"{"ret_code": 0, "runes": []}"#).expect("parse");
        assert!(bx.monsters.is_empty());
        assert!(bx.runes.is_empty());
    }

    #[test]
    fn parses_wizard_name_with_unicode_special_chars() {
        // Real-world case: "ℬℒ~Coucoudb" (U+212C, U+2112, '~') in wizard_name.
        let json = r#"{
          "wizard_id": 3545835,
          "wizard_info": { "wizard_name": "ℬℒ~Coucoudb", "wizard_id": 3545835 },
          "runes": []
        }"#;
        let bx = PlayerBox::from_swx_json(json).expect("parse");
        assert_eq!(bx.wizard.wizard_name, "ℬℒ~Coucoudb");
    }

    #[test]
    fn sanitizes_raw_control_chars_inside_strings() {
        // A raw NUL / 0x01 inside a string would make serde_json fail with
        // "EOF while parsing a string"; it must be escaped, not dropped.
        let broken = "{\"wizard_info\": {\"wizard_name\": \"A\u{0}B\u{1}C\"}}";
        let fixed = sanitize_json_control_chars(broken);
        assert_eq!(fixed, "{\"wizard_info\": {\"wizard_name\": \"A\\u0000B\\u0001C\"}}");
        let bx = PlayerBox::from_swx_json(broken).expect("control chars escaped -> parse ok");
        assert_eq!(bx.wizard.wizard_name, "A\u{0}B\u{1}C");
    }

    #[test]
    fn decode_handles_utf8_bom_and_utf16() {
        let raw = "{\"a\":1}";
        // UTF-8 BOM
        let mut with_bom = vec![0xEF, 0xBB, 0xBF];
        with_bom.extend_from_slice(raw.as_bytes());
        assert_eq!(decode_swx_bytes(&with_bom).unwrap(), raw);
        // UTF-16LE with BOM
        let units: Vec<u16> = raw.encode_utf16().collect();
        let mut u16le = vec![0xFF, 0xFE];
        for u in units {
            u16le.extend_from_slice(&u.to_le_bytes());
        }
        assert_eq!(decode_swx_bytes(&u16le).unwrap(), raw);
        // UTF-16BE without BOM (starts with 00 7B)
        let mut u16be = Vec::new();
        for u in raw.encode_utf16() {
            u16be.extend_from_slice(&u.to_be_bytes());
        }
        assert_eq!(decode_swx_bytes(&u16be).unwrap(), raw);
    }

    #[test]
    fn from_swx_bytes_roundtrip_sample() {
        let bx_utf8 = PlayerBox::from_swx_bytes(SAMPLE.as_bytes()).expect("utf8 bytes -> box");
        assert_eq!(bx_utf8.monsters.len(), 1);
        assert_eq!(bx_utf8.runes.len(), 2);

        let mut with_bom = vec![0xEF, 0xBB, 0xBF];
        with_bom.extend_from_slice(SAMPLE.as_bytes());
        let bx_bom = PlayerBox::from_swx_bytes(&with_bom).expect("utf8 bom bytes -> box");
        assert_eq!(bx_bom.wizard_id, bx_utf8.wizard_id);

        let mut u16le = vec![0xFF, 0xFE];
        for u in SAMPLE.encode_utf16() {
            u16le.extend_from_slice(&u.to_le_bytes());
        }
        let bx_u16 = PlayerBox::from_swx_bytes(&u16le).expect("utf16le bytes -> box");
        assert_eq!(bx_u16.monsters.len(), 1);
        assert_eq!(bx_u16.artifacts.len(), 2);
    }

    #[test]
    fn set_pieces_match_game_rules() {
        assert_eq!(RuneSet::Violent.pieces_for_bonus(), 4);
        assert_eq!(RuneSet::Swift.pieces_for_bonus(), 4);
    }

    #[test]
    fn stat_type_percent_detection() {
        assert!(StatType::AtkPct.is_percent());
        assert!(StatType::Spd.is_percent() == false);
    }

    /// Every equipped rune in `SAMPLE` must reference an existing monster and valid slot.
    #[test]
    fn sample_equipped_runes_and_slots_valid() {
        let bx = PlayerBox::from_swx_json(SAMPLE).expect("sample parses");
        let equipped = bx.runes.iter().filter(|r| r.equipped_on.is_some()).count();
        assert_eq!(equipped, 1);
        assert_eq!(bx.free_runes().count(), 1);
        assert_eq!(bx.runes.len(), equipped + bx.free_runes().count());
        for r in &bx.runes {
            assert!((1..=6).contains(&r.slot));
            if let Some(uid) = r.equipped_on {
                assert!(bx.monster(uid).is_some(), "rune {} on unknown unit {}", r.id, uid);
            }
        }
    }
}
