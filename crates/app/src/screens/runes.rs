//! Écran Runes : deux onglets — « Inventaire » (tableau complet filtrable et
//! triable par colonne d'efficacité) et « Analyse » (courbes d'efficience
//! triées par ordre décroissant : actuelle, max héroïque, max légendaire).

use leptos::prelude::*;
use mechanics::{RuneEfficiency, compute_rune_efficiency};
use model::Rune;
use wasm_bindgen::JsCast;

use super::helpers::{InventoryTab, effect_label, grind_legend, inventory_tab_bar, monster_name, set_label, sub_effect_view};
use mechanics::{best_sub_to_gem, gem_max_gain, gem_stat_gain};
use super::helpers::GemMarker;
use crate::state::AppState;

/// Colonnes triables du tableau (les quatre colonnes d'efficacité).
#[derive(Clone, Copy, PartialEq, Eq)]
enum SortColumn {
    Efficiency,
    HeroicMax,
    LegendaryMax,
    LegendaryMaxWithGems,
}

/// Onglets de l'écran Runes (alias du type partagé Inventaire / Analyse).
type RunesTab = InventoryTab;

/// Filtre par stat principale de la rune (IDs `StatType` de SWEX).
/// 0 = toutes, sinon c'est la valeur brute de `main.typ`.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum MainStatFilter {
    #[default]
    Toutes = 0,
    HpFlat = 1,
    HpPct = 2,
    AtkFlat = 3,
    AtkPct = 4,
    DefFlat = 5,
    DefPct = 6,
    Spd = 8,
    CritRate = 9,
    CritDmg = 10,
    Resist = 11,
    Accuracy = 12,
}

impl MainStatFilter {
    fn from_u8(v: u8) -> Self {
        match v {
            1 => MainStatFilter::HpFlat,
            2 => MainStatFilter::HpPct,
            3 => MainStatFilter::AtkFlat,
            4 => MainStatFilter::AtkPct,
            5 => MainStatFilter::DefFlat,
            6 => MainStatFilter::DefPct,
            8 => MainStatFilter::Spd,
            9 => MainStatFilter::CritRate,
            10 => MainStatFilter::CritDmg,
            11 => MainStatFilter::Resist,
            12 => MainStatFilter::Accuracy,
            _ => MainStatFilter::Toutes,
        }
    }

    fn label(self) -> &'static str {
        match self {
            MainStatFilter::Toutes => "Toutes",
            MainStatFilter::HpFlat => "PV",
            MainStatFilter::HpPct => "PV%",
            MainStatFilter::AtkFlat => "ATQ",
            MainStatFilter::AtkPct => "ATQ%",
            MainStatFilter::DefFlat => "DEF",
            MainStatFilter::DefPct => "DEF%",
            MainStatFilter::Spd => "VIT",
            MainStatFilter::CritRate => "TC",
            MainStatFilter::CritDmg => "DC",
            MainStatFilter::Resist => "RES",
            MainStatFilter::Accuracy => "ACC",
        }
    }

    /// Toutes les valeurs de filtre disponibles (pour le `<select>`).
    fn all() -> &'static [MainStatFilter] {
        &[
            MainStatFilter::Toutes,
            MainStatFilter::HpFlat,
            MainStatFilter::HpPct,
            MainStatFilter::AtkFlat,
            MainStatFilter::AtkPct,
            MainStatFilter::DefFlat,
            MainStatFilter::DefPct,
            MainStatFilter::Spd,
            MainStatFilter::CritRate,
            MainStatFilter::CritDmg,
            MainStatFilter::Resist,
            MainStatFilter::Accuracy,
        ]
    }

    /// Vrai si la stat principale de la rune correspond à ce filtre.
    fn matches(self, r: &Rune) -> bool {
        self == MainStatFilter::Toutes || r.main.typ == self as u8
    }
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
            SortColumn::HeroicMax => e.heroic_max,
            SortColumn::LegendaryMax => e.legendary_max,
            SortColumn::LegendaryMaxWithGems => e.legendary_max_with_gems,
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

