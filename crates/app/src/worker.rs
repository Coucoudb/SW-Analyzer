//! Worker-based optimization: runs the calculator in a dedicated Web Worker.
//!
//! This approach moves the computation off the main UI thread entirely by:
//! 1. Creating a Web Worker that loads its own WASM module (optimizer-worker)
//! 2. Sending requests via postMessage with JSON serialization
//! 3. Receiving responses asynchronously via message event handler
//!
//! Benefits:
//! - UI remains responsive during computation
//! - No dependency on SharedArrayBuffer or +atomics
//! - No wasm-bindgen-rayon workers needed
//! - Clean separation between UI and computation

use leptos::prelude::{Get, Set};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use wasm_bindgen::{prelude::*, JsCast};
use web_sys::{console, MessageEvent, Worker, WorkerOptions, WorkerType};

use serde::{Deserialize, Serialize};
use serde_wasm_bindgen::{from_value, to_value};

use crate::team::{OptimizationStatus, OptimizerState};
use mechanics::Stats;
use model::RuneSet;
use optimizer::{Build, OptimizeParams, SortKey};

// ---------------------------------------------------------------------------
// WorkerPool State
// ---------------------------------------------------------------------------

/// Shared handle to the optimizer worker state, provided at the root.
#[derive(Clone)]
pub struct WorkerPool;

#[derive(Debug, Clone, Deserialize)]
struct BuildRuneDto {
    id: u64,
    slot: u8,
    set: u8,
    stars: u8,
    level: u8,
    main_typ: u8,
    main_value: i32,
    innate_typ: u8,
    innate_value: i32,
    subs: Vec<(u8, i32, u8, u8)>,
}

/// Outcome of an optimization run, sent back from the background task.
#[derive(Clone)]
pub struct OptResult {
    pub builds: Vec<Build>,
    pub explored_count: usize,
    pub elapsed_ms: f64,
}

#[derive(Clone)]
struct CachedOptimization {
    fingerprint: String,
    result: OptResult,
}

// ---------------------------------------------------------------------------
// DTO Types
// ---------------------------------------------------------------------------

/// Worker message types
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum WorkerMessage {
    /// Worker is ready
    Ready { version: u32 },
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

/// Request DTO for sending to the optimizer worker.
#[derive(Debug, Clone, Serialize)]
struct OptimizeRequestDto {
    version: u32,
    request_id: u64,
    #[serde(rename = "type")]
    message_type: String,
    params: OptimizeParamsDto,
}

/// Optimization parameters DTO
#[derive(Debug, Clone, Serialize)]
struct OptimizeParamsDto {
    base: BaseStatsDto,
    runes: Vec<RuneDto>,
    allowed_sets: Vec<u8>,
    set_requirements: Vec<SetRequirementDto>,
    min: MinStatsDto,
    top_n: usize,
    sort: u8,
    damage_multiplier: f64,
    locked_rune_ids: Vec<u64>,
}

/// Base stats DTO
#[derive(Debug, Clone, Serialize)]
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

/// Rune DTO — `subs` entries are `(typ, value, grind, innate)` so the detail
/// view can show the grindstone bonus next to each substat and mark gemmed
/// lines (`innate == 1`).
#[derive(Debug, Clone, Serialize)]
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
    subs: Vec<(u8, i32, u8, u8)>,
}

/// Set requirement DTO
#[derive(Debug, Clone, Serialize)]
struct SetRequirementDto {
    set: u8,
}

/// Min stats DTO
#[derive(Debug, Clone, Serialize)]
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

/// Build DTO
#[derive(Debug, Clone, Deserialize)]
struct BuildDto {
    rune_ids: [u64; 6],
    runes: Vec<BuildRuneDto>,
    stats: StatsDto,
    set_counts: Vec<(u8, u8)>,
    sort_value: f64,
    satisfies_min: bool,
}

/// Stats DTO
#[derive(Debug, Clone, Deserialize)]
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
// Worker State Management
// ---------------------------------------------------------------------------

/// Global worker state for managing communication with the worker.
/// Note: Web Worker types are not Send/Sync, so we use Rc<RefCell<...>> for the worker.
/// In WASM, we're single-threaded, so we can use a thread-local static.
fn worker_inner() -> Rc<RefCell<WorkerStateInner>> {
    thread_local! {
        static INNER: Rc<RefCell<WorkerStateInner>> = Rc::new(RefCell::new(WorkerStateInner {
            worker: None,
            request_counter: 0,
            pending_callbacks: std::collections::HashMap::new(),
            worker_error: None,
            current_request_id: None,
            worker_generation: 0,
            cache_generation: 0,
            last_result_cache: None,
        }));
    }
    INNER.with(|inner| inner.clone())
}

