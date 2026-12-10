//! Écran Reliques : liste des reliques du joueur avec leurs effets et les
//! monstres qui les portent. Les doublons (même ID) sont dédupliqués et la
//! colonne « Sur » affiche la liste de tous les monstres concernés.

use leptos::prelude::*;
use model::Relic;
use std::collections::{HashMap, HashSet};

use super::effects::{format_relic_effect, relic_effect_label};
use super::helpers::monster_name;
use crate::state::AppState;

/// Liste triée des IDs d'effets de relique connus (pour le tableau de
/// signification repliable affiché en haut de l'écran).
const RELIC_EFFECT_IDS: &[i32] = &[
    1, 2, 3, 4, 5, 6, 8, 9, 10, 11, 12, 300, 301, 302, 303, 310, 311, 320, 321, 330, 331, 332,
];

#[component]
pub fn RelicsScreen(state: AppState) -> impl IntoView {
    let bx = state.box_;
    view! {
        <section>
            <h2>"Reliques"</h2>
            <details style="margin-bottom:1rem; font-size:0.85rem; color:#555;">
                <summary style="cursor:pointer; font-weight:bold;">
                    "Tableau des significations des IDs d'effets (reliques)"
                </summary>
                <table style="border-collapse:collapse; margin-top:0.5rem;">
                    <thead>
                        <tr style="text-align:left; border-bottom:1px solid #ccc;">
                            <th style="padding-right:1rem;">"ID"</th><th>"Signification"</th>
                        </tr>
                    </thead>
                    <tbody>
                    {RELIC_EFFECT_IDS.iter().map(|id| view! {
                        <tr style="border-bottom:1px solid #eee;">
                            <td><code>{format!("#{}", id)}</code></td>
                            <td>{relic_effect_label(*id)}</td>
                        </tr>
                    }).collect_view()}
                    </tbody>
                </table>
            </details>
            {move || {
                let Some(b) = bx.get() else { return view! { <p>"Aucun export chargé."</p> }.into_any() };
                // Dedup by relic id, keep first occurrence.
                let mut seen = HashSet::new();
                let relics: Vec<Relic> = b.relics
                    .iter()
                    .filter(|r| seen.insert(r.id))
                    .cloned()
                    .collect();
                let total = relics.len();
                // Map relic id -> list of unit_ids that carry it.
                let mut owners: HashMap<u64, Vec<u64>> = HashMap::new();
                for m in &b.monsters {
                    for rid in &m.relic_ids {
                        owners.entry(*rid).or_default().push(m.unit_id);
                    }
                }
                view! {
                    <p style="color:#666">{total} " reliques"</p>
                    <table style="border-collapse:collapse; width:100%; font-size:0.85rem;">
                        <thead>
                            <tr style="text-align:left; border-bottom:2px solid #ccc;">
                                <th>"ID"</th><th>"Type"</th><th>"Niv."</th><th>"Principale"</th><th>"Secondaire"</th><th>"Sur"</th>
                            </tr>
                        </thead>
                        <tbody>
                        <For
                            each=move || relics.clone()
                            key=|r| r.id
                            children=move |r| {
                                let unit_ids = owners.get(&r.id).cloned().unwrap_or_default();
                                let owners_str = if unit_ids.is_empty() {
                                    // Fallback to equipped_on if no monster references it.
                                    r.equipped_on
                                        .and_then(|uid| b.monster(uid))
                                        .map(|m| monster_name(m))
                                        .unwrap_or_else(|| "—".into())
                                } else {
                                    unit_ids
                                        .iter()
                                        .filter_map(|uid| b.monster(*uid).map(|m| monster_name(m)))
                                        .collect::<Vec<_>>()
                                        .join(", ")
                                };
                                let main = format_relic_effect(&r.main);
                                let sub = format_relic_effect(&r.sub);
                                view! {
                                    <tr style="border-bottom:1px solid #eee;">
                                        <td><code style="font-size:0.75rem">{r.id}</code></td>
                                        <td>{r.kind}</td>
                                        <td>"+" {r.level}</td>
                                        <td>{main}</td>
                                        <td>{sub}</td>
                                        <td>{owners_str}</td>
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