/// Applique les filtres communs (slot / set / stat principale / libres) à
/// l'inventaire brut.
fn filtered_runes(
    b: &model::PlayerBox,
    slot: u8,
    set: u8,
    main_stat: MainStatFilter,
    only_free: bool,
) -> Vec<Rune> {
    b.runes
        .iter()
        .filter(|r| {
            (slot == 0 || r.slot == slot)
                && (set == 0 || u8::from(r.set) == set)
                && main_stat.matches(r)
                && (!only_free || r.equipped_on.is_none())
        })
        .cloned()
        .collect()
}

// ---------------------------------------------------------------------------
// Graphique d'analyse (SVG pur, aucune dépendance externe)
// ---------------------------------------------------------------------------

const CHART_W: f64 = 800.0;
const CHART_H: f64 = 400.0;
const MARGIN_L: f64 = 60.0;
const MARGIN_R: f64 = 20.0;
const MARGIN_T: f64 = 20.0;
const MARGIN_B: f64 = 44.0;

/// Convertit un point (x = rang, y = efficience %) en coordonnées SVG.
fn to_px(x: f64, y: f64, x_max: f64, y_min: f64, y_max: f64) -> (f64, f64) {
    let px = MARGIN_L + (x / x_max) * (CHART_W - MARGIN_L - MARGIN_R);
    let py = CHART_H - MARGIN_B
        - ((y - y_min) / (y_max - y_min)) * (CHART_H - MARGIN_T - MARGIN_B);
    (px, py)
}