struct WorkerStateInner {
    worker: Option<Worker>,
    request_counter: u64,
    pending_callbacks:
        std::collections::HashMap<u64, Arc<dyn Fn(Result<OptResult, String>) + Send + Sync>>,
    worker_error: Option<String>,
    current_request_id: Option<u64>,
    worker_generation: u64,
    cache_generation: u64,
    last_result_cache: Option<CachedOptimization>,
}

/// Evict the last successful result when imported data or team state changes.
pub fn invalidate_result_cache() {
    let inner_rc = worker_inner();
    let mut inner = inner_rc.borrow_mut();
    inner.cache_generation = inner.cache_generation.wrapping_add(1);
    inner.last_result_cache = None;
}

// ---------------------------------------------------------------------------
// Conversion Functions
// ---------------------------------------------------------------------------

/// Convert SortKey to u8 for serialization
fn sort_key_to_u8(key: SortKey) -> u8 {
    match key {
        SortKey::Hp => 0,
        SortKey::Atk => 1,
        SortKey::Def => 2,
        SortKey::Spd => 3,
        SortKey::CritRate => 4,
        SortKey::CritDmg => 5,
        SortKey::Accuracy => 6,
        SortKey::Resist => 7,
        SortKey::Damage => 8,
    }
}

/// Convert OptimizeParams to a DTO for serialization
fn params_to_dto(params: &OptimizeParams) -> OptimizeRequestDto {
    let request_params = OptimizeParamsDto {
        base: BaseStatsDto {
            hp: params.base.hp,
            atk: params.base.atk,
            def: params.base.def,
            spd: params.base.spd,
            crit_rate: params.base.crit_rate,
            crit_dmg: params.base.crit_dmg,
            resist: params.base.resist,
            accuracy: params.base.accuracy,
        },
        runes: params
            .runes
            .iter()
            .map(|r| RuneDto {
                id: r.id,
                slot: r.slot,
                set: u8::from(r.set),
                stars: r.stars,
                level: r.level,
                main_typ: r.main.typ,
                main_value: r.main.value,
                innate_typ: r.innate.typ,
                innate_value: r.innate.value,
                subs: r.subs.iter().map(|s| (s.typ, s.value, s.grind, s.innate)).collect(),
            })
            .collect(),
        allowed_sets: params.allowed_sets.iter().map(|s| u8::from(*s)).collect(),
        set_requirements: params
            .set_requirements
            .iter()
            .map(|req| SetRequirementDto {
                set: u8::from(req.set),
            })
            .collect(),
        min: MinStatsDto {
            hp: params.min.hp,
            atk: params.min.atk,
            def: params.min.def,
            spd: params.min.spd,
            crit_rate: params.min.crit_rate,
            crit_dmg: params.min.crit_dmg,
            accuracy: params.min.accuracy,
            resist: params.min.resist,
        },
        top_n: params.top_n,
        sort: sort_key_to_u8(params.sort),
        damage_multiplier: params.damage_multiplier,
        locked_rune_ids: params.locked_rune_ids.clone(),
    };

    OptimizeRequestDto {
        version: 1,
        request_id: 1, // Will be set when sending
        message_type: "optimize".to_string(),
        params: request_params,
    }
}

fn params_fingerprint(params: &OptimizeParamsDto) -> Result<String, serde_json::Error> {
    serde_json::to_string(params)
}

/// Convert a BuildDto to a Build
fn build_dto_to_build(dto: &BuildDto) -> Build {
    Build {
        rune_ids: dto.rune_ids,
        runes: dto
            .runes
            .iter()
            .map(|r| optimizer::BuildRune {
                id: r.id,
                slot: r.slot,
                set: RuneSet::from(r.set),
                stars: r.stars,
                level: r.level,
                main_typ: r.main_typ,
                main_value: r.main_value,
                innate_typ: r.innate_typ,
                innate_value: r.innate_value,
                subs: r.subs.iter().map(|&(t, v, g, innate)| (t, v, g, innate)).collect(),
            })
            .collect(),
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
            .iter()
            .map(|(s, c)| (RuneSet::from(*s), *c))
            .collect(),
        sort_value: dto.sort_value,
        satisfies_min: dto.satisfies_min,
    }
}

/// Convert all BuildDto to Build
fn build_dtos_to_builds(dtos: Vec<BuildDto>) -> Vec<Build> {
    dtos.into_iter()
        .map(|dto| build_dto_to_build(&dto))
        .collect()
}

