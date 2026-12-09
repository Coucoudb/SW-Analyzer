//! WASM module for the optimizer worker.
//!
//! This crate provides a simple WASM interface for running the optimizer
//! engine in a dedicated Web Worker. It exposes a single function `optimize_json`
//! that takes a JSON request, runs the optimization, and returns a JSON response.
//!
//! The worker is completely independent of the UI (Leptos/Tachys) and only
//! depends on the core optimizer, model, and mechanics crates.

use mechanics::Stats;
use model::Rune;
use optimizer::{Build, MinStats, OptimizeParams, SetRequirement, SortKey};
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

// ---------------------------------------------------------------------------
// DTO Types for Worker Protocol
// ---------------------------------------------------------------------------

/// Request DTO sent from the UI to the worker.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct OptimizeRequest {
    /// Protocol version for future compatibility.
    version: u32,
    /// Unique identifier for this request (to match responses).
    request_id: u64,
    /// Base stats of the monster.
    base: BaseStatsDto,
    /// All runes available for the build.
    runes: Vec<RuneDto>,
    /// Allowed sets for filler runes.
    allowed_sets: Vec<u8>,
    /// Required set slots (SET1/SET2/SET3).
    set_requirements: Vec<SetRequirementDto>,
    /// Minimum stats constraints.
    min: MinStatsDto,
    /// Number of builds to return.
    top_n: usize,
    /// Sort key for ranking builds.
    sort: u8,
    /// Skill multiplier for damage calculation.
    damage_multiplier: f64,
    /// Rune IDs that are locked by previous team members.
    locked_rune_ids: Vec<u64>,
}

/// Simplified base stats for serialization.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct BaseStatsDto {
    hp: i32,
    atk: i32,
    def: i32,
    spd: i32,
    crit_rate: i32,
    crit_dmg: i32,
    resist: i32,
    accuracy: i32,
}

/// Simplified rune for serialization.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct RuneDto {
    id: u64,
    slot: u8,
    set: u8,
    stars: u8,
    level: u8,
    main_typ: u8,
    main_value: i32,
    innate_typ: u8,
    innate_value: i32,
    subs: Vec<(u8, i32)>,
}

/// Simplified set requirement for serialization.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct SetRequirementDto {
    set: u8,
}

/// Simplified min stats for serialization.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct MinStatsDto {
    hp: i32,
    atk: i32,
    def: i32,
    spd: i32,
    crit_rate: i32,
    crit_dmg: i32,
    accuracy: i32,
    resist: i32,
}

/// Response DTO sent from the worker to the UI.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct OptimizeResponse {
    /// Protocol version.
    version: u32,
    /// Unique identifier matching the request.
    request_id: u64,
    /// Status of the operation.
    status: String,
    /// Error message if status is "error".
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
    /// Duration of the optimization in milliseconds.
    elapsed_ms: f64,
    /// Number of candidates explored.
    explored_count: usize,
    /// The top-N builds found.
    builds: Vec<BuildDto>,
}

/// Simplified build for serialization.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct BuildDto {
    /// Rune IDs for each slot (1-6).
    rune_ids: [u64; 6],
    /// Final stats of the build.
    stats: StatsDto,
    /// Set counts for each set.
    set_counts: Vec<(u8, u8)>,
    /// Sort value for this build.
    sort_value: f64,
    /// Whether all min constraints are satisfied.
    satisfies_min: bool,
}

/// Stats for serialization.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct StatsDto {
    hp: i32,
    atk: i32,
    def: i32,
    spd: i32,
    crit_rate: i32,
    crit_dmg: i32,
    resist: i32,
    accuracy: i32,
}

// ---------------------------------------------------------------------------
// Conversion Functions
// ---------------------------------------------------------------------------

impl From<BaseStatsDto> for Stats {
    fn from(dto: BaseStatsDto) -> Self {
        Stats {
            hp: dto.hp,
            atk: dto.atk,
            def: dto.def,
            spd: dto.spd,
            crit_rate: dto.crit_rate,
            crit_dmg: dto.crit_dmg,
            resist: dto.resist,
            accuracy: dto.accuracy,
        }
    }
}

