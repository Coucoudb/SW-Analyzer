//! Écran Artefacts : inventaire des artefacts, filtrable par catégorie
//! (artefact d'attribut élémentaire ou artefact de type), puis par attribut
//! (lumière, ténèbres, feu, eau, vent) ou type (attaque, défense, PV, support),
//! et enfin par stat principale (ATQ / DÉF / PV).
//!
//! - **Artefact d'attribut** : élément élémentaire + stat principale (ATQ/DÉF/PV).
//! - **Artefact de type** : type (attaque/défense/PV/support) + stat principale.

use leptos::prelude::*;
use model::{Artifact, ArtifactStyle, Element};

use super::effects::{
    artifact_main_effect_label, artifact_sub_effect_label, format_artifact_main, format_artifact_sub,
};
use super::helpers::{element_label, monster_name};
use crate::state::AppState;

/// Liste triée des IDs de sous-effets d'artefact connus (pour le tableau de
/// signification repliable affiché en haut de l'écran).
const ARTIFACT_SUB_IDS: &[i32] = &[
    200, 201, 202, 203, 204, 205, 206, 207, 208, 209, 210, 211, 212, 213, 214, 215, 216, 217,
    218, 219, 220, 221, 222, 223, 224, 225, 226, 227, 300, 301, 302, 303, 304, 310, 311, 312,
    313, 314,
];

/// Liste triée des IDs d'effet principal d'artefact.
const ARTIFACT_MAIN_IDS: &[i32] = &[100, 101, 102];

/// Catégorie d'artefact : attribut (élémentaire) ou type (fonctionnel).
#[derive(Clone, Copy, PartialEq, Eq)]
enum ArtCategory {
    Attribute,
    Type,
}

/// Artefact type/style (`unit_style` dans SWEX) : attaque, défense, PV, support.
pub fn artifact_style_label(style: u8) -> Option<&'static str> {
    match ArtifactStyle::from(style) {
        ArtifactStyle::Attack => Some("Attaque"),
        ArtifactStyle::Defense => Some("Défense"),
        ArtifactStyle::Hp => Some("PV"),
        ArtifactStyle::Support => Some("Support"),
        ArtifactStyle::Other(_) => None,
    }
}

/// Stat principale de l'artefact depuis `main[0]` : 100=PV, 101=ATQ, 102=DÉF.
pub fn artifact_main_stat_id(main: &[i32]) -> u8 {
    match main.first().copied().unwrap_or(0) {
        100 => 1, // PV
        101 => 2, // ATQ
        102 => 3, // DÉF
        _ => 0,
    }
}

pub fn artifact_main_stat_label(main: &[i32]) -> &'static str {
    match artifact_main_stat_id(main) {
        1 => "PV",
        2 => "ATQ",
        3 => "DÉF",
        _ => "?",
    }
}

