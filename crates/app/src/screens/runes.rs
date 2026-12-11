//! Écran Runes : inventaire complet des runes, filtrable par slot, par set
//! et par statut (libre / équipée).

use leptos::prelude::*;
use mechanics::compute_rune_efficiency;
use model::Rune;

use super::helpers::{effect_label, monster_name, set_label};
use crate::state::AppState;

fn efficiency_label(value: Option<f64>) -> String {
    value
        .map(|value| format!("{value:.1} %").replace('.', ","))
        .unwrap_or_else(|| "—".into())
}

#[component]
pub fn RunesScreen(state: AppState) -> impl IntoView {
    let bx = state.box_;
    let filter_slot = RwSignal::new(0u8);
    let filter_set = RwSignal::new(0u8);
    let only_free = RwSignal::new(false);

    view! {
        <section>
            <h2>"Inventaire — runes"</h2>
            <div style="display:flex; gap:1rem; flex-wrap:wrap; margin-bottom:1rem; align-items:end;">
                <label>"Slot "
                    <select on:change=move |ev| { filter_slot.set(event_target_value(&ev).parse().unwrap_or(0)); }>
                        <option value="0">"Tous"</option>
                        <option value="1">"1"</option>
                        <option value="2">"2"</option>
                        <option value="3">"3"</option>
                        <option value="4">"4"</option>
                        <option value="5">"5"</option>
                        <option value="6">"6"</option>
                    </select>
                </label>
                <label>"Set "
                    <select on:change=move |ev| { filter_set.set(event_target_value(&ev).parse().unwrap_or(0)); }>
                        <option value="0">"Tous"</option>
                        <option value="1">"Énergie"</option>
                        <option value="2">"Gardien"</option>
                        <option value="3">"Rapide"</option>
                        <option value="4">"Lame"</option>
                        <option value="5">"Rage"</option>
                        <option value="6">"Tous"</option>
                        <option value="7">"Tous"</option>
                        <option value="8">"Fatal"</option>
                        <option value="9">"Tous"</option>
                        <option value="10">"Désespoir"</option>
                        <option value="11">"Vampire"</option>
                        <option value="12">"Tous"</option>
                        <option value="13">"Violent"</option>
                        <option value="14">"Tous"</option>
                        <option value="15">"Volonté"</option>
                    </select>
                </label>
                <label>
                    <input type="checkbox" on:change=move |ev| {
                        only_free.set(event_target_checked(&ev));
                    }/>
                    " libres uniquement"
                </label>
            </div>
            {move || {
                let Some(b) = bx.get() else { return view! { <p>"Aucun export chargé."</p> }.into_any() };
                let fs = filter_slot.get();
                let fset = filter_set.get();
                let free = only_free.get();
                let runes: Vec<Rune> = b.runes.iter()
                    .filter(|r| (fs == 0 || r.slot == fs)
                        && (fset == 0 || u8::from(r.set) == fset)
                        && (!free || r.equipped_on.is_none()))
                    .cloned()
                    .collect();
                let total = b.runes.len();
                view! {
                    <p style="color:#666">{runes.len()} " / " {total} " runes"</p>
                    <p style="color:#666; font-size:0.8rem;">
                        "* Max héroïque/légendaire sans gemmes (non identifiées dans l’export SWEX). "
                        "« — » indique un maximum absent des tables du PDF."
                    </p>
                    <table style="border-collapse:collapse; width:100%; font-size:0.85rem;">
                        <thead>
                            <tr style="text-align:left; border-bottom:2px solid #ccc;">
                                <th>"ID"</th><th>"Slot"</th><th>"Set"</th><th>"★/niv."</th>
                                <th>"Principale"</th><th>"Sous-stats"</th>
                                <th>"Eff."</th><th>"Sans meules"</th>
                                <th>"Max héroïque*"</th><th>"Max légendaire*"</th>
                                <th>"Fixes ÷2"</th><th>"Équipée sur"</th>
                            </tr>
                        </thead>
                        <tbody>
                        <For
                            each=move || runes.clone()
                            key=|r| r.id
                            children=move |r| {
                                let owner = r.equipped_on.and_then(|uid| b.monster(uid)).map(|m| monster_name(m)).unwrap_or_else(|| "—".into());
                                let subs: Vec<String> = r.subs.iter().map(|s| effect_label(s.typ, s.value)).collect();
                                let efficiency = compute_rune_efficiency(&r);
                                view! {
                                    <tr style="border-bottom:1px solid #eee;">
                                        <td><code style="font-size:0.75rem">{r.id}</code></td>
                                        <td>{r.slot}</td>
                                        <td>{set_label(r.set)}</td>
                                        <td>{r.stars} "★ +" {r.level}</td>
                                        <td>{effect_label(r.main.typ, r.main.value)}</td>
                                        <td>{subs.join(", ")}</td>
                                        <td>{efficiency_label(efficiency.current)}</td>
                                        <td>{efficiency_label(efficiency.without_grinds)}</td>
                                        <td>{efficiency_label(efficiency.heroic_max)}</td>
                                        <td>{efficiency_label(efficiency.legendary_max)}</td>
                                        <td>{efficiency_label(efficiency.fixed_stats_half)}</td>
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
