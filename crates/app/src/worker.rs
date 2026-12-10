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

use std::sync::Arc;
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::{prelude::*, JsCast};
use js_sys;
use web_sys::{MessageEvent, Worker, console};

use serde::{Serialize, Deserialize};
use serde_wasm_bindgen::from_value;

use optimizer::{Build, OptimizeParams, SortKey};
use mechanics::Stats;
use model::RuneSet;

// ---------------------------------------------------------------------------
// WorkerPool State
// ---------------------------------------------------------------------------

/// Shared handle to the optimizer worker state, provided at the root.
#[derive(Clone, Default)]
pub struct WorkerPool {
    /// Whether the worker is ready to process requests.
    pub worker_ready: bool,
}

/// Outcome of an optimization run, sent back from the background task.
pub struct OptResult {
    pub builds: Vec<Build>,
    pub explored_hint: usize,
    pub elapsed_ms: f64,
}

// ---------------------------------------------------------------------------
// DTO Types
// ---------------------------------------------------------------------------

/// Worker message types
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum WorkerMessage {
    /// Worker is ready
    Ready {},
    /// Optimization result
    Result {
        request_id: u64,
        elapsed_ms: f64,
        explored_count: usize,
        builds: Vec<BuildDto>,
    },
    /// Error response
    Error {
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

/// Rune DTO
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
    subs: Vec<(u8, i32)>,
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

/// Response DTO from the optimizer worker.
#[derive(Debug, Clone, Deserialize)]
struct OptimizeResponseDto {
    version: u32,
    request_id: u64,
    status: String,
    #[serde(default)]
    error: Option<String>,
    elapsed_ms: f64,
    explored_count: usize,
    builds: Vec<BuildDto>,
}

/// Build DTO
#[derive(Debug, Clone, Deserialize)]
struct BuildDto {
    rune_ids: [u64; 6],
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
            worker_ready: false,
            current_request_id: None,
            running: false,
        }));
    }
    INNER.with(|inner| inner.clone())
}

struct WorkerStateInner {
    worker: Option<Worker>,
    request_counter: u64,
    pending_callbacks: std::collections::HashMap<u64, Arc<dyn Fn(OptResult) + Send + Sync>>,
    worker_ready: bool,
    current_request_id: Option<u64>,
    running: bool,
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
        runes: params.runes.iter().map(|r| RuneDto {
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
        }).collect(),
        allowed_sets: params.allowed_sets.iter().map(|s| u8::from(*s)).collect(),
        set_requirements: params.set_requirements.iter().map(|req| SetRequirementDto {
            set: u8::from(req.set),
        }).collect(),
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
        request_id: 0, // Will be set when sending
        message_type: "optimize".to_string(),
        params: request_params,
    }
}

/// Convert a BuildDto to a Build
fn build_dto_to_build(dto: &BuildDto) -> Build {
    Build {
        rune_ids: dto.rune_ids,
        runes: Vec::new(), // Will be populated from the rune inventory if needed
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
        set_counts: dto.set_counts.iter()
            .map(|(s, c)| (RuneSet::from(*s), *c))
            .collect(),
        sort_value: dto.sort_value,
        satisfies_min: dto.satisfies_min,
    }
}

/// Convert all BuildDto to Build
fn build_dtos_to_builds(dtos: Vec<BuildDto>) -> Vec<Build> {
    dtos.into_iter().map(|dto| build_dto_to_build(&dto)).collect()
}

// ---------------------------------------------------------------------------
// WorkerPool Implementation
// ---------------------------------------------------------------------------

