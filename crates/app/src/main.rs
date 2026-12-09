//! WASM UI entry point (Leptos CSR). This is the only crate allowed to depend
//! on `web-sys` / `wasm-bindgen`; the engine crates stay pure.

mod import;
mod screen_menu;
mod screens;
mod state;
mod team;
mod worker;

use leptos::prelude::*;
use wasm_bindgen::JsCast;

use screen_menu::ScreenMenu;
use state::AppState;

/// Read the JS global `crossOriginIsolated` flag. It is `true` only when the
/// page is served with COOP: same-origin + COEP: require-corp, which unlocks
/// SharedArrayBuffer (needed by wasm-bindgen-rayon for the parallel pool).
fn cross_origin_isolated() -> bool {
    js_sys::Reflect::get(&js_sys::global(), &"crossOriginIsolated".into())
        .ok()
        .and_then(|v| v.dyn_into::<js_sys::Boolean>().ok())
        .and_then(|b| b.as_bool())
        .unwrap_or(false)
}

/// Root component: import screen + navigation + active screen.
#[component]
fn App() -> impl IntoView {
    let isolated = cross_origin_isolated();
    // AppState::new also initialises the rayon worker pool (step 5) when
    // `isolated` is true.
    let state = AppState::new(isolated);
    let pool = state.pool.clone();
    provide_context(state.clone());

    let header_note = if isolated {
        format!(
            "Headers COOP/COEP servis : pool WASM multi-thread actif ({} threads, calcul non bloquant).",
            pool.threads
        )
    } else {
        "Headers COOP/COEP absents : fallback mono-thread (calcul toujours en tâche de fond). \
         Servez dist/ avec ./serve.py pour activer le multi-thread.".to_string()
    };

    view! {
        <main style="font-family: system-ui, sans-serif; max-width: 72rem; margin: 2rem auto; padding: 0 1rem;">
            <h1>"SW Optimizer"</h1>
            <p style="color:#666; font-size:0.9rem;">
                "Optimiseur de runes Summoners War — 100 % client-side, calcul parallélisé (étape 5). "
                <code>"crossOriginIsolated = "</code>
                <strong style:color=if isolated { "green" } else { "red" }>
                    {if isolated { "true" } else { "false" }}
                </strong>
                {if pool.active {
                    format!(" — pool rayon : {} threads", pool.threads)
                } else {
                    " — mono-thread (fallback)".to_string()
                }}
                " — " {header_note}
            </p>

            <ScreenMenu state=state.clone() />
        </main>
    }
}

fn main() {
    // When `wasm-bindgen-rayon` spawns its worker pool, each worker loads this
    // same `app_bg.wasm` module and wasm-bindgen runs the start function (i.e.
    // this `main`) inside the worker as well. A worker has no `window`, so
    // `tachys::dom::window()` (`web_sys::window().unwrap()`) panics with
    // "called `Option::unwrap()` on a `None` value" at dom.rs:7 — exactly the
    // crash seen when the +atomics pool initialises. Guard: only mount the UI
    // when we actually run in a page (window present); workers just return and
    // serve rayon tasks.
    if web_sys::window().is_none() {
        return;
    }
    console_error_panic_hook::set_once();
    leptos::mount::mount_to_body(App);
}