impl From<Stats> for StatsDto {
    fn from(stats: Stats) -> Self {
        StatsDto {
            hp: stats.hp,
            atk: stats.atk,
            def: stats.def,
            spd: stats.spd,
            crit_rate: stats.crit_rate,
            crit_dmg: stats.crit_dmg,
            resist: stats.resist,
            accuracy: stats.accuracy,
        }
    }
}

impl From<RuneDto> for Rune {
    fn from(dto: RuneDto) -> Self {
        use model::{Effect, SubEffect};
        Rune {
            id: dto.id,
            slot: dto.slot,
            set: model::RuneSet::from(dto.set),
            stars: dto.stars,
            grade: 6,
            level: dto.level,
            max_level: 15,
            main: Effect {
                typ: dto.main_typ,
                value: dto.main_value,
            },
            innate: Effect {
                typ: dto.innate_typ,
                value: dto.innate_value,
            },
            subs: dto
                .subs
                .into_iter()
                .map(|(t, v)| SubEffect {
                    typ: t,
                    value: v,
                    innate: 0,
                    grind: 0,
                })
                .collect(),
            sell_value: 0,
            equipped_on: None,
            ancient: false,
        }
    }
}

impl From<&Rune> for RuneDto {
    fn from(r: &Rune) -> Self {
        RuneDto {
            id: r.id,
            slot: r.slot,
            set: u8::from(r.set),
            stars: r.stars,
            level: r.level,
            main_typ: r.main.typ,
            main_value: r.main.value,
            innate_typ: r.innate.typ,
            innate_value: r.innate.value,
            subs: r.subs.iter().map(|s| (s.typ, s.value)).collect(),
        }
    }
}

impl From<SetRequirementDto> for SetRequirement {
    fn from(dto: SetRequirementDto) -> Self {
        SetRequirement {
            set: model::RuneSet::from(dto.set),
        }
    }
}

impl From<MinStatsDto> for MinStats {
    fn from(dto: MinStatsDto) -> Self {
        MinStats {
            hp: dto.hp,
            atk: dto.atk,
            def: dto.def,
            spd: dto.spd,
            crit_rate: dto.crit_rate,
            crit_dmg: dto.crit_dmg,
            accuracy: dto.accuracy,
            resist: dto.resist,
        }
    }
}

impl From<SetRequirement> for SetRequirementDto {
    fn from(req: SetRequirement) -> Self {
        SetRequirementDto {
            set: u8::from(req.set),
        }
    }
}

impl From<MinStats> for MinStatsDto {
    fn from(min: MinStats) -> Self {
        MinStatsDto {
            hp: min.hp,
            atk: min.atk,
            def: min.def,
            spd: min.spd,
            crit_rate: min.crit_rate,
            crit_dmg: min.crit_dmg,
            accuracy: min.accuracy,
            resist: min.resist,
        }
    }
}

/// Convert u8 to SortKey for deserialization
fn u8_to_sort_key(val: u8) -> SortKey {
    match val {
        0 => SortKey::Hp,
        1 => SortKey::Atk,
        2 => SortKey::Def,
        3 => SortKey::Spd,
        4 => SortKey::CritRate,
        5 => SortKey::CritDmg,
        6 => SortKey::Accuracy,
        7 => SortKey::Resist,
        _ => SortKey::Damage,
    }
}

impl From<BuildDto> for Build {
    fn from(dto: BuildDto) -> Self {
        Build {
            rune_ids: dto.rune_ids,
            runes: Vec::new(), // Will be populated later if needed
            stats: Stats {
                hp: dto.stats.hp,
                atk: dto.stats.atk,
                def: dto.stats.def,
                spd: dto.stats.spd,
                crit_rate: dto.stats.crit_rate,
                crit_dmg: dto.stats.crit_dmg,
                resist: dto.stats.resist,
                accuracy: dto.stats.accuracy,
            },
            set_counts: dto
                .set_counts
                .into_iter()
                .map(|(s, c)| (model::RuneSet::from(s), c))
                .collect(),
            sort_value: dto.sort_value,
            satisfies_min: dto.satisfies_min,
        }
    }
}