/// Série de points pour une `<polyline>` : `"x1,y1 x2,y2 ..."`.
fn polyline_points(points: &[(f64, f64)], x_max: f64, y_min: f64, y_max: f64) -> String {
    points
        .iter()
        .map(|&(x, y)| {
            let (px, py) = to_px(x, y, x_max, y_min, y_max);
            format!("{px:.1},{py:.1}")
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Extrait les points (rang 1-based, valeur) d'une courbe, en ignorant les
/// runes dont la valeur est `None`.
fn chart_points(entries: &[RuneEfficiency], pick: fn(&RuneEfficiency) -> Option<f64>) -> Vec<(f64, f64)> {
    entries
        .iter()
        .enumerate()
        .filter_map(|(i, e)| pick(e).map(|v| (i as f64 + 1.0, v)))
        .collect()
}

/// Limite du nombre de runes affichées sur le graphique (filtre « Top N »).
#[derive(Clone, Copy, PartialEq, Eq)]
enum TopN {
    Top200,
    Top400,
    Top1000,
    All,
}

impl TopN {
    fn limit(self, n: usize) -> usize {
        match self {
            TopN::Top200 => n.min(200),
            TopN::Top400 => n.min(400),
            TopN::Top1000 => n.min(1000),
            TopN::All => n,
        }
    }

    fn label(self) -> &'static str {
        match self {
            TopN::Top200 => "Top 200",
            TopN::Top400 => "Top 400",
            TopN::Top1000 => "Top 1000",
            TopN::All => "Toutes",
        }
    }

    fn all() -> &'static [TopN] {
        &[TopN::Top200, TopN::Top400, TopN::Top1000, TopN::All]
    }
}

/// Courbe d'efficience de l'inventaire : x = nombre de runes (rang trié par
/// efficience décroissante), y = efficience en %. Trois séries : actuelle
/// (bleu), max héroïque (violet), max légendaire (orange).
/// Le survol de la souris affiche le point exact (rang + trois valeurs).
#[component]
fn EfficiencyChart(
    /// Runes triées par efficience actuelle décroissante.
    entries: Vec<RuneEfficiency>,
) -> impl IntoView {
    let hover = RwSignal::new(None::<usize>);
    let n_entries = entries.len();
    let entries = RwSignal::new(entries);

    let current = chart_points(&entries.get(), |e| e.current);
    let heroic = chart_points(&entries.get(), |e| e.heroic_max);
    let legendary = chart_points(&entries.get(), |e| e.legendary_max);

    let x_max = n_entries.max(1) as f64;
    let max_val = current
        .iter()
        .chain(&heroic)
        .chain(&legendary)
        .map(|&(_, v)| v)
        .fold(0.0_f64, f64::max);
    let y_min = 0.0;
    // Borne haute arrondie à la dizaine supérieure (au moins 100 %).
    let y_max = (max_val.max(100.0) / 10.0).ceil() * 10.0;

    let p_current = polyline_points(&current, x_max, y_min, y_max);
    let p_heroic = polyline_points(&heroic, x_max, y_min, y_max);
    let p_legendary = polyline_points(&legendary, x_max, y_min, y_max);

    // Graduations de l'axe Y (5 ticks) et de l'axe X.
    let y_ticks: Vec<(f64, String, f64)> = (0..=4)
        .map(|i| {
            let v = y_min + (y_max - y_min) * (i as f64 / 4.0);
            let (_, py) = to_px(0.0, v, x_max, y_min, y_max);
            (py, format!("{v:.0}").replace('.', ","), v)
        })
        .collect();
    let x_ticks: Vec<(f64, String)> = {
        let n = n_entries as f64;
        let step = if n <= 10.0 { 1.0 } else { (n / 10.0).ceil() };
        let mut v = step;
        let mut out = Vec::new();
        while v <= n {
            let (px, _) = to_px(v, y_min, x_max, y_min, y_max);
            out.push((px, format!("{v:.0}")));
            v += step;
        }
        out.push((to_px(n, y_min, x_max, y_min, y_max).0, format!("{n:.0}")));
        out
    };

    // Conversion souris → rang le plus proche : on récupère le viewBox du SVG
    // via getBoundingClientRect pour passer des pixels écran aux coordonnées SVG.
    let on_mouse_move = move |ev: web_sys::MouseEvent| {
        let Some(target) = ev.current_target() else { return };
        let Some(svg) = target.dyn_ref::<web_sys::SvgElement>() else { return };
        let rect = svg.get_bounding_client_rect();
        if rect.width() <= 0.0 {
            return;
        }
        let x_ratio = (ev.client_x() as f64 - rect.left()) / rect.width();
        let x_svg = x_ratio * CHART_W;
        let x_data = ((x_svg - MARGIN_L) / (CHART_W - MARGIN_L - MARGIN_R)) * x_max;
        let rank = (x_data.round() as i64).clamp(1, n_entries as i64) as usize;
        hover.set(Some(rank));
    };

    view! {
        <div>
            <svg viewBox=format!("0 0 {CHART_W} {CHART_H}")
                 style="width:100%; max-width:900px; height:auto; border:1px solid #ddd; border-radius:6px; background:#fff; cursor:crosshair;"
                 on:mousemove=on_mouse_move
                 on:mouseleave=move |_| hover.set(None)>
                // Axes
                <line x1=MARGIN_L y1={CHART_H - MARGIN_B} x2={CHART_W - MARGIN_R} y2={CHART_H - MARGIN_B}
                      stroke="#999" stroke-width="1"/>
                <line x1=MARGIN_L y1={MARGIN_T} x2=MARGIN_L y2={CHART_H - MARGIN_B}
                      stroke="#999" stroke-width="1"/>
                // Graduations Y
                {y_ticks.iter().map(|(py, label, _v)| {
                    view! {
                        <g>
                            <line x1={MARGIN_L - 4.0} y1=*py x2=MARGIN_L y2=*py stroke="#999" stroke-width="1"/>
                            <line x1=MARGIN_L y1=*py x2={CHART_W - MARGIN_R} y2=*py stroke="#eee" stroke-width="1"/>
                            <text x={MARGIN_L - 8.0} y={*py + 4.0} text-anchor="end" font-size="11" fill="#666">{label.clone()}</text>
                        </g>
                    }
                }).collect_view()}
                // Graduations X
                {x_ticks.iter().map(|(px, label)| view! {
                    <g>
                        <line x1=*px y1={CHART_H - MARGIN_B} x2=*px y2={CHART_H - MARGIN_B + 4.0} stroke="#999" stroke-width="1"/>
                        <text x=*px y={CHART_H - MARGIN_B + 18.0} text-anchor="middle" font-size="11" fill="#666">{label.clone()}</text>
                    </g>
                }).collect_view()}
                // Titres d'axes
                <text x={(CHART_W + MARGIN_L - MARGIN_R) / 2.0} y={CHART_H - 6.0} text-anchor="middle" font-size="12" fill="#444">
                    "Nombre de runes"
                </text>
                <text x="16" y={(CHART_H - MARGIN_B + MARGIN_T) / 2.0} text-anchor="middle" font-size="12" fill="#444"
                      transform=format!("rotate(-90 16 {})", (CHART_H - MARGIN_B + MARGIN_T) / 2.0)>
                    "Efficience (%)"
                </text>
                // Courbes : bleu = actuelle, violet = max héroïque, orange = max légendaire
                <polyline points=p_legendary fill="none" stroke="#ed8b16" stroke-width="2"/>
                <polyline points=p_heroic fill="none" stroke="#805ad5" stroke-width="2"/>
                <polyline points=p_current fill="none" stroke="#2b6cb0" stroke-width="2.5"/>
                // Zone de survol + marqueurs du point survolé
                {move || {
                    let Some(rank) = hover.get() else { return None };
                    let e = entries.get()[rank - 1];
                    let x = rank as f64;
                    let (px, _) = to_px(x, y_min, x_max, y_min, y_max);
                    let marker = |v: Option<f64>, color: &'static str| -> AnyView {
                        v.map(|val| {
                            let (_, py) = to_px(x, val, x_max, y_min, y_max);
                            view! { <circle cx=px cy=py r="4.5" fill=color stroke="#fff" stroke-width="1.5"/> }.into_any()
                        }).unwrap_or_else(|| view! {}.into_any())
                    };
                    Some(view! {
                        <g>
                            <line x1=px y1={MARGIN_T} x2=px y2={CHART_H - MARGIN_B} stroke="#bbb" stroke-width="1" stroke-dasharray="4 3"/>
                            {marker(e.legendary_max, "#ed8b16")}
                            {marker(e.heroic_max, "#805ad5")}
                            {marker(e.current, "#2b6cb0")}
                        </g>
                    }.into_any())
                }}
            </svg>
            // Infobulle de survol : rang + les trois efficiences du point exact
            {move || {
                hover.get().map(|rank| {
                    let e = entries.get()[rank - 1];
                    view! {
                        <div style="margin-top:0.5rem; font-size:0.85rem; background:#f7fafc; border:1px solid #e2e8f0; border-radius:6px; padding:0.4rem 0.7rem; display:inline-block;">
                            <strong>"Rune n°" {rank}</strong>
                            <span style="margin-left:1rem; color:#2b6cb0;">"Actuelle : " {efficiency_label(e.current)}</span>
                            <span style="margin-left:1rem; color:#805ad5;">"Max héroïque : " {efficiency_label(e.heroic_max)}</span>
                            <span style="margin-left:1rem; color:#ed8b16;">"Max légendaire : " {efficiency_label(e.legendary_max)}</span>
                        </div>
                    }.into_any()
                })
            }}
            <div style="display:flex; gap:1.5rem; margin-top:0.5rem; font-size:0.85rem; flex-wrap:wrap;">
                <span><span style="display:inline-block; width:14px; height:3px; background:#2b6cb0; vertical-align:middle; margin-right:0.4rem;"></span>"Efficience actuelle"</span>
                <span><span style="display:inline-block; width:14px; height:3px; background:#805ad5; vertical-align:middle; margin-right:0.4rem;"></span>"Max héroïque"</span>
                <span><span style="display:inline-block; width:14px; height:3px; background:#ed8b16; vertical-align:middle; margin-right:0.4rem;"></span>"Max légendaire"</span>
            </div>
        </div>
    }
}

