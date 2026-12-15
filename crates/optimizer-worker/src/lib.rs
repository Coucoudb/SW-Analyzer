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
use optimizer::{Build, BuildRune, MinStats, OptimizeParams, SetRequirement, SortKey};
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

// ---------------------------------------------------------------------------
// DTO Types for Worker Protocol
// ---------------------------------------------------------------------------

/// Request DTO sent from the UI to the worker.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OptimizeRequest {
    /// Protocol version for future compatibility.
    pub version: u32,
    /// Unique identifier for this request (to match responses).
    pub request_id: u64,
    /// Message type identifying optimization requests.
    #[serde(rename = "type")]
    pub message_type: String,
    /// Optimization parameters.
    pub params: OptimizeParamsDto,
}

/// Optimization parameters DTO
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OptimizeParamsDto {
    /// Base stats of the monster.
    pub base: BaseStatsDto,
    /// All runes available for the build.
    pub runes: Vec<RuneDto>,
    /// Allowed sets for filler runes.
    pub allowed_sets: Vec<u8>,
    /// Required set slots (SET1/SET2/SET3).
    pub set_requirements: Vec<SetRequirementDto>,
    /// Minimum stats constraints.
    pub min: MinStatsDto,
    /// Number of builds to return.
    pub top_n: usize,
    /// Sort key for ranking builds.
    pub sort: u8,
    /// Skill multiplier for damage calculation.
    pub damage_multiplier: f64,
    /// Rune IDs that are locked by previous team members.
    pub locked_rune_ids: Vec<u64>,
}

/// Simplified base stats for serialization.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BaseStatsDto {
    pub hp: i32,
    pub atk: i32,
    pub def: i32,
    pub spd: i32,
    pub crit_rate: i32,
    pub crit_dmg: i32,
    pub resist: i32,
    pub accuracy: i32,
}

/// Simplified rune for serialization.
/// `subs` entries are `(typ, value, grind, gem_delta)` — the grindstone bonus and
/// the gem-added portion are kept so the UI can display them next to each substat
/// (mirrors `sec_eff[i] = [id, value, innate, grind, gem]`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuneDto {
    pub id: u64,
    pub slot: u8,
    pub set: u8,
    pub stars: u8,
    pub level: u8,
    pub main_typ: u8,
    pub main_value: i32,
    pub innate_typ: u8,
    pub innate_value: i32,
    pub subs: Vec<(u8, i32, u8, i32)>,
}

/// Simplified set requirement for serialization.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SetRequirementDto {
    pub set: u8,
}

/// Simplified min stats for serialization.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MinStatsDto {
    pub hp: i32,
    pub atk: i32,
    pub def: i32,
    pub spd: i32,
    pub crit_rate: i32,
    pub crit_dmg: i32,
    pub accuracy: i32,
    pub resist: i32,
}

/// Response types for the worker protocol
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum WorkerResponse {
    /// Worker is ready to process requests
    Ready { version: u32, request_id: u64 },
    /// Optimization result
    Result {
        version: u32,
        request_id: u64,
        elapsed_ms: f64,
        explored_count: usize,
        builds: Vec<BuildDto>,
    },
    /// Error response
    Error {
        version: u32,
        request_id: Option<u64>,
        error: String,
    },
}

/// Simplified build for serialization.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BuildDto {
    /// Rune IDs for each slot (1-6).
    pub rune_ids: [u64; 6],
    /// Full rune details in slot order.
    pub runes: Vec<BuildRuneDto>,
    /// Final stats of the build.
    pub stats: StatsDto,
    /// Set counts for each set.
    pub set_counts: Vec<(u8, u8)>,
    /// Sort value for this build.
    pub sort_value: f64,
    /// Whether all min constraints are satisfied.
    pub satisfies_min: bool,
}

/// Rune details included with each build.
/// `subs` entries are `(typ, value, grind, gem_delta)`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BuildRuneDto {
    pub id: u64,
    pub slot: u8,
    pub set: u8,
    pub stars: u8,
    pub level: u8,
    pub main_typ: u8,
    pub main_value: i32,
    pub innate_typ: u8,
    pub innate_value: i32,
    pub subs: Vec<(u8, i32, u8, i32)>,
}

