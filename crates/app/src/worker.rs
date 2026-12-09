//! Step 5 — parallel WASM: worker pool + non-blocking optimization.
//!
//! Two layers:
//!
//! 1. [`WorkerPool::init`] calls `wasm_bindgen_rayon::init_thread_pool` once
//!    at startup **only when the binary was compiled with `+atomics`** (the
//!    multi-thread release built by `./build.sh`) **and** the page is
//!    `crossOriginIsolated` with a working `SharedArrayBuffer`. It returns a
//!    `Promise` that resolves when the N web workers (N =
//!    `navigator.hardwareConcurrency`) sharing a `SharedArrayBuffer` are
//!    ready, which makes `rayon`'s `par_iter` inside
//!    [`optimizer::optimize_parallel`] actually run on multiple threads.
//!
//! 2. [`run_optimization`] schedules the whole computation with
//!    `queueMicrotask` (NOT `wasm_bindgen_futures::spawn_local`: in a
//!    `+atomics` build js-sys' spawn_local routes through
//!    `Atomics.waitAsync` and throws "not a shared typed array" when the page
//!    is not crossOriginIsolated). `queueMicrotask` is a plain JS microtask:
//!    the UI event loop is never blocked. The DFS runs on the rayon pool
//!    (or synchronously on the main thread in the mono-thread fallback), and
//!    the result is delivered back through a callback when done.
//!
//! Fallback: in any build without `+atomics`, or when COOP/COEP headers are
//! absent (`crossOriginIsolated === false`), we skip the pool entirely and
//! call [`optimizer::optimize`] (mono-thread) — still non-blocking for the UI.

use std::sync::Arc;

use wasm_bindgen::JsCast;

/// Shared handle to the worker-pool state, provided at the root.
#[derive(Clone)]
pub struct WorkerPool {
    /// True when the multi-thread path is usable: binary compiled with
    /// `+atomics` AND `crossOriginIsolated` AND a working `SharedArrayBuffer`.
    pub active: bool,
    /// Number of threads requested for the pool (hardware concurrency),
    /// 1 when in mono-thread fallback.
    pub threads: usize,
}

/// True only when this binary was compiled with the `+atomics` target feature
/// (the multi-thread release). In that case `wasm-bindgen-rayon` is linked and
/// js-sys uses its SharedArrayBuffer-based executor, which REQUIRES the page
/// to be crossOriginIsolated.
#[cfg(all(target_arch = "wasm32", target_feature = "atomics"))]
const ATOMICS_BUILD: bool = true;
#[cfg(not(all(target_arch = "wasm32", target_feature = "atomics")))]
const ATOMICS_BUILD: bool = false;

impl WorkerPool {
    /// Detect the runtime capabilities and, when everything is green, start
    /// the rayon worker pool via `wasm-bindgen-rayon`.
    pub fn init() -> Self {
        if !ATOMICS_BUILD {
            // Mono-thread binary (trunk serve, --no-threads, native check):
            // no pool, no SharedArrayBuffer needed.
            return WorkerPool { active: false, threads: 1 };
        }
        let isolated = cross_origin_isolated();
        if !isolated {
            web_sys::console::warn_1(&wasm_bindgen::JsValue::from_str(
                "[worker] +atomics build but crossOriginIsolated=false: mono-thread fallback. \
                 Serve dist/ with serve.py (COOP/COEP) to enable the multi-thread pool.",
            ));
            return WorkerPool { active: false, threads: 1 };
        }
        if !shared_array_buffer_available() {
            web_sys::console::warn_1(&wasm_bindgen::JsValue::from_str(
                "[worker] SharedArrayBuffer unavailable despite crossOriginIsolated: mono-thread fallback.",
            ));
            return WorkerPool { active: false, threads: 1 };
        }
        let threads = hardware_concurrency();
        #[cfg(all(target_arch = "wasm32", target_feature = "atomics"))]
        {
            // SAFETY GUARD: in a +atomics build, js-sys' spawn_local/JsFuture
            // route through Atomics.waitAsync on the wasm memory, which throws
            // "[object Int32Array] is not a shared typed array" when the page
            // is not crossOriginIsolated. We have already verified both
            // `crossOriginIsolated` and that `new SharedArrayBuffer(8)` works,
            // so the wasm memory IS a SharedArrayBuffer here and waitAsync is
            // safe. We therefore do NOT use spawn_local/JsFuture; we drive the
            // JS Promise directly with plain JS callbacks (`Promise::then`).
            let promise = wasm_bindgen_rayon::init_thread_pool(threads);
            let on_ok: wasm_bindgen::closure::Closure<dyn FnMut(wasm_bindgen::JsValue)> =
                wasm_bindgen::closure::Closure::wrap(Box::new(move |_: wasm_bindgen::JsValue| {
                    web_sys::console::log_1(&wasm_bindgen::JsValue::from_str(&format!(
                        "[worker] rayon pool initialised with {threads} threads (SharedArrayBuffer OK)"
                    )));
                }));
            let on_err: wasm_bindgen::closure::Closure<dyn FnMut(wasm_bindgen::JsValue)> =
                wasm_bindgen::closure::Closure::wrap(Box::new(move |e: wasm_bindgen::JsValue| {
                    web_sys::console::warn_1(&wasm_bindgen::JsValue::from_str(&format!(
                        "[worker] init_thread_pool failed ({e:?}), mono-thread fallback"
                    )));
                }));
            // `Promise::then` in this js-sys version takes the closure by
            // reference (ScopedClosure), so pass `&on_ok` / `&on_err` directly.
            let resolved = js_sys::Promise::then(&promise, &on_ok);
            let _ = js_sys::Promise::catch(&resolved, &on_err);
            on_ok.forget();
            on_err.forget();
        }
        WorkerPool { active: true, threads }
    }
}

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

