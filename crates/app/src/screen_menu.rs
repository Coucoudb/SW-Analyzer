//! Dispatch de l'écran actif.
//!
//! Tant qu'aucun export SWEX n'est importé, seul l'écran d'import est affiché
//! (pas de barre de navigation : impossible de naviguer sans données).
//! Dès qu'un export est chargé ([`AppState::set_box`] bascule vers
//! [`Screen::Profil`]), la barre de navigation apparaît avec un bouton par
//! [`Screen`] plus un bouton « Importer » pour recharger un autre fichier.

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

/// Écran d'import seul (aucun menu tant qu'aucun JSON n'est chargé), ou barre
/// de navigation + contenu de l'écran actif.
#[component]
pub fn ScreenMenu(state: AppState) -> impl IntoView {
    let nav_state = state.clone();
    view! {
        {move || {
            if nav_state.box_.get().is_none() {
                // Aucun export chargé : page d'import plein écran, pas de menu.
                let st = nav_state.clone();
                view! { <ImportScreen state=st /> }.into_any()
            } else {
                let nav = nav_state.clone();
                view! {
                    <nav style="display:flex; gap:0.5rem; flex-wrap:wrap; margin-bottom:1.5rem;">
                        <button
                            on:click=move |_| nav.screen.set(Screen::Import)
                            style=move || nav_style(nav.screen.get() == Screen::Import)
                        >"Importer"</button>
                        {Screen::all().iter().map(|&s| {
                            let st = nav.clone();
                            view! {
                                <button
                                    on:click=move |_| st.screen.set(s)
                                    style=move || nav_style(st.screen.get() == s)
                                >{s.label()}</button>
                            }
                        }).collect_view()}
                    </nav>
                    {move || nav.view_for()}
                }.into_any()
            }
        }}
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