// ---------------------------------------------------------------------------
// WorkerPool Implementation
// ---------------------------------------------------------------------------

fn spawn_worker(opt: OptimizerState, generation: u64) -> Result<Worker, String> {
    // The worker script uses ES module `import` statements, so it MUST be
    // loaded as a module worker (`type: "module"`); a classic worker would
    // throw "Uncaught SyntaxError: Cannot use import statement outside a module".
    let mut opts = WorkerOptions::new();
    opts.type_(WorkerType::Module);
    let worker = Worker::new_with_options("./optimizer-worker/optimizer-worker.js", &opts)
        .map_err(|error| format!("Impossible de créer le worker d'optimisation: {error:?}"))?;
    let error_state = opt;
    let onmessage_callback = Closure::wrap(Box::new(move |event: MessageEvent| {
        let inner_rc = worker_inner();
        if inner_rc.borrow().worker_generation != generation {
            return;
        }
        match from_value::<WorkerMessage>(event.data()) {
            Ok(WorkerMessage::Ready { version }) if version == 1 => {
                let inner_rc = worker_inner();
                inner_rc.borrow_mut().worker_error = None;
                error_state.worker_ready.set(true);
                if error_state.status.get() == OptimizationStatus::Starting {
                    error_state.status.set(OptimizationStatus::Idle);
                }
            }
            Ok(WorkerMessage::Ready { version }) => {
                let error = format!("Version de protocole worker invalide: {version}");
                worker_inner().borrow_mut().worker_error = Some(error.clone());
                error_state.worker_ready.set(false);
                error_state.status.set(OptimizationStatus::Failed);
                error_state.error.set(Some(error));
            }
            Ok(WorkerMessage::Result {
                version,
                request_id,
                elapsed_ms,
                explored_count,
                builds,
            }) => {
                let inner_rc = worker_inner();
                let mut inner = inner_rc.borrow_mut();
                if Some(request_id) != inner.current_request_id {
                    return;
                }
                let Some(callback) = inner.pending_callbacks.remove(&request_id) else {
                    return;
                };
                let result = if version == 1 {
                    Ok(OptResult {
                        builds: build_dtos_to_builds(builds),
                        explored_count,
                        elapsed_ms,
                    })
                } else {
                    let error = format!("Version de protocole worker invalide: {version}");
                    inner.worker_error = Some(error.clone());
                    error_state.worker_ready.set(false);
                    Err(error)
                };
                drop(inner);
                callback(result);
            }
            Ok(WorkerMessage::Error {
                version,
                request_id,
                error,
            }) => {
                let inner_rc = worker_inner();
                let mut inner = inner_rc.borrow_mut();
                if request_id.is_some_and(|id| Some(id) != inner.current_request_id) {
                    return;
                }
                let current_id = request_id.or(inner.current_request_id);
                let message = if version == 1 {
                    error
                } else {
                    format!("Version de protocole worker invalide: {version}")
                };
                let fatal = request_id.is_none() || version != 1;
                if fatal {
                    inner.worker_error = Some(message.clone());
                    error_state.worker_ready.set(false);
                }
                error_state.status.set(OptimizationStatus::Failed);
                error_state.error.set(Some(message.clone()));
                let callback = current_id.and_then(|id| inner.pending_callbacks.remove(&id));
                drop(inner);
                if let Some(callback) = callback {
                    callback(Err(message));
                } else {
                    console::error_1(&JsValue::from_str(&format!("[worker] Error: {message}")));
                }
            }
            Err(error) => {
                let inner_rc = worker_inner();
                let mut inner = inner_rc.borrow_mut();
                let callback = inner
                    .current_request_id
                    .and_then(|id| inner.pending_callbacks.remove(&id));
                let message = format!("Réponse worker invalide: {error}");
                inner.worker_error = Some(message.clone());
                error_state.worker_ready.set(false);
                error_state.status.set(OptimizationStatus::Failed);
                error_state.error.set(Some(message.clone()));
                drop(inner);
                if let Some(callback) = callback {
                    callback(Err(message));
                }
            }
        }
    }) as Box<dyn Fn(MessageEvent)>);
    worker.set_onmessage(Some(onmessage_callback.as_ref().unchecked_ref()));
    onmessage_callback.forget();
    Ok(worker)
}

