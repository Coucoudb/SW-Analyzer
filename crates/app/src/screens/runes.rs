//! Écran Runes : inventaire complet des runes, filtrable par slot, par set,
//! par statut (libre / équipée) et triable par colonne d'efficacité.

use leptos::prelude::*;
use mechanics::compute_rune_efficiency;
use model::Rune;

use super::helpers::{effect_label, monster_name, set_label};
use crate::state::AppState;

/// Colonnes triables du tableau (les cinq colonnes d'efficacité).
#[derive(Clone, Copy, PartialEq, Eq)]
enum SortColumn {
    Efficiency,
    WithoutGrinds,
    HeroicMax,
    LegendaryMax,
    FixedStatsHalf,
}

fn efficiency_label(value: Option<f64>) -> String {
    value
        .map(|value| format!("{value:.1} %").replace('.', ","))
        .unwrap_or_else(|| "—".into())
}

/// Trie `runes` selon la colonne et la direction demandées. Les runes sans
/// valeur (`None`, ex. étoiles non supportées) sont placées en fin de liste
/// quel que soit le sens du tri.
fn sort_runes(runes: &mut Vec<Rune>, column: SortColumn, ascending: bool) {
    let key = |r: &Rune| -> Option<f64> {
        let e = compute_rune_efficiency(r);
        match column {
            SortColumn::Efficiency => e.current,
            SortColumn::WithoutGrinds => e.without_grinds,
            SortColumn::HeroicMax => e.heroic_max,
            SortColumn::LegendaryMax => e.legendary_max,
            SortColumn::FixedStatsHalf => e.fixed_stats_half,
        }
    };
    runes.sort_by(|a, b| {
        let ka = key(a);
        let kb = key(b);
        // None toujours en dernier.
        let ord = match (ka, kb) {
            (Some(x), Some(y)) => x.partial_cmp(&y).unwrap_or(std::cmp::Ordering::Equal),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => std::cmp::Ordering::Equal,
        };
        if ascending { ord } else { ord.reverse() }
    });
}

#[component]
pub fn RunesScreen(state: AppState) -> impl IntoView {
    let bx = state.box_;
    let filter_slot = RwSignal::new(0u8);
    let filter_set = RwSignal::new(0u8);
    let only_free = RwSignal::new(false);
    // Tri courant : aucune colonne sélectionnée par défaut (ordre d'origine).
    let sort_column = RwSignal::new(None::<SortColumn>);
    let sort_ascending = RwSignal::new(true);

    // Bascule le tri sur `col` : si c'est déjà la colonne active, inverse le
    // sens ; sinon active la colonne en ordre croissant.
    let toggle_sort = move |col: SortColumn| {
        if sort_column.get() == Some(col) {
            sort_ascending.update(|a| *a = !*a);
        } else {
            sort_column.set(Some(col));
            sort_ascending.set(true);
        }
    };

    // Flèche indicatrice affichée dans l'en-tête de la colonne active.
    let sort_arrow = move |col: SortColumn| -> &'static str {
        if sort_column.get() == Some(col) {
            if sort_ascending.get() { " ▲" } else { " ▼" }
        } else {
            ""
        }
    };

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
                let mut runes: Vec<Rune> = b.runes.iter()
                    .filter(|r| (fs == 0 || r.slot == fs)
                        && (fset == 0 || u8::from(r.set) == fset)
                        && (!free || r.equipped_on.is_none()))
                    .cloned()
                    .collect();
                if let Some(col) = sort_column.get() {
                    sort_runes(&mut runes, col, sort_ascending.get());
                }
                let total = b.runes.len();
                view! {
                    <p style="color:#666">{runes.len()} " / " {total} " runes"</p>
                    <p style="color:#666; font-size:0.8rem;">
                        "* Max héroïque/légendaire sans gemmes (non identifiées dans l’export SWEX). "
                        "« — » indique un maximum absent des tables du PDF. "
                        "Cliquez sur une colonne d’efficacité pour trier (▲ croissant, ▼ décroissant)."
                    </p>
                    <table style="border-collapse:collapse; width:100%; font-size:0.85rem;">
                        <thead>
                            <tr style="text-align:left; border-bottom:2px solid #ccc;">
                                <th>"ID"</th><th>"Slot"</th><th>"Set"</th><th>"★/niv."</th>
                                <th>"Principale"</th><th>"Sous-stats"</th>
                                <th style="cursor:pointer; user-select:none; white-space:nowrap;"
                                    on:click=move |_| toggle_sort(SortColumn::Efficiency)>
                                    "Eff." {sort_arrow(SortColumn::Efficiency)}
                                </th>
                                <th style="cursor:pointer; user-select:none; white-space:nowrap;"
                                    on:click=move |_| toggle_sort(SortColumn::WithoutGrinds)>
                                    "Sans meules" {sort_arrow(SortColumn::WithoutGrinds)}
                                </th>
                                <th style="cursor:pointer; user-select:none; white-space:nowrap;"
                                    on:click=move |_| toggle_sort(SortColumn::HeroicMax)>
                                    "Max héroïque*" {sort_arrow(SortColumn::HeroicMax)}
                                </th>
                                <th style="cursor:pointer; user-select:none; white-space:nowrap;"
                                    on:click=move |_| toggle_sort(SortColumn::LegendaryMax)>
                                    "Max légendaire*" {sort_arrow(SortColumn::LegendaryMax)}
                                </th>
                                <th style="cursor:pointer; user-select:none; white-space:nowrap;"
                                    on:click=move |_| toggle_sort(SortColumn::FixedStatsHalf)>
                                    "Fixes ÷2" {sort_arrow(SortColumn::FixedStatsHalf)}
                                </th>
                                <th>"Équipée sur"</th>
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
