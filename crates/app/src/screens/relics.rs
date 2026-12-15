//! Écran Reliques : liste de toutes les reliques du compte (équipées sur des
//! monstres + inventaire via la clé racine `relics`), avec leurs effets et les
//! monstres qui les portent. Les doublons (même ID) sont dédupliqués et la
//! colonne « Sur » affiche la liste de tous les monstres concernés (« — » si non équipée).

use leptos::prelude::*;
use model::Relic;
use std::collections::{HashMap, HashSet};

use super::effects::{
    format_relic_main, format_relic_sub, relic_main_effect_label, relic_sub_effect_label,
    relic_type_label,
};
use super::helpers::monster_name;
use crate::state::AppState;

/// Liste triée des IDs d'effet principal de relique (100/101/102 = PV%/ATQ%/DEF%).
const RELIC_MAIN_IDS: &[i32] = &[100, 101, 102];

/// Liste triée des IDs de sous-effets de relique (1-15).
const RELIC_SUB_IDS: &[i32] = &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];

/// Types de relique « classiques » connus (1-6), affichés dans le tableau de
/// signification. Le filtre de l'inventaire, lui, est construit dynamiquement
/// à partir des types réellement présents dans les données.
const RELIC_TYPE_IDS: &[u8] = &[1, 2, 3, 4, 5, 6];

/// Filtre par stat principale de la relique.
/// 0 = toutes, 1 = PV%, 2 = ATQ%, 3 = DEF% (IDs de relique 100/101/102).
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
            MainStatFilter::PvPct => matches!(r.main.first(), Some(100)),
            MainStatFilter::AtqPct => matches!(r.main.first(), Some(101)),
            MainStatFilter::DefPct => matches!(r.main.first(), Some(102)),
        }
    }
}

/// Filtre par type de relique. La valeur 0 = « Tous » ; sinon c'est la
/// valeur brute de `kind`/`type` dans le JSON SWEX (peut dépasser 6).
#[derive(Clone, Copy, PartialEq, Eq, Default)]
struct TypeFilter(u8);

impl TypeFilter {
    fn from_u8(v: u8) -> Self {
        TypeFilter(v)
    }

    fn label(self) -> String {
        if self.0 == 0 {
            "Tous".to_string()
        } else {
            relic_type_label(self.0)
        }
    }

    fn matches(self, r: &Relic) -> bool {
        self.0 == 0 || r.kind == self.0
    }
}

#[component]
pub fn RelicsScreen(state: AppState) -> impl IntoView {
    let bx = state.box_;
    let main_filter = RwSignal::new(0u8);
    let type_filter = RwSignal::new(0u8);
    view! {
        <section>
            <h2>"Reliques"</h2>
            <details style="margin-bottom:1rem; font-size:0.85rem; color:#555;">
                <summary style="cursor:pointer; font-weight:bold;">
                    "Tableau des significations des IDs d'effets (reliques)"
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
                            {RELIC_MAIN_IDS.iter().map(|id| view! {
                                <tr style="border-bottom:1px solid #eee;">
                                    <td><code>{format!("#{}", id)}</code></td>
                                    <td>{relic_main_effect_label(*id)}</td>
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
                            {RELIC_SUB_IDS.iter().map(|id| view! {
                                <tr style="border-bottom:1px solid #eee;">
                                    <td><code>{format!("#{}", id)}</code></td>
                                    <td>{relic_sub_effect_label(*id)}</td>
                                </tr>
                            }).collect_view()}
                            </tbody>
                        </table>
                    </div>
                    <div>
                        <h3 style="margin:0.25rem 0; font-size:0.9rem;">"Types de relique"</h3>
                        <table style="border-collapse:collapse;">
                            <thead>
                                <tr style="text-align:left; border-bottom:1px solid #ccc;">
                                    <th style="padding-right:1rem;">"ID"</th><th>"Type"</th>
                                </tr>
                            </thead>
                            <tbody>
                            {RELIC_TYPE_IDS.iter().map(|id| view! {
                                <tr style="border-bottom:1px solid #eee;">
                                    <td><code>{*id}</code></td>
                                    <td>{relic_type_label(*id)}</td>
                                </tr>
                            }).collect_view()}
                            </tbody>
                        </table>
                    </div>
                </div>
            </details>

            // Filtres par type et stat principale
            <div style="margin-bottom:1rem; display:flex; gap:1rem; align-items:end;">
                <label>"Type "
                    <select on:change=move |ev| {
                        type_filter.set(event_target_value(&ev).parse().unwrap_or(0));
                    }>
                        <option value="0" selected>"Tous"</option>
                        {move || {
                            let Some(b) = bx.get() else {
                                return view! {}.into_any();
                            };
                            // Types réellement présents parmi toutes les reliques
                            // (inventaire + équipées), triés et dédupliqués par ID.
                            let mut seen_ids = HashSet::new();
                            let mut types: Vec<u8> = b.relics.iter()
                                .filter(|r| seen_ids.insert(r.id))
                                .map(|r| r.kind)
                                .collect();
                            types.sort_unstable();
                            types.dedup();
                            types.iter().map(|id| view! {
                                <option value=id.to_string()>{relic_type_label(*id)}</option>
                            }).collect_view().into_any()
                        }}
                    </select>
                </label>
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
                let tf = TypeFilter::from_u8(type_filter.get());
                // Toutes les reliques (inventaire `relics` racine + équipées dans
                // `unit_list[].relics[]`), dédupliquées par ID de relique :
                // on garde la première occurrence trouvée.
                let mut seen = HashSet::new();
                let relics: Vec<Relic> = b.relics
                    .iter()
                    .filter(|r| seen.insert(r.id))
                    .filter(|r| f.matches(r))
                    .filter(|r| tf.matches(r))
                    .cloned()
                    .collect();
                let total = relics.len();
                // Map relic id -> list of unit_ids that carry it (pour la colonne « Sur »).
                let mut owners: HashMap<u64, Vec<u64>> = HashMap::new();
                for m in &b.monsters {
                    for rid in &m.relic_ids {
                        owners.entry(*rid).or_default().push(m.unit_id);
                    }
                }
                view! {
                    <p style="color:#666">
                        {total} " relique(s) au total (IDs distincts)"
                        {if tf.label() != "Tous" { format!(" — type {}", tf.label()) } else { String::new() }}
                        {if f.label() != "Toutes" { format!(" — stat {}", f.label()) } else { String::new() }}
                    </p>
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
                                    "—".to_string()
                                } else {
                                    unit_ids
                                        .iter()
                                        .filter_map(|uid| b.monster(*uid).map(|m| monster_name(m)))
                                        .collect::<Vec<_>>()
                                        .join(", ")
                                };
                                let main = format_relic_main(&r.main);
                                let sub = format_relic_sub(&r.sub);
                                let type_lbl = relic_type_label(r.kind);
                                view! {
                                    <tr style="border-bottom:1px solid #eee;">
                                        <td><code style="font-size:0.75rem">{r.id}</code></td>
                                        <td>{type_lbl}</td>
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