impl WorkerPool {
    /// Create and retain the optimizer worker for the lifetime of the app.
    pub fn new(opt: OptimizerState) -> Self {
        let inner_rc = worker_inner();
        let generation = {
            let mut inner = inner_rc.borrow_mut();
            if inner.worker.is_some() {
                return WorkerPool;
            }
            inner.worker_generation = inner.worker_generation.wrapping_add(1);
            inner.worker_generation
        };
        opt.worker_ready.set(false);
        opt.status.set(OptimizationStatus::Starting);
        match spawn_worker(opt.clone(), generation) {
            Ok(worker) => {
                let mut inner = inner_rc.borrow_mut();
                inner.worker = Some(worker);
                inner.worker_error = None;
            }
            Err(error) => {
                inner_rc.borrow_mut().worker_error = Some(error.clone());
                opt.status.set(OptimizationStatus::Failed);
                opt.error.set(Some(error.clone()));
                console::warn_1(&JsValue::from_str(&format!("[worker] {error}")));
            }
        }
        WorkerPool
    }
}

/// Cancel the active computation by terminating its worker and replacing it.
pub fn cancel_optimization(opt: OptimizerState) {
    opt.status.set(OptimizationStatus::Cancelling);
    opt.worker_ready.set(false);
    opt.error.set(None);
    let inner_rc = worker_inner();
    let (old_worker, generation) = {
        let mut inner = inner_rc.borrow_mut();
        inner.pending_callbacks.clear();
        let next_id = inner.request_counter.checked_add(1).unwrap_or(1);
        inner.request_counter = next_id;
        inner.current_request_id = Some(next_id);
        inner.worker_error = None;
        inner.worker_generation = inner.worker_generation.wrapping_add(1);
        (inner.worker.take(), inner.worker_generation)
    };
    if let Some(worker) = old_worker {
        worker.terminate();
    }

    opt.status.set(OptimizationStatus::Starting);
    match spawn_worker(opt.clone(), generation) {
        Ok(worker) => {
            let mut inner = inner_rc.borrow_mut();
            inner.worker = Some(worker);
        }
        Err(error) => {
            inner_rc.borrow_mut().worker_error = Some(error.clone());
            opt.status.set(OptimizationStatus::Failed);
            opt.error.set(Some(error));
        }
    }
}

// ---------------------------------------------------------------------------
// Optimization Runner
// ---------------------------------------------------------------------------

/// Run the optimization using the Web Worker.
///
/// This sends the optimization request to the Web Worker and invokes the
/// callback when the response is received.
///
/// `on_done` is called on the main thread with the result.
pub fn run_optimization(
    params: OptimizeParams,
    opt: OptimizerState,
    on_done: Arc<dyn Fn(Result<OptResult, String>) + Send + Sync>,
) {
    let mut dto = params_to_dto(&params);
    let fingerprint = match params_fingerprint(&dto.params) {
        Ok(fingerprint) => fingerprint,
        Err(error) => {
            on_done(Err(format!(
                "Échec de calcul de l’empreinte des paramètres: {error}"
            )));
            return;
        }
    };

    let (worker, worker_error, cache_generation, cached_result) = {
        let inner_rc = worker_inner();
        let inner = inner_rc.borrow();
        let cached_result = inner
            .last_result_cache
            .as_ref()
            .filter(|entry| entry.fingerprint == fingerprint)
            .map(|entry| entry.result.clone());
        (
            inner.worker.clone(),
            inner.worker_error.clone(),
            inner.cache_generation,
            cached_result,
        )
    };

    if let Some(result) = cached_result {
        on_done(Ok(result));
        return;
    }

    if let Some(error) = worker_error {
        opt.status.set(OptimizationStatus::Failed);
        on_done(Err(error));
        return;
    }

    let worker = match worker {
        Some(w) => w,
        None => {
            opt.status.set(OptimizationStatus::Failed);
            on_done(Err(
                "Le worker d'optimisation n'est pas disponible.".to_string()
            ));
            return;
        }
    };
    if !opt.worker_ready.get() {
        opt.status.set(OptimizationStatus::Failed);
        on_done(Err(
            "Le worker d'optimisation n'est pas encore prêt.".to_string()
        ));
        return;
    }

    let user_callback = Arc::clone(&on_done);
    let cached_fingerprint = fingerprint;
    let cache_callback: Arc<dyn Fn(Result<OptResult, String>) + Send + Sync> =
        Arc::new(move |result| {
            if let Ok(value) = &result {
                let inner_rc = worker_inner();
                let mut inner = inner_rc.borrow_mut();
                if inner.cache_generation == cache_generation {
                    inner.last_result_cache = Some(CachedOptimization {
                        fingerprint: cached_fingerprint.clone(),
                        result: value.clone(),
                    });
                }
            }
            user_callback(result);
        });

    let request_id = {
        let inner_rc = worker_inner();
        let mut inner = inner_rc.borrow_mut();
        let id = inner.request_counter.checked_add(1).unwrap_or(1);
        inner.request_counter = id;
        inner
            .pending_callbacks
            .insert(id, Arc::clone(&cache_callback));
        inner.current_request_id = Some(id);
        id
    };

    dto.request_id = request_id;
    let message = match to_value(&dto) {
        Ok(message) => message,
        Err(error) => {
            fail_request(
                request_id,
                &cache_callback,
                format!("Échec de sérialisation de la requête: {error}"),
            );
            return;
        }
    };
    if let Err(error) = worker.post_message(&message) {
        fail_request(
            request_id,
            &cache_callback,
            format!("Échec d'envoi au worker: {error:?}"),
        );
    } else {
        opt.status.set(OptimizationStatus::Running);
    }
}