/// True if a real `SharedArrayBuffer` can be allocated right now. In a
/// +atomics WASM build, js-sys picks the multithread executor based on
/// +atomics alone; calling spawn_local/JsFuture without a real
/// SharedArrayBuffer makes Atomics.waitAsync throw
/// "[object Int32Array] is not a shared typed array".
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
    args.push(&8.into());
    js_sys::Reflect::construct(&ctor, &args).is_ok()
}

/// Outcome of an optimization run, sent back from the background task.
pub struct OptResult {
    pub builds: Vec<optimizer::Build>,
    pub explored_hint: usize,
    pub used_parallel: bool,
    pub elapsed_ms: f64,
}

/// Run the optimization off the UI thread.
///
/// - If the pool is active (atomics build + isolated page), uses
///   [`optimizer::optimize_parallel`] (rayon on the worker pool).
/// - Otherwise falls back to [`optimizer::optimize`] (mono-thread).
///
/// The heavy work is scheduled with `queueMicrotask` (NOT
/// `wasm_bindgen_futures::spawn_local`): in a `+atomics` build js-sys'
/// `spawn_local` routes through `Atomics.waitAsync` on the wasm memory and
/// throws "[object Int32Array] is not a shared typed array" when the page is
/// not crossOriginIsolated. `queueMicrotask` is a plain JS microtask that
/// never touches SharedArrayBuffer, so it is safe in every build, and it
/// still yields to the event loop so the UI keeps rendering between chunks.
///
/// `on_done` is called on the main thread with the result.
pub fn run_optimization(
    pool: WorkerPool,
    params: optimizer::OptimizeParams,
    on_done: Arc<dyn Fn(OptResult) + Send + Sync>,
) {
    let use_parallel = pool.active && cross_origin_isolated() && shared_array_buffer_available();
    let cb: wasm_bindgen::closure::Closure<dyn FnMut()> =
        wasm_bindgen::closure::Closure::wrap(Box::new(move || {
        let perf = web_sys::window().and_then(|w| w.performance());
        let t0 = perf.as_ref().map(|p| p.now()).unwrap_or(0.0);
        // Heavy work: rayon pool when available, else mono-thread. Runs inside
        // this microtask; with the pool active the DFS itself is spread across
        // worker threads, so the main thread returns to the event loop quickly.
        let builds = if use_parallel {
            optimizer::optimize_parallel(&params)
        } else {
            optimizer::optimize(&params)
        };
        let t1 = perf.as_ref().map(|p| p.now()).unwrap_or(0.0);
        on_done(OptResult {
            explored_hint: builds.len(),
            builds,
            used_parallel: use_parallel,
            elapsed_ms: t1 - t0,
        });
        }));
    // queueMicrotask schedules the callback as a JS microtask — no
    // SharedArrayBuffer, no Atomics.waitAsync, safe in every build.
    if let Some(window) = web_sys::window() {
        let cb_fn: &js_sys::Function = cb.as_ref().unchecked_ref();
        window.queue_microtask(cb_fn);
    }
    cb.forget();
}