impl From<&Build> for BuildDto {
    fn from(b: &Build) -> Self {
        BuildDto {
            rune_ids: b.rune_ids,
            stats: StatsDto {
                hp: b.stats.hp,
                atk: b.stats.atk,
                def: b.stats.def,
                spd: b.stats.spd,
                crit_rate: b.stats.crit_rate,
                crit_dmg: b.stats.crit_dmg,
                resist: b.stats.resist,
                accuracy: b.stats.accuracy,
            },
            set_counts: b
                .set_counts
                .iter()
                .map(|(s, c)| (u8::from(*s), *c))
                .collect(),
            sort_value: b.sort_value,
            satisfies_min: b.satisfies_min,
        }
    }
}

// ---------------------------------------------------------------------------
// Main WASM Function
// ---------------------------------------------------------------------------

/// Convert a request DTO into an OptimizeParams object.
fn request_to_params(request: &OptimizeRequest) -> OptimizeParams {
    let base = request.base.clone().into();
    let runes: Vec<Rune> = request.runes.iter().map(|r| r.clone().into()).collect();
    let allowed_sets: Vec<model::RuneSet> = request
        .allowed_sets
        .iter()
        .map(|&s| model::RuneSet::from(s))
        .collect();
    let set_requirements: Vec<SetRequirement> = request
        .set_requirements
        .iter()
        .map(|r| r.clone().into())
        .collect();
    let min = request.min.clone().into();
    let sort: SortKey = u8_to_sort_key(request.sort);

    OptimizeParams {
        base,
        runes,
        allowed_sets,
        set_requirements,
        min,
        top_n: request.top_n,
        sort,
        damage_multiplier: request.damage_multiplier,
        locked_rune_ids: request.locked_rune_ids.clone(),
    }
}

/// Convert builds to response DTOs.
fn builds_to_dtos(builds: Vec<Build>) -> Vec<BuildDto> {
    builds.into_iter().map(|b| BuildDto::from(&b)).collect()
}

/// Main WASM function that performs optimization.
/// Takes a JSON string, returns a JSON string with the result.
#[wasm_bindgen]
pub fn optimize_json(request_json: &str) -> Result<String, JsValue> {
    // Measure time
    let start_time = js_sys::Date::now();

    // Parse the request
    let request: OptimizeRequest = match serde_json::from_str(request_json) {
        Ok(req) => req,
        Err(e) => {
            let response = OptimizeResponse {
                version: 1,
                request_id: 0,
                status: "error".to_string(),
                error: Some(format!("Invalid request: {}", e)),
                elapsed_ms: 0.0,
                explored_count: 0,
                builds: Vec::new(),
            };
            return Ok(serde_json::to_string(&response).unwrap());
        }
    };

    // Convert to optimizer parameters
    let params = request_to_params(&request);

    // Run the optimization
    let builds = optimizer::optimize(&params);

    // Get elapsed time
    let end_time = js_sys::Date::now();
    let elapsed_ms = end_time - start_time;

    // Convert builds to DTOs
    let builds_dtpluso = builds_to_dtos(builds);

    // Create response
    let response = OptimizeResponse {
        version: 1,
        request_id: request.request_id,
        status: "ok".to_string(),
        error: None,
        elapsed_ms,
        explored_count: builds_dtpluso.len(),
        builds: builds_dtpluso,
    };

    // Serialize response to JSON
    serde_json::to_string(&response).map_err(|e| JsValue::from_str(&format!("Serialization error: {}", e)))
}

// Export for JavaScript
#[wasm_bindgen]
pub fn worker_ready() -> bool {
    true
}