impl WorkerPool {
    /// Create a new WorkerPool that uses a dedicated Web Worker for optimization.
    pub fn new() -> Self {
        // Check if we're in a browser environment (not a worker)
        if web_sys::window().is_none() {
            return WorkerPool::default();
        }

        // Initialize the worker and global state
        let worker_url = "/optimizer-worker/optimizer-worker.js";
        
        match web_sys::Worker::new(worker_url) {
            Ok(worker) => {
                // Initialize global worker state
                worker_inner().borrow_mut().worker = Some(worker.clone());

                // Set up message handler
                let onmessage_callback = Closure::wrap(Box::new(move |event: MessageEvent| {
                    let data = event.data();
                    
                    // Try to parse as structured object first
                    if let Ok(message) = from_value::<WorkerMessage>(data.clone()) {
                        match message {
                            WorkerMessage::Ready {} => {
                                worker_inner().borrow_mut().worker_ready = true;
                            }
                            WorkerMessage::Result { request_id, elapsed_ms, explored_count, builds } => {
                                // Check if this is the current request
                                let inner_rc = worker_inner();
                                let mut inner = inner_rc.borrow_mut();
                                if Some(request_id) == inner.current_request_id {
                                    let builds = build_dtos_to_builds(builds);
                                    let result = OptResult {
                                        builds,
                                        explored_hint: explored_count,
                                        elapsed_ms,
                                    };
                                    
                                    // Find and call the callback
                                    if let Some(callback) = inner.pending_callbacks.remove(&request_id) {
                                        inner.running = false;
                                        callback(result);
                                    }
                                }
                            }
                            WorkerMessage::Error { request_id, error } => {
                                let inner_rc = worker_inner();
                                let mut inner = inner_rc.borrow_mut();
                                if request_id.map_or(true, |id| Some(id) == inner.current_request_id) {
                                    inner.running = false;
                                    console::error_1(&JsValue::from_str(&format!(
                                        "[worker] Error: {}", error
                                    )));
                                }
                            }
                        }
                    } else if let Some(text) = data.as_string() {
                        // Fallback to JSON parsing for backward compatibility
                        match serde_json::from_str::<OptimizeResponseDto>(&text) {
                            Ok(response) => {
                                if response.status == "ready" {
                                    worker_inner().borrow_mut().worker_ready = true;
                                } else if response.status == "error" {
                                    worker_inner().borrow_mut().running = false;
                                }
                            }
                            Err(e) => {
                                console::error_1(&JsValue::from_str(&format!(
                                    "[worker] Error parsing response: {}", e
                                )));
                            }
                        }
                    }
                }) as Box<dyn Fn(MessageEvent)>);

                // Store the callback in the worker object
                worker.set_onmessage(Some(onmessage_callback.as_ref().unchecked_ref()));

                // Leak the callback to keep it alive
                onmessage_callback.forget();

                WorkerPool {
                    worker_ready: false,
                }
            }
            Err(e) => {
                console::warn_1(&JsValue::from_str(&format!(
                    "[worker] Failed to create worker: {:?}", e
                )));
                WorkerPool::default()
            }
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
    on_done: Arc<dyn Fn(OptResult) + Send + Sync>,
) {
    // Get the worker from global state
    let worker = {
        let inner_rc = worker_inner();
        let inner = inner_rc.borrow();
        inner.worker.clone()
    };

    let worker = match worker {
        Some(w) => w,
        None => {
            // Fallback to direct calculation if worker creation failed
            fallback_optimization(params, on_done);
            return;
        }
    };

    // Generate request ID and store callback
    let request_id = {
        let inner_rc = worker_inner();
        let mut inner = inner_rc.borrow_mut();
        let id = inner.request_counter;
        inner.request_counter += 1;
        inner.pending_callbacks.insert(id, Arc::clone(&on_done));
        
        // Set current request and running state
        inner.current_request_id = Some(id);
        inner.running = true;
        id
    };

    // Convert params to DTO
    let mut dto = params_to_dto(&params);
    dto.request_id = request_id;

    // Serialize and send to worker
    if let Ok(json_string) = serde_json::to_string(&dto) {
        if let Err(e) = worker.post_message(&JsValue::from_str(&json_string)) {
            console::error_1(&JsValue::from_str(&format!(
                "[worker] Failed to send message: {:?}", e
            )));
            // Reset running state
            worker_inner().borrow_mut().running = false;
            // Fallback to direct calculation
            fallback_optimization(params, Arc::clone(&on_done));
        }
    } else {
        console::error_1(&JsValue::from_str(
            "[worker] Failed to serialize request"
        ));
        // Reset running state
        worker_inner().borrow_mut().running = false;
        // Fallback to direct calculation
        fallback_optimization(params, on_done);
    }
}

/// Fallback to direct optimization when worker is not available
fn fallback_optimization(params: OptimizeParams, on_done: Arc<dyn Fn(OptResult) + Send + Sync>) {
    console::warn_1(&JsValue::from_str(
        "[worker] Using fallback direct optimization"
    ));
    
    if let Some(window) = web_sys::window() {
        if let Some(perf) = window.performance() {
            let t0 = perf.now();
            
            let builds = optimizer::optimize(&params);
            let t1 = perf.now();
            
            on_done(OptResult {
                explored_hint: builds.len(),
                builds,
                elapsed_ms: t1 - t0,
            });
            return;
        }
    }
    
    // Fallback without timing
    let builds = optimizer::optimize(&params);
    on_done(OptResult {
        explored_hint: builds.len(),
        builds,
        elapsed_ms: 0.0,
    });
}

// ---------------------------------------------------------------------------
// Helper functions for detecting browser capabilities (kept for compatibility)
// ---------------------------------------------------------------------------

fn cross_origin_isolated() -> bool {
    js_sys::Reflect::get(&js_sys::global(), &"crossOriginIsolated".into())
        .ok()
        .and_then(|v| v.dyn_into::<js_sys::Boolean>().ok())
        .and_then(|b| b.as_bool())
        .unwrap_or(false)
}

fn hardware_concurrency() -> usize {
    js_sys::Reflect::get(&js_sys::global(), &"navigator".into())
        .ok()
        .and_then(|nav| js_sys::Reflect::get(&nav, &"hardwareConcurrency".into()).ok())
        .and_then(|v| v.as_f64())
        .map(|n| n.max(1.0) as usize)
        .unwrap_or(4)
}

fn shared_array_buffer_available() -> bool {
    if !cross_origin_isolated() {
        return false;
    }
    let global = js_sys::global();
    let Ok(sab) = js_sys::Reflect::get(&global, &"SharedArrayBuffer".into()) else {
        return false;
    };
    if sab.is_undefined() || sab.is_null() {
        return false;
    }
    let ctor: js_sys::Function = match sab.dyn_into() {
        Ok(c) => c,
        Err(_) => return false,
    };
    let args = js_sys::Array::new();
    args.push(&JsValue::from_f64(8.0));
    let instance = js_sys::Reflect::construct(&ctor, &args);
    instance.is_ok()
}