fn fail_request(
    request_id: u64,
    callback: &Arc<dyn Fn(Result<OptResult, String>) + Send + Sync>,
    error: String,
) {
    let inner_rc = worker_inner();
    let mut inner = inner_rc.borrow_mut();
    inner.pending_callbacks.remove(&request_id);
    drop(inner);
    callback(Err(error));
}

#[cfg(test)]
mod tests {
    use super::*;
    use optimizer::{MinStats, SetRequirement};

    fn test_params() -> OptimizeParams {
        OptimizeParams {
            base: Stats {
                hp: 1000,
                atk: 100,
                def: 100,
                spd: 100,
                crit_rate: 15,
                crit_dmg: 50,
                resist: 15,
                accuracy: 0,
            },
            runes: Vec::new(),
            allowed_sets: Vec::new(),
            set_requirements: Vec::new(),
            min: MinStats::default(),
            top_n: 50,
            sort: SortKey::Spd,
            damage_multiplier: 3.8,
            locked_rune_ids: Vec::new(),
        }
    }

    fn test_rune(id: u64) -> model::Rune {
        model::Rune {
            id,
            slot: 1,
            set: RuneSet::Swift,
            stars: 6,
            grade: 6,
            level: 15,
            max_level: 15,
            main: model::Effect { typ: 1, value: 100 },
            innate: model::Effect { typ: 0, value: 0 },
            subs: Vec::new(),
            sell_value: 0,
            equipped_on: None,
            ancient: false,
        }
    }

    #[test]
    fn parameter_fingerprint_tracks_result_inputs() {
        let params = test_params();
        let fingerprint = params_fingerprint(&params_to_dto(&params).params).unwrap();
        assert_eq!(
            fingerprint,
            params_fingerprint(&params_to_dto(&params).params).unwrap()
        );

        let mut changed = params.clone();
        changed.top_n += 1;
        assert_ne!(
            fingerprint,
            params_fingerprint(&params_to_dto(&changed).params).unwrap()
        );

        let mut changed = params.clone();
        changed.base.spd += 1;
        assert_ne!(
            fingerprint,
            params_fingerprint(&params_to_dto(&changed).params).unwrap()
        );

        let mut changed = params.clone();
        changed.runes.push(test_rune(7));
        assert_ne!(
            fingerprint,
            params_fingerprint(&params_to_dto(&changed).params).unwrap()
        );

        let mut changed = params.clone();
        changed.min.spd = 150;
        changed.set_requirements.push(SetRequirement {
            set: RuneSet::Swift,
        });
        assert_ne!(
            fingerprint,
            params_fingerprint(&params_to_dto(&changed).params).unwrap()
        );

        let mut changed = params.clone();
        changed.sort = SortKey::Hp;
        assert_ne!(
            fingerprint,
            params_fingerprint(&params_to_dto(&changed).params).unwrap()
        );

        let mut changed = params;
        changed.locked_rune_ids.push(42);
        assert_ne!(
            fingerprint,
            params_fingerprint(&params_to_dto(&changed).params).unwrap()
        );
    }

    #[test]
    fn cache_invalidation_clears_the_last_result() {
        let inner = worker_inner();
        inner.borrow_mut().last_result_cache = Some(CachedOptimization {
            fingerprint: "old".to_string(),
            result: OptResult {
                builds: Vec::new(),
                explored_count: 0,
                elapsed_ms: 0.0,
            },
        });

        invalidate_result_cache();
        assert!(inner.borrow().last_result_cache.is_none());
    }
}
