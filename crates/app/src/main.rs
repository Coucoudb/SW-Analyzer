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
    let state = AppState::new(isolated);
    provide_context(state.clone());

    let header_note = "Calcul dans un worker dédié — interface toujours réactive.".to_string();

    view! {
        <main style="font-family: system-ui, sans-serif; max-width: 72rem; margin: 2rem auto; padding: 0 1rem;">
            <h1>"SW Optimizer"</h1>
            <p style="color:#666; font-size:0.9rem;">
                "Optimiseur de runes Summoners War — 100 % client-side, calcul dans un worker dédié. "
                <code>"crossOriginIsolated = "</code>
                <strong style:color=if isolated { "green" } else { "red" }>
                    {if isolated { "true" } else { "false" }}
                </strong>
                " — " {header_note}
            </p>

            <ScreenMenu state=state.clone() />
        </main>
    }
}

fn main() {
    // Only mount the UI when we actually run in a page (window present)
    if web_sys::window().is_none() {
        return;
    }
    console_error_panic_hook::set_once();
    leptos::mount::mount_to_body(App);
}