/// Libellé complet de l'effet principal (ex. « PV +1500 »).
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
    // 0 = tous, 1 = attribut, 2 = type
    let filter_category = RwSignal::new(0u8);
    let filter_element = RwSignal::new(0u8);
    let filter_style = RwSignal::new(0u8);
    // 0 = tous, 1 = PV, 2 = ATQ, 3 = DÉF
    let filter_main = RwSignal::new(0u8);

    view! {
        <section>
            <h2>"Inventaire — artefacts"</h2>
            <details style="margin-bottom:1rem; font-size:0.85rem; color:#555;">
                <summary style="cursor:pointer; font-weight:bold;">
                    "Tableau des significations des IDs d'effets (artefacts)"
                </summary>
                <div style="display:flex; gap:2rem; flex-wrap:wrap; margin-top:0.5rem;">
                    <div>
                        <h3 style="margin:0.25rem 0; font-size:0.9rem;">"Effet principal"</h3>
                        <table style="border-collapse:collapse;">
                            <thead>
                                <tr style="text-align:left; border-bottom:1px solid #ccc;">
                                    <th style="padding-right:1rem;">"ID"</th><th>"Signification"</th>
                                </tr>
                            </thead>
                            <tbody>
                            {ARTIFACT_MAIN_IDS.iter().map(|id| view! {
                                <tr style="border-bottom:1px solid #eee;">
                                    <td><code>{format!("#{}", id)}</code></td>
                                    <td>{artifact_main_effect_label(*id)}</td>
                                </tr>
                            }).collect_view()}
                            </tbody>
                        </table>
                    </div>
                    <div>
                        <h3 style="margin:0.25rem 0; font-size:0.9rem;">"Sous-effets"</h3>
                        <table style="border-collapse:collapse;">
                            <thead>
                                <tr style="text-align:left; border-bottom:1px solid #ccc;">
                                    <th style="padding-right:1rem;">"ID"</th><th>"Signification"</th>
                                </tr>
                            </thead>
                            <tbody>
                            {ARTIFACT_SUB_IDS.iter().map(|id| view! {
                                <tr style="border-bottom:1px solid #eee;">
                                    <td><code>{format!("#{}", id)}</code></td>
                                    <td>{artifact_sub_effect_label(*id)}</td>
                                </tr>
                            }).collect_view()}
                            </tbody>
                        </table>
                    </div>
                </div>
            </details>
            <div style="margin-bottom:1rem; display:flex; gap:1rem; flex-wrap:wrap; align-items:end;">
                <label>"Catégorie "
                    <select on:change=move |ev| {
                        filter_category.set(event_target_value(&ev).parse().unwrap_or(0));
                        filter_element.set(0);
                        filter_style.set(0);
                    }>
                        <option value="0" selected>"Tous"</option>
                        <option value="1">"Attribut (élémentaire)"</option>
                        <option value="2">"Type (fonctionnel)"</option>
                    </select>
                </label>

                // Filtre attribut : visible uniquement si catégorie = attribut
                <label style=move || if filter_category.get() == 1 { "display:inline" } else { "display:none" }>"Attribut "
                    <select on:change=move |ev| { filter_element.set(event_target_value(&ev).parse().unwrap_or(0)); }>
                        <option value="0">"Tous"</option>
                        <option value="1">"Eau"</option>
                        <option value="2">"Feu"</option>
                        <option value="3">"Vent"</option>
                        <option value="4">"Lumière"</option>
                        <option value="5">"Ténèbres"</option>
                    </select>
                </label>

                // Filtre type : visible uniquement si catégorie = type
                <label style=move || if filter_category.get() == 2 { "display:inline" } else { "display:none" }>"Type "
                    <select on:change=move |ev| { filter_style.set(event_target_value(&ev).parse().unwrap_or(0)); }>
                        <option value="0">"Tous"</option>
                        <option value="1">"Attaque"</option>
                        <option value="2">"Défense"</option>
                        <option value="3">"PV"</option>
                        <option value="4">"Support"</option>
                    </select>
                </label>

                <label>"Stat principale "
                    <select on:change=move |ev| { filter_main.set(event_target_value(&ev).parse().unwrap_or(0)); }>
                        <option value="0">"Tous"</option>
                        <option value="2">"ATQ"</option>
                        <option value="3">"DÉF"</option>
                        <option value="1">"PV"</option>
                    </select>
                </label>
            </div>
            {move || {
                let Some(b) = bx.get() else { return view! { <p>"Aucun export chargé."</p> }.into_any() };
                let fc = filter_category.get();
                let fe = filter_element.get();
                let fs = filter_style.get();
                let fm = filter_main.get();
                let arts: Vec<Artifact> = b.artifacts.iter()
                    .filter(|a| {
                        // Catégorie : attribut (element != 0) ou type (style != 0)
                        let cat_ok = match fc {
                            1 => a.element != 0,
                            2 => a.style != 0,
                            _ => true,
                        };
                        let elem_ok = fc != 1 || fe == 0 || a.element == fe;
                        let style_ok = fc != 2 || fs == 0 || a.style == fs;
                        let main_ok = fm == 0 || artifact_main_stat_id(&a.main) == fm;
                        cat_ok && elem_ok && style_ok && main_ok
                    })
                    .cloned()
                    .collect();
                let total = b.artifacts.len();
                view! {
                    <p style="color:#666">{arts.len()} " / " {total} " artefacts"</p>
                    <table style="border-collapse:collapse; width:100%; font-size:0.85rem;">
                        <thead>
                            <tr style="text-align:left; border-bottom:2px solid #ccc;">
                                <th>"ID"</th><th>"Catégorie"</th><th>"Attribut"</th><th>"Type"</th><th>"Stat princ."</th><th>"Niv."</th><th>"Principale"</th><th>"Sous-effets"</th><th>"Équipé sur"</th>
                            </tr>
                        </thead>
                        <tbody>
                        <For
                            each=move || arts.clone()
                            key=|a| a.id
                            children=move |a| {
                                let owner = a.equipped_on.and_then(|uid| b.monster(uid)).map(|m| monster_name(m)).unwrap_or_else(|| "—".into());
                                let subs: Vec<String> = a.subs.iter().map(|s| {
                                    format_artifact_sub(s.first().copied().unwrap_or(0.0) as i32, s.get(1).copied().unwrap_or(0.0))
                                }).collect();
                                let elem = if a.element == 0 { "—".to_string() } else { element_label(Element::from(a.element)).to_string() };
                                let style = artifact_style_label(a.style).unwrap_or("—");
                                let categorie = if a.element != 0 { "Attribut" } else { "Type" };
                                view! {
                                    <tr style="border-bottom:1px solid #eee;">
                                        <td><code style="font-size:0.75rem">{a.id}</code></td>
                                        <td>{categorie}</td>
                                        <td>{elem}</td>
                                        <td>{style}</td>
                                        <td>{artifact_main_stat_label(&a.main)}</td>
                                        <td>"+" {a.level}</td>
                                        <td>{format_artifact_main(&a.main)}</td>
                                        <td>
                                            <ul style="margin:0; padding-left:1rem;">
                                            {subs.iter().map(|s| view! { <li>{s.clone()}</li> }).collect_view()}
                                            </ul>
                                        </td>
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