/// Stats for serialization.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatsDto {
    pub hp: i32,
    pub atk: i32,
    pub def: i32,
    pub spd: i32,
    pub crit_rate: i32,
    pub crit_dmg: i32,
    pub resist: i32,
    pub accuracy: i32,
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
                .map(|(t, v, g, gd)| SubEffect {
                    typ: t,
                    value: v,
                    innate: u8::from(gd > 0),
                    grind: g,
                    gem: v - gd,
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
            subs: r.subs.iter().map(|s| (s.typ, s.value, s.grind, s.gem_delta())).collect(),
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
            runes: dto.runes.into_iter().map(BuildRune::from).collect(),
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
            runes: b.runes.iter().map(BuildRuneDto::from).collect(),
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

impl From<BuildRuneDto> for BuildRune {
    fn from(dto: BuildRuneDto) -> Self {
        BuildRune {
            id: dto.id,
            slot: dto.slot,
            set: model::RuneSet::from(dto.set),
            stars: dto.stars,
            level: dto.level,
            main_typ: dto.main_typ,
            main_value: dto.main_value,
            innate_typ: dto.innate_typ,
            innate_value: dto.innate_value,
            subs: dto.subs,
        }
    }
}

impl From<&BuildRune> for BuildRuneDto {
    fn from(rune: &BuildRune) -> Self {
        BuildRuneDto {
            id: rune.id,
            slot: rune.slot,
            set: u8::from(rune.set),
            stars: rune.stars,
            level: rune.level,
            main_typ: rune.main_typ,
            main_value: rune.main_value,
            innate_typ: rune.innate_typ,
            innate_value: rune.innate_value,
            subs: rune.subs.clone(),
        }
    }
}

// ---------------------------------------------------------------------------
// Main WASM Function
// ---------------------------------------------------------------------------

/// Validation error type
#[derive(Debug, Clone)]
pub enum ValidationError {
    InvalidVersion(u32),
    InvalidRequestId,
    InvalidTopN(usize),
    InvalidRuneSlot(u8),
    InvalidRuneIds,
}

impl std::fmt::Display for ValidationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ValidationError::InvalidVersion(v) => write!(f, "Version invalide: {}", v),
            ValidationError::InvalidRequestId => write!(f, "request_id doit être non nul"),
            ValidationError::InvalidTopN(n) => write!(f, "top_n doit être > 0, reçu: {}", n),
            ValidationError::InvalidRuneSlot(s) => write!(f, "Slot de rune invalide: {}", s),
            ValidationError::InvalidRuneIds => write!(f, "IDs de runes invalides"),
        }
    }
}

/// Convert a request DTO into an OptimizeParams object.
fn request_to_params(request: &OptimizeParamsDto) -> Result<OptimizeParams, ValidationError> {
    // Validate top_n
    if request.top_n == 0 {
        return Err(ValidationError::InvalidTopN(request.top_n));
    }

    // Validate rune slots
    for rune in &request.runes {
        if rune.slot < 1 || rune.slot > 6 {
            return Err(ValidationError::InvalidRuneSlot(rune.slot));
        }
    }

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

    Ok(OptimizeParams {
        base,
        runes,
        allowed_sets,
        set_requirements,
        min,
        top_n: request.top_n,
        sort,
        damage_multiplier: request.damage_multiplier,
        locked_rune_ids: request.locked_rune_ids.clone(),
    })
}

/// Validate the entire request
fn validate_request(request: &OptimizeRequest) -> Result<(), String> {
    // Check version
    if request.version != 1 {
        return Err(format!("Version invalide: {}", request.version));
    }

    // Check request_id
    if request.request_id == 0 {
        return Err("request_id doit être non nul".to_string());
    }
    if request.message_type != "optimize" {
        return Err("Type de requête non pris en charge".to_string());
    }
    if request.params.top_n == 0 {
        return Err(ValidationError::InvalidTopN(request.params.top_n).to_string());
    }
    let mut ids = std::collections::HashSet::with_capacity(request.params.runes.len());
    for rune in &request.params.runes {
        if !(1..=6).contains(&rune.slot) {
            return Err(ValidationError::InvalidRuneSlot(rune.slot).to_string());
        }
        if !ids.insert(rune.id) {
            return Err(ValidationError::InvalidRuneIds.to_string());
        }
    }
    Ok(())
}

