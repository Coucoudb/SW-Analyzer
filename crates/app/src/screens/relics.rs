//! Écran Reliques : liste de toutes les reliques du compte (équipées sur des
//! monstres + inventaire), avec leurs effets et les monstres qui les portent.
//! Les doublons (même ID) sont dédupliqués et la colonne « Sur » affiche la
//! liste de tous les monstres concernés (« — » si non équipée).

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

/// Filtre par stat principale de la relique.
/// 0 = toutes, 1 = PV%, 2 = ATQ%, 3 = DEF% (IDs de relique 100/101/102 ou
/// équivalents en pourcentage via [`StatType`]).
#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum MainStatFilter {
    #[default]
    Toutes = 0,
    PvPct = 1,
    AtqPct = 2,
    DefPct = 3,
}

impl MainStatFilter {
    fn from_u8(v: u8) -> Self {
        match v {
            1 => MainStatFilter::PvPct,
            2 => MainStatFilter::AtqPct,
            3 => MainStatFilter::DefPct,
            _ => MainStatFilter::Toutes,
        }
    }

    fn label(self) -> &'static str {
        match self {
            MainStatFilter::Toutes => "Toutes",
            MainStatFilter::PvPct => "PV%",
            MainStatFilter::AtqPct => "ATQ%",
            MainStatFilter::DefPct => "DEF%",
        }
    }

    /// Vrai si l'effet principal de la relique correspond à ce filtre.
    fn matches(self, r: &Relic) -> bool {
        match self {
            MainStatFilter::Toutes => true,
            // ID 100/101/102 = PV%/ATQ%/DEF% en flat-pourcent des reliques,
            // et les IDs de stat en % (2=PV%, 3=ATQ%, 4=DEF% via StatType).
            MainStatFilter::PvPct => matches!(r.main.first(), Some(100) | Some(2)),
            MainStatFilter::AtqPct => matches!(r.main.first(), Some(101) | Some(3)),
            MainStatFilter::DefPct => matches!(r.main.first(), Some(102) | Some(4)),
        }
    }
}

#[component]
pub fn RelicsScreen(state: AppState) -> impl IntoView {
    let bx = state.box_;
    let main_filter = RwSignal::new(0u8);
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

            // Filtre par stat principale
            <div style="margin-bottom:1rem; display:flex; gap:1rem; align-items:end;">
                <label>"Stat principale "
                    <select on:change=move |ev| {
                        main_filter.set(event_target_value(&ev).parse().unwrap_or(0));
                    }>
                        <option value="0" selected>"Toutes"</option>
                        <option value="1">"PV%"</option>
                        <option value="2">"ATQ%"</option>
                        <option value="3">"DEF%"</option>
                    </select>
                </label>
            </div>

            {move || {
                let Some(b) = bx.get() else { return view! { <p>"Aucun export chargé."</p> }.into_any() };
                let f = MainStatFilter::from_u8(main_filter.get());
                // Dedup by relic id, keep first occurrence.
                let mut seen = HashSet::new();
                let relics: Vec<Relic> = b.relics
                    .iter()
                    .filter(|r| seen.insert(r.id))
                    .filter(|r| f.matches(r))
                    .cloned()
                    .collect();
                let total = relics.len();
                let equipped_count = relics.iter().filter(|r| r.equipped_on.is_some()).count();
                // Map relic id -> list of unit_ids that carry it.
                let mut owners: HashMap<u64, Vec<u64>> = HashMap::new();
                for m in &b.monsters {
                    for rid in &m.relic_ids {
                        owners.entry(*rid).or_default().push(m.unit_id);
                    }
                }
                view! {
                    <p style="color:#666">
                        {total} " relique(s) — " {equipped_count} " équipée(s), " {total - equipped_count} " en inventaire"
                        {if f.label() != "Toutes" { format!(" (filtre {})", f.label()) } else { String::new() }}
                    </p>
                    <table style="border-collapse:collapse; width:100%; font-size:0.85rem;">
                        <thead>
                            <tr style="text-align:left; border-bottom:2px solid #ccc;">
                                <th>"ID"</th><th>"Type"</th><th>"Niv."</th><th>"Principale"</th><th>"Secondaire"</th><th>"État"</th><th>"Sur"</th>
                            </tr>
                        </thead>
                        <tbody>
                        <For
                            each=move || relics.clone()
                            key=|r| r.id
                            children=move |r| {
                                let unit_ids = owners.get(&r.id).cloned().unwrap_or_default();
                                let (state_label, state_color) = if r.equipped_on.is_some() || !unit_ids.is_empty() {
                                    ("Équipée", "#0a7d2c")
                                } else {
                                    ("Inventaire", "#b06000")
                                };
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
                                        <td style=format!("color:{}; font-weight:bold;", state_color)>{state_label}</td>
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
