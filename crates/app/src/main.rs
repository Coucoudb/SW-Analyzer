//! WASM UI entry point (Leptos CSR). This is the only crate allowed to depend
//! on `web-sys` / `wasm-bindgen`; the engine crates stay pure.

mod import;
mod screen_menu;
mod screens;
mod state;
mod team;
mod worker;

use leptos::prelude::*;

use screen_menu::ScreenMenu;
use state::AppState;

/// Root component: import screen (seul écran visible au premier chargement),
/// puis navigation + écran actif une fois un export importé.
#[component]
fn App() -> impl IntoView {
    let state = AppState::new();
    provide_context(state.clone());

    view! {
        <main style="font-family: system-ui, sans-serif; max-width: 72rem; margin: 2rem auto; padding: 0 1rem;">
            {move || {
                // Sans export chargé : uniquement la page d'import, sans en-tête.
                if state.box_.get().is_none() {
                    let st = state.clone();
                    return view! { <ScreenMenu state=st /> }.into_any();
                }
                view! {
                    <>
                        <h1>"SW Analyzer Account"</h1>
                        <p style="color:#666; font-size:0.9rem;">
                            "Site pour analyser son compte Summoners War. Aucun serveur, 100% en local."
                            " — Calcul d'optimisation dans un worker dédié."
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
