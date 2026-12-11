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

/// Root component: import screen (seul écran visible au premier chargement),
/// puis navigation + écran actif une fois un export importé.
#[component]
fn App() -> impl IntoView {
    let isolated = cross_origin_isolated();
    let state = AppState::new(isolated);
    provide_context(state.clone());

    view! {
        <main style="font-family: system-ui, sans-serif; max-width: 72rem; margin: 2rem auto; padding: 0 1rem;">
            {move || {
                // Sans export chargé : uniquement la page d'import, sans en-tête.
                if state.box_.get().is_none() {
                    let st = state.clone();
                    return view! { <ScreenMenu state=st /> }.into_any();
                }
                let header_note = "Calcul dans un worker dédié — interface toujours réactive.".to_string();
                view! {
                    <>
                        <h1>"SW Analyzer Account"</h1>
                        <p style="color:#666; font-size:0.9rem;">
                            "Site pour analyser son compte Summoners War. Aucun serveur, 100% en local."
                            <code>"crossOriginIsolated = "</code>
                            <strong style:color=if isolated { "green" } else { "red" }>
                                {if isolated { "true" } else { "false" }}
                            </strong>
                            " — " {header_note}
                        </p>
                        <ScreenMenu state=state.clone() />
                    </>
                }.into_any()
            }}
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