/// Convert builds to response DTOs.
fn builds_to_dtos(builds: Vec<Build>) -> Vec<BuildDto> {
    builds.into_iter().map(|b| BuildDto::from(&b)).collect()
}

/// Main WASM function that performs optimization.
/// Takes a serialized complete request, returns a serialized response.
#[wasm_bindgen]
pub fn optimize_json(request_json: &str) -> Result<String, JsValue> {
    // Measure time
    let start_time = js_sys::Date::now();

    // Parse the request
    let request: OptimizeRequest = match serde_json::from_str(request_json) {
        Ok(req) => req,
        Err(e) => {
            let response = WorkerResponse::Error {
                version: 1,
                request_id: None,
                error: format!("Requête invalide: {}", e),
            };
            return serde_json::to_string(&response)
                .map_err(|e| JsValue::from_str(&format!("Erreur de sérialisation: {}", e)));
        }
    };

    // Validate request
    if let Err(error) = validate_request(&request) {
        let response = WorkerResponse::Error {
            version: 1,
            request_id: Some(request.request_id),
            error,
        };
        return serde_json::to_string(&response)
            .map_err(|e| JsValue::from_str(&format!("Erreur de sérialisation: {}", e)));
    }

    let params = match request_to_params(&request.params) {
        Ok(params) => params,
        Err(error) => {
            let response = WorkerResponse::Error {
                version: 1,
                request_id: Some(request.request_id),
                error: error.to_string(),
            };
            return serde_json::to_string(&response)
                .map_err(|e| JsValue::from_str(&format!("Erreur de sérialisation: {}", e)));
        }
    };

    // Run the optimization
    let outcome = optimizer::optimize_with_stats(&params);

    // Get elapsed time
    let end_time = js_sys::Date::now();
    let elapsed_ms = end_time - start_time;

    // Convert builds to DTOs
    let builds_dtos = builds_to_dtos(outcome.builds);

    // Create response
    let response = WorkerResponse::Result {
        version: 1,
        request_id: request.request_id,
        elapsed_ms,
        explored_count: outcome.explored_count,
        builds: builds_dtos,
    };

    // Serialize response to JSON
    serde_json::to_string(&response)
        .map_err(|e| JsValue::from_str(&format!("Erreur de sérialisation: {}", e)))
}

