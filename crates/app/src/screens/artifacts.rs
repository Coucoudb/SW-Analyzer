//! Écran Artefacts : inventaire des artefacts (arme / armure), filtrable par
//! type, avec propriétaire de chaque artefact.

use leptos::prelude::*;
use model::{Artifact, Element};

use super::helpers::{element_label, monster_name};
use crate::state::AppState;

pub fn artifact_kind_label(kind: u8) -> &'static str {
    match kind {
        1 => "Arme",
        2 => "Armure",
        _ => "?",
    }
}

/// Artefact main effect ids 100/101/102 = PV/ATQ/DÉF flat; others shown raw.
pub fn artifact_main_label(main: &[i32]) -> String {
    match main.first().copied().unwrap_or(0) {
        100 => format!("PV +{}", main.get(1).copied().unwrap_or(0)),
        101 => format!("ATQ +{}", main.get(1).copied().unwrap_or(0)),
        102 => format!("DÉF +{}", main.get(1).copied().unwrap_or(0)),
        id => format!("effet #{} = {}", id, main.get(1).copied().unwrap_or(0)),
    }
}

#[component]
pub fn ArtifactsScreen(state: AppState) -> impl IntoView {
    let bx = state.box_;
    let filter_kind = RwSignal::new(0u8);

    view! {
        <section>
            <h2>"Inventaire — artefacts"</h2>
            <div style="margin-bottom:1rem;">
                <label>"Type "
                    <select on:change=move |ev| { filter_kind.set(event_target_value(&ev).parse().unwrap_or(0)); }>
                        <option value="0">"Tous"</option>
                        <option value="1">"Arme"</option>
                        <option value="2">"Armure"</option>
                    </select>
                </label>
            </div>
            {move || {
                let Some(b) = bx.get() else { return view! { <p>"Aucun export chargé."</p> }.into_any() };
                let fk = filter_kind.get();
                let arts: Vec<Artifact> = b.artifacts.iter()
                    .filter(|a| fk == 0 || a.kind == fk)
                    .cloned()
                    .collect();
                let total = b.artifacts.len();
                view! {
                    <p style="color:#666">{arts.len()} " / " {total} " artefacts"</p>
                    <table style="border-collapse:collapse; width:100%; font-size:0.85rem;">
                        <thead>
                            <tr style="text-align:left; border-bottom:2px solid #ccc;">
                                <th>"ID"</th><th>"Type"</th><th>"Élém."</th><th>"Niv."</th><th>"Principale"</th><th>"Sous-effets"</th><th>"Équipé sur"</th>
                            </tr>
                        </thead>
                        <tbody>
                        <For
                            each=move || arts.clone()
                            key=|a| a.id
                            children=move |a| {
                                let owner = a.equipped_on.and_then(|uid| b.monster(uid)).map(|m| monster_name(m)).unwrap_or_else(|| "—".into());
                                let subs: Vec<String> = a.subs.iter().map(|s| {
                                    format!("#{} = {}", s.first().copied().unwrap_or(0), s.get(1).copied().unwrap_or(0))
                                }).collect();
                                let elem = if a.element == 0 { "—".to_string() } else { element_label(Element::from(a.element)).to_string() };
                                view! {
                                    <tr style="border-bottom:1px solid #eee;">
                                        <td><code style="font-size:0.75rem">{a.id}</code></td>
                                        <td>{artifact_kind_label(a.kind)}</td>
                                        <td>{elem}</td>
                                        <td>"+" {a.level}</td>
                                        <td>{artifact_main_label(&a.main)}</td>
                                        <td>{subs.join(", ")}</td>
                                        <td>{owner}</td>
                                    </tr>
                                }
                            }
                        />
                        </tbody>
                    </table>
                }.into_any()
            }}
        </section>
    }
}
