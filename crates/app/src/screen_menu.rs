//! Menu de navigation principal et dispatch de l'écran actif.
//!
//! [`ScreenMenu`] affiche la barre de navigation (bouton Importer + un bouton
//! par [`Screen`]) et rend le composant correspondant à l'écran courant.
//! Toute la logique de navigation entre pages vit ici : ajouter une page
//! consiste à ajouter une variante dans [`Screen`](crate::state::Screen) et
//! un bras dans [`ScreenMenu::view_for`].

use leptos::prelude::*;

use crate::import::ImportScreen;
use crate::screens::{
    ArtifactsScreen, BoxScreen, OptimizerScreen, ProfilScreen, RelicsScreen, RunesScreen,
};
use crate::state::{AppState, Screen};

/// Style d'un bouton de navigation : mis en évidence s'il est actif.
fn nav_style(active: bool) -> String {
    if active {
        "background:#2b6cb0; color:#fff; border:1px solid #2b6cb0; border-radius:6px; padding:0.4rem 0.9rem; cursor:pointer;".into()
    } else {
        "background:#fff; color:#2b6cb0; border:1px solid #2b6cb0; border-radius:6px; padding:0.4rem 0.9rem; cursor:pointer;".into()
    }
}

/// Barre de navigation + contenu de l'écran actif.
#[component]
pub fn ScreenMenu(state: AppState) -> impl IntoView {
    let nav_state = state.clone();
    view! {
        <nav style="display:flex; gap:0.5rem; flex-wrap:wrap; margin-bottom:1.5rem;">
            <button
                on:click=move |_| state.screen.set(Screen::Import)
                style=move || nav_style(state.screen.get() == Screen::Import)
            >"Importer"</button>
            // `move ||` closure: tracks `box_` reactively so the buttons
            // enable as soon as an export is imported.
            {move || {
                let loaded = nav_state.box_.get().is_some();
                Screen::all().iter().map(|&s| {
                    let st = nav_state.clone();
                    view! {
                        <button
                            disabled=move || !loaded
                            on:click=move |_| st.screen.set(s)
                            style=move || nav_style(st.screen.get() == s)
                        >{s.label()}</button>
                    }
                }).collect_view()
            }}
        </nav>

        {move || state.view_for()}
    }
}

/// Extension de [`AppState`] : rend la vue de l'écran courant.
impl AppState {
    /// Retourne la vue correspondant à [`AppState::screen`].
    /// Centralise le dispatch de navigation : c'est le seul endroit à
    /// modifier quand on ajoute un nouvel écran.
    pub fn view_for(&self) -> AnyView {
        let state = self.clone();
        match self.screen.get() {
            Screen::Import => view! { <ImportScreen state=state.clone() /> }.into_any(),
            Screen::Profil => view! { <ProfilScreen state=state.clone() /> }.into_any(),
            Screen::Box => view! { <BoxScreen state=state.clone() /> }.into_any(),
            Screen::Runes => view! { <RunesScreen state=state.clone() /> }.into_any(),
            Screen::Artefacts => view! { <ArtifactsScreen state=state.clone() /> }.into_any(),
            Screen::Reliques => view! { <RelicsScreen state=state.clone() /> }.into_any(),
            Screen::Optimiseur => view! { <OptimizerScreen state=state.clone() /> }.into_any(),
        }
    }
}
