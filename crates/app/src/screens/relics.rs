//! Écran Reliques : liste des reliques du joueur avec leurs effets et les
//! monstres qui les portent. Les doublons (même ID) sont dédupliqués et la
//! colonne « Sur » affiche la liste de tous les monstres concernés.

use leptos::prelude::*;
use model::Relic;
use std::collections::{HashMap, HashSet};

use super::helpers::monster_name;
use crate::state::AppState;

#[component]
pub fn RelicsScreen(state: AppState) -> impl IntoView {
    let bx = state.box_;
    view! {
        <section>
            <h2>"Reliques"</h2>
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
                                let main = format!("#{} = {}", r.main.first().copied().unwrap_or(0), r.main.get(1).copied().unwrap_or(0));
                                let sub = format!("#{} = {}", r.sub.first().copied().unwrap_or(0), r.sub.get(1).copied().unwrap_or(0));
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