/// Function to check if worker is ready
#[wasm_bindgen]
pub fn worker_ready() -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn request_json() -> Value {
        json!({
            "version": 1,
            "type": "optimize",
            "request_id": 7,
            "params": {
                "base": {"hp": 1, "atk": 1, "def": 1, "spd": 1, "crit_rate": 1, "crit_dmg": 1, "resist": 1, "accuracy": 1},
                "runes": [],
                "allowed_sets": [],
                "set_requirements": [],
                "min": {"hp": 0, "atk": 0, "def": 0, "spd": 0, "crit_rate": 0, "crit_dmg": 0, "accuracy": 0, "resist": 0},
                "top_n": 5,
                "sort": 0,
                "damage_multiplier": 1.0,
                "locked_rune_ids": []
            }
        })
    }

    fn parse_request(value: &Value) -> OptimizeRequest {
        serde_json::from_value(value.clone()).expect("valid protocol DTO")
    }

    #[test]
    fn request_validation_accepts_version_one_and_nonzero_id() {
        let request = parse_request(&request_json());
        assert!(validate_request(&request).is_ok());
    }

    #[test]
    fn request_validation_rejects_bad_version_id_and_top_n() {
        let mut value = request_json();
        value["version"] = json!(2);
        assert!(validate_request(&parse_request(&value)).is_err());

        value = request_json();
        value["request_id"] = json!(0);
        assert!(validate_request(&parse_request(&value)).is_err());

        value = request_json();
        value["params"]["top_n"] = json!(0);
        assert!(validate_request(&parse_request(&value)).is_err());
    }

    #[test]
    fn request_validation_rejects_invalid_slots_and_duplicate_ids() {
        let mut value = request_json();
        value["params"]["runes"] = json!([{
            "id": 3, "slot": 7, "set": 1, "stars": 6, "level": 15,
            "main_typ": 1, "main_value": 1, "innate_typ": 0, "innate_value": 0, "subs": []
        }]);
        assert!(validate_request(&parse_request(&value)).is_err());

        value["params"]["runes"] = json!([
            {"id": 3, "slot": 1, "set": 1, "stars": 6, "level": 15,
             "main_typ": 1, "main_value": 1, "innate_typ": 0, "innate_value": 0, "subs": []},
            {"id": 3, "slot": 2, "set": 1, "stars": 6, "level": 15,
             "main_typ": 1, "main_value": 1, "innate_typ": 0, "innate_value": 0, "subs": []}
        ]);
        assert!(validate_request(&parse_request(&value)).is_err());
    }

    #[test]
    fn response_variants_serialize_protocol_identity_fields() {
        let ready = serde_json::to_value(WorkerResponse::Ready {
            version: 1,
            request_id: 0,
        })
        .unwrap();
        assert_eq!(ready["version"], 1);
        assert_eq!(ready["type"], "ready");
        assert_eq!(ready["request_id"], 0);

        let error = serde_json::to_value(WorkerResponse::Error {
            version: 1,
            request_id: Some(9),
            error: "failed".to_string(),
        })
        .unwrap();
        assert_eq!(error["version"], 1);
        assert_eq!(error["type"], "error");
        assert_eq!(error["request_id"], 9);

        let error_without_request = serde_json::to_value(WorkerResponse::Error {
            version: 1,
            request_id: None,
            error: "failed before request".to_string(),
        })
        .unwrap();
        assert_eq!(error_without_request["request_id"], Value::Null);

        let result = serde_json::to_value(WorkerResponse::Result {
            version: 1,
            request_id: 9,
            elapsed_ms: 2.0,
            explored_count: 12,
            builds: Vec::new(),
        })
        .unwrap();
        assert_eq!(result["version"], 1);
        assert_eq!(result["type"], "result");
        assert_eq!(result["request_id"], 9);
    }

    #[test]
    fn build_rune_dto_round_trips_as_structured_data() {
        let dto = BuildRuneDto {
            id: 21,
            slot: 4,
            set: 3,
            stars: 6,
            level: 15,
            main_typ: 2,
            main_value: 63,
            innate_typ: 0,
            innate_value: 0,
            subs: vec![(1, 8, 0, 0), (3, 5, 9, 2)],
        };
        let encoded = serde_json::to_value(&dto).unwrap();
        let decoded: BuildRuneDto = serde_json::from_value(encoded.clone()).unwrap();
        assert_eq!(decoded.id, dto.id);
        assert_eq!(decoded.slot, dto.slot);
        assert_eq!(decoded.subs, dto.subs);
        assert_eq!(encoded["id"], 21);
        assert_eq!(encoded["slot"], 4);
        assert_eq!(encoded["subs"], json!([[1, 8, 0, 0], [3, 5, 9, 2]]));

        let build = BuildDto {
            rune_ids: [0; 6],
            runes: vec![dto],
            stats: StatsDto {
                hp: 0,
                atk: 0,
                def: 0,
                spd: 0,
                crit_rate: 0,
                crit_dmg: 0,
                resist: 0,
                accuracy: 0,
            },
            set_counts: Vec::new(),
            sort_value: 0.0,
            satisfies_min: true,
        };
        let build_json = serde_json::to_value(&build).unwrap();
        assert_eq!(build_json["runes"].as_array().unwrap().len(), 1);
        assert_eq!(build_json["runes"][0]["id"], 21);
    }
}