/// Barre de filtres partagée entre les onglets Inventaire et Analyse :
/// slot, set, « libres uniquement » et (optionnellement) le sélecteur
/// Top N (Analyse) ou le filtre stat principale (Inventaire).
fn filter_bar_view(
    slot: RwSignal<u8>,
    set: RwSignal<u8>,
    only_free: RwSignal<bool>,
    top: Option<RwSignal<TopN>>,
    main_stat: Option<RwSignal<u8>>,
) -> impl IntoView {
    view! {
        <div style="display:flex; gap:1rem; flex-wrap:wrap; margin-bottom:1rem; align-items:end;">
            <label>"Slot "
                <select on:change=move |ev| { slot.set(event_target_value(&ev).parse().unwrap_or(0)); }>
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
                <select on:change=move |ev| { set.set(event_target_value(&ev).parse().unwrap_or(0)); }>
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
            {main_stat.map(|ms| view! {
                <label>"Stat principale "
                    <select on:change=move |ev| {
                        ms.set(event_target_value(&ev).parse().unwrap_or(0));
                    }>
                        {MainStatFilter::all().iter().map(|f| {
                            let val = *f as u8;
                            let selected = move || ms.get() == val;
                            view! { <option value=val.to_string() selected=selected>{f.label()}</option> }
                        }).collect_view()}
                    </select>
                </label>
            })}
            <label>
                <input type="checkbox" on:change=move |ev| {
                    only_free.set(event_target_checked(&ev));
                }/>
                " libres uniquement"
            </label>
            {top.map(|t| view! {
                <label>"Top "
                    <select on:change=move |ev| {
                        let v: u32 = event_target_value(&ev).parse().unwrap_or(3);
                        let sel = match v {
                            0 => TopN::Top200,
                            1 => TopN::Top400,
                            2 => TopN::Top1000,
                            _ => TopN::All,
                        };
                        t.set(sel);
                    }>
                        {TopN::all().iter().enumerate().map(|(i, tn)| {
                            let selected = move || t.get() == *tn;
                            view! { <option value=i.to_string() selected=selected>{tn.label()}</option> }
                        }).collect_view()}
                    </select>
                </label>
            })}
        </div>
    }
}

#[component]
pub fn RunesScreen(state: AppState) -> impl IntoView {
    let bx = state.box_;
    // Filtres partagés entre les deux onglets.
    let filter_slot = RwSignal::new(0u8);
    let filter_set = RwSignal::new(0u8);
    let only_free = RwSignal::new(false);
    // Filtre par stat principale (affiché uniquement dans l'onglet Inventaire).
    let filter_main = RwSignal::new(0u8);
    // Filtre spécifique au graphique (Top N).
    let filter_top = RwSignal::new(TopN::All);
    // Tri courant : aucune colonne sélectionnée par défaut (ordre d'origine).
    let sort_column = RwSignal::new(None::<SortColumn>);
    let sort_ascending = RwSignal::new(true);
    // Onglet courant de l'écran Runes.
    let tab = RwSignal::new(InventoryTab::Inventaire);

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
            <h2>"Runes"</h2>
            {inventory_tab_bar(tab)}

            {move || if tab.get() == RunesTab::Analyse {
                filter_bar_view(filter_slot, filter_set, only_free, Some(filter_top), None).into_any()
            } else {
                filter_bar_view(filter_slot, filter_set, only_free, None, Some(filter_main)).into_any()
            }}

            {move || match tab.get() {
                RunesTab::Inventaire => {
                    let fs = filter_slot.get();
                    let fset = filter_set.get();
                    let fmain = MainStatFilter::from_u8(filter_main.get());
                    let free = only_free.get();
                    let Some(b) = bx.get() else {
                        return view! { <p>"Aucun export chargé."</p> }.into_any();
                    };
                    let mut runes = filtered_runes(&b, fs, fset, fmain, free);
                    if let Some(col) = sort_column.get() {
                        sort_runes(&mut runes, col, sort_ascending.get());
                    }
                    let total = b.runes.len();
                    view! {
                        <div>
                            <p style="color:#666">{runes.len()} " / " {total} " runes"</p>
                            {grind_legend()}
                            <p style="color:#666; font-size:0.8rem;">
                            "* Max héroïque/légendaire = meules seules. Max légendaire + gemmes = meules légendaires + gemme au maximum sur les lignes gemmées.\n"
                            "Cliquez sur une colonne d’efficience pour trier (▲ croissant, ▼ décroissant)."
                        </p>
                            <table style="border-collapse:collapse; width:100%; font-size:0.85rem;">
                                <thead>
                                    <tr style="text-align:left; border-bottom:2px solid #ccc;">
                                        <th>"ID"</th><th>"Slot"</th><th>"Set"</th><th>"★/niv."</th>
                                        <th>"Principale"</th><th>"Innate"</th><th>"Sous-stats"</th>
                                        <th style="cursor:pointer; user-select:none; white-space:nowrap;"
                                            on:click=move |_| toggle_sort(SortColumn::Efficiency)>
                                            "Eff." {sort_arrow(SortColumn::Efficiency)}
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
                                            on:click=move |_| toggle_sort(SortColumn::LegendaryMaxWithGems)>
                                            "Max lég. + gemmes*" {sort_arrow(SortColumn::LegendaryMaxWithGems)}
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
                                    // Indicateur de gemme par sous-stat :
                                    // - rune sans aucune gemme → on cherche la meilleure stat à
                                    //   gemmer (choix basé sur le gain d'efficience via
                                    //   best_sub_to_gem, mais on affiche le gain en stat d'une
                                    //   gemme légendaire : ⟲ +xx) ;
                                    // - ligne gemmée au max atteignable → ⟲ ;
                                    // - ligne gemmée mais encore améliorable → ⟲ +xx (gain restant).
                                    let has_gem = r.subs.iter().any(|s| s.is_gemmed());
                                    let best = if has_gem { None } else { best_sub_to_gem(&r) };
                                    let subs: Vec<AnyView> = r.subs.iter().enumerate().map(|(i, s)| {
                                        let marker = if s.is_gemmed() {
                                            // Ligne gemmée : ⟲ si déjà à la valeur max atteignable
                                            // (gemme légendaire), sinon ⟲ +gain en stat restant.
                                            match gem_stat_gain(&r, i) {
                                                Some(g) if g > 0 => GemMarker::Upgrade(g),
                                                _ => GemMarker::Applied,
                                            }
                                        } else {
                                            best.and_then(|(idx, _eff_gain)| {
                                                (idx == i).then(|| gem_stat_gain(&r, i))
                                                    .flatten()
                                                    .filter(|g| *g > 0)
                                                    .map(GemMarker::Upgrade)
                                            }).unwrap_or(GemMarker::None)
                                        };
                                        sub_effect_view(s.typ, s.value, s.innate, s.grind, s.gem, marker)
                                    }).collect();
                                    let innate = if r.innate.typ == 0 { "—".to_string() } else { effect_label(r.innate.typ, r.innate.value) };
                                    let efficiency = compute_rune_efficiency(&r);
                                    view! {
                                        <tr style="border-bottom:1px solid #eee;">
                                            <td><code style="font-size:0.75rem">{r.id}</code></td>
                                            <td>{r.slot}</td>
                                            <td>{set_label(r.set)}</td>
                                            <td>{r.stars} "★ +" {r.level}</td>
                                            <td>{effect_label(r.main.typ, r.main.value)}</td>
                                            <td>{innate}</td>
                                            <td>
                                                    {subs.into_iter().map(|s| view! { <div style="white-space:nowrap;">{s}</div> }).collect_view()}
                                                </td>
                                                <td>{efficiency_label(efficiency.current)}</td>
                                                <td>{efficiency_label(efficiency.heroic_max)}</td>
                                                <td>{efficiency_label(efficiency.legendary_max)}</td>
                                                <td>{efficiency_label(efficiency.legendary_max_with_gems)}</td>
                                                <td>{owner}</td>
                                            </tr>
                                        }
                                    }
                                />
                                </tbody>
                            </table>
                        </div>
                    }.into_any()
                }
                RunesTab::Analyse => {
                    let fs = filter_slot.get();
                    let fset = filter_set.get();
                    let free = only_free.get();
                    let top = filter_top.get();
                    let Some(b) = bx.get() else {
                        return view! { <p>"Aucun export chargé."</p> }.into_any();
                    };
                    let runes = filtered_runes(&b, fs, fset, MainStatFilter::Toutes, free);
                    // Efficiences de chaque rune, triées par efficience actuelle
                    // décroissante (None en fin) : c'est l'ordre de l'axe X.
                    let mut entries: Vec<RuneEfficiency> =
                        runes.iter().map(compute_rune_efficiency).collect();
                    entries.sort_by(|a, b| {
                        let ord = match (a.current, b.current) {
                            (Some(x), Some(y)) => y.partial_cmp(&x).unwrap_or(std::cmp::Ordering::Equal),
                            (Some(_), None) => std::cmp::Ordering::Less,
                            (None, Some(_)) => std::cmp::Ordering::Greater,
                            (None, None) => std::cmp::Ordering::Equal,
                        };
                        ord
                    });
                    // Filtre Top N : on ne garde que les N premières runes du tri.
                    entries.truncate(top.limit(entries.len()));
                    let total = b.runes.len();
                    view! {
                        <div>
                            <p style="color:#666">{entries.len()} " / " {total} " runes analysées (" {top.label()} ")"</p>
                            <p style="color:#666; font-size:0.8rem;">
                                "Courbes triées par efficience décroissante. Survolez le graphique pour voir le point exact."
                            </p>
                            <EfficiencyChart entries=entries/>
                        </div>
                    }.into_any()
                }
            }}
        </section>
    }
}
