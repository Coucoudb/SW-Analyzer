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

/// Sous-menu de l'écran Artefacts : inventaire ou analyse.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum ArtifactsSubMenu {
    #[default]
    Inventory,
    Analysis,
}

impl ArtifactsSubMenu {
    fn label(self) -> &'static str {
        match self {
            ArtifactsSubMenu::Inventory => "Inventaire",
            ArtifactsSubMenu::Analysis => "Analyse",
        }
    }

    fn all() -> &'static [ArtifactsSubMenu] {
        &[ArtifactsSubMenu::Inventory, ArtifactsSubMenu::Analysis]
    }
}

/// Style d'un bouton de sous-menu : mis en évidence s'il est actif.
fn sub_menu_style(active: bool) -> String {
    if active {
        "background:#2b6cb0; color:#fff; border:1px solid #2b6cb0; border-radius:4px; padding:0.25rem 0.7rem; cursor:pointer; font-size:0.85rem;".into()
    } else {
        "background:#fff; color:#2b6cb0; border:1px solid #2b6cb0; border-radius:4px; padding:0.25rem 0.7rem; cursor:pointer; font-size:0.85rem;".into()
    }
}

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

// ---------------------------------------------------------------------------
// Analyse : top 3 des artefacts par (attribut × stat principale × sous-effet
// dégâts reçus 305-309).
// ---------------------------------------------------------------------------

/// IDs des 5 sous-effets de dégâts reçus élémentaires (305-309),
/// avec leur libellé court pour les sous-colonnes.
const DAMAGE_TAKEN_SUBS: &[(i32, &str)] = &[
    (306, "Eau"),
    (305, "Feu"),
    (307, "Vent"),
    (308, "Lum"),
    (309, "Tén"),
];

/// IDs des 5 sous-effets de dégâts infligés élémentaires (300-304),
/// avec leur libellé court pour les sous-colonnes.
const DAMAGE_DEALT_SUBS: &[(i32, &str)] = &[
    (301, "Eau"),
    (300, "Feu"),
    (302, "Vent"),
    (303, "Lum"),
    (304, "Tén"),
];

/// IDs des sous-effets 400-412 (dégâts crit / récupération par compétence),
/// avec leur libellé court pour les lignes du tableau par type.
const TYPE_ANALYSIS_SUBS: &[(i32, &str)] = &[
    (400, "#400 Dgts Crit S1"),
    (401, "#401 Dgts Crit S2"),
    (402, "#402 Dgts Crit S3"),
    (403, "#403 Dgts Crit S4"),
    (404, "#404 Récup. S1"),
    (405, "#405"),
    (406, "#406"),
    (407, "#407 Récup. S3"),
    (408, "#408"),
    (409, "#409"),
    (410, "#410"),
    (411, "#411"),
    (412, "#412"),
];

/// Types d'artefact affichés en colonnes : (style_id, libellé).
const TYPE_ANALYSIS_STYLES: &[(u8, &str)] = &[
    (1, "Attaque"),
    (2, "Défense"),
    (3, "PV"),
    (4, "Support"),
];

/// Attributs élémentaires affichés en grosses colonnes : (element_id, libellé).
const ANALYSIS_ELEMENTS: &[(u8, &str)] = &[
    (1, "Eau"),
    (2, "Feu"),
    (3, "Vent"),
    (4, "Lum"),
    (5, "Tén"),
];

/// Stats principales affichées en lignes : (main_id, libellé).
const ANALYSIS_MAIN_STATS: &[(i32, &str)] = &[
    (101, "ATK"),
    (100, "PV"),
    (102, "DÉF"),
];

/// Formate une valeur de sous-effet en pourcentage.
fn fmt_pct(v: f64) -> String {
    if v.fract() != 0.0 {
        format!("{:.1}%", v)
    } else {
        format!("{}%", v as i64)
    }
}

/// Top 3 des valeurs pour une combinaison (élément, stat principale, sous-effet).
/// Retourne un tableau de 3 tuples (valeur brute, texte affiché).
/// `valeur = -1.0` et texte "—" si pas assez d'artefacts.
fn top3_for(artifacts: &[Artifact], element: u8, main_id: i32, sub_id: i32) -> [(f64, String); 3] {
    let mut values: Vec<f64> = artifacts
        .iter()
        .filter(|a| a.element == element && a.main.first().copied().unwrap_or(0) == main_id)
        .filter_map(|a| {
            a.subs.iter()
                .find(|s| s.first().copied().unwrap_or(0.0) as i32 == sub_id)
                .map(|s| s.get(1).copied().unwrap_or(0.0))
        })
        .collect();
    values.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
    values.truncate(3);
    let mut out = [(-1.0, "—".to_string()), (-1.0, "—".to_string()), (-1.0, "—".to_string())];
    for (i, v) in values.iter().enumerate() {
        out[i] = (*v, fmt_pct(*v));
    }
    out
}

/// Top 3 des valeurs pour une combinaison (type d'artefact, sous-effet 400-412).
/// Filtre uniquement sur le `style` (1=Attaque, 2=Défense, 3=PV, 4=Support).
/// Retourne un tableau de 3 tuples (valeur brute, texte affiché).
/// `valeur = -1.0` et texte "—" si pas assez d'artefacts.
fn top3_for_style(artifacts: &[Artifact], style: u8, sub_id: i32) -> [(f64, String); 3] {
    let mut values: Vec<f64> = artifacts
        .iter()
        .filter(|a| a.style == style)
        .filter_map(|a| {
            a.subs.iter()
                .find(|s| s.first().copied().unwrap_or(0.0) as i32 == sub_id)
                .map(|s| s.get(1).copied().unwrap_or(0.0))
        })
        .collect();
    values.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
    values.truncate(3);
    let mut out = [(-1.0, "—".to_string()), (-1.0, "—".to_string()), (-1.0, "—".to_string())];
    for (i, v) in values.iter().enumerate() {
        out[i] = (*v, fmt_pct(*v));
    }
    out
}

/// Seuil à partir duquel une cellule est colorée en vert pour le tableau
/// dégâts reçus (21% et plus).
const GREEN_THRESHOLD_TAKEN: f64 = 21.0;

/// Seuil à partir duquel une cellule est colorée en vert pour le tableau
/// dégâts infligés (17% et plus).
const GREEN_THRESHOLD_DEALT: f64 = 17.0;

/// Style d'une cellule du tableau d'analyse : vert si valeur >= seuil.
fn analysis_cell_style(value: f64, threshold: f64) -> &'static str {
    if value >= threshold {
        "padding:0.25rem 0.4rem; border-left:1px solid #eee; text-align:center; background:#c6f6d5; color:#22543d; font-weight:bold;"
    } else {
        "padding:0.25rem 0.4rem; border-left:1px solid #eee; text-align:center;"
    }
}

/// Style d'une cellule sans coloration (tableau par type d'artefact).
fn type_cell_style() -> &'static str {
    "padding:0.25rem 0.4rem; border-left:1px solid #eee; text-align:center;"
}

/// Construit le tableau d'analyse (Top 3 par stat principale × attribut × sous-effet).
/// `subs` = liste des IDs de sous-effets à afficher en sous-colonnes.
/// `green_threshold` = seuil à partir duquel une cellule est colorée en vert.
fn analysis_table(arts: Vec<Artifact>, subs: &[(i32, &str)], green_threshold: f64) -> impl IntoView {
    // Pré-calcul : 9 lignes (3 stats × 3 tops).
    // rows: Vec<(label, Vec<Vec<(f64, String)>>>)
    //   index extérieur = élément (5), intérieur = sous-effet (5).
    let rows: Vec<(&'static str, Vec<Vec<(f64, String)>>)> = {
        let mut v = Vec::new();
        for &(main_id, main_label) in ANALYSIS_MAIN_STATS {
            for rank in 0..3 {
                let label: &'static str = match (main_label, rank) {
                    ("ATK", 0) => "ATK Top 1",
                    ("ATK", 1) => "ATK Top 2",
                    ("ATK", 2) => "ATK Top 3",
                    ("PV", 0) => "PV Top 1",
                    ("PV", 1) => "PV Top 2",
                    ("PV", 2) => "PV Top 3",
                    ("DÉF", 0) => "DÉF Top 1",
                    ("DÉF", 1) => "DÉF Top 2",
                    _ => "DÉF Top 3",
                };
                let cells: Vec<Vec<(f64, String)>> = ANALYSIS_ELEMENTS.iter()
                    .map(|&(elem, _)| {
                        subs.iter()
                            .map(|&(sub_id, _)| {
                                let top = top3_for(&arts, elem, main_id, sub_id);
                                top[rank].clone()
                            })
                            .collect()
                    })
                    .collect();
                v.push((label, cells));
            }
        }
        v
    };

    let sub_labels: Vec<&str> = subs.iter().map(|(_, l)| *l).collect();
    let n_subs = subs.len();

    view! {
        <table style="border-collapse:collapse; font-size:0.85rem; margin-top:0.5rem;">
            <thead>
                // Ligne 1 : grosses colonnes par attribut (colspan = nombre de sous-effets)
                <tr style="text-align:center; border-bottom:2px solid #ccc;">
                    <th style="padding:0.3rem 0.8rem 0.3rem 0; text-align:left;">"Stat / Rang"</th>
                    {ANALYSIS_ELEMENTS.iter().map(|(_, label)| {
                        view! {
                            <th style="padding:0.3rem 0.8rem; border-left:2px solid #ccc; text-align:center; font-weight:bold;" colspan=n_subs>{*label}</th>
                        }
                    }).collect_view()}
                </tr>
                // Ligne 2 : sous-colonnes par sous-effet
                <tr style="text-align:center; border-bottom:1px solid #ddd;">
                    <th></th>
                    {ANALYSIS_ELEMENTS.iter().flat_map(|_| {
                        sub_labels.iter().map(|sub_label| {
                            view! {
                                <th style="padding:0.2rem 0.4rem; border-left:1px solid #eee; color:#555; font-size:0.75rem; font-weight:normal;">{*sub_label}</th>
                            }
                        }).collect::<Vec<_>>()
                    }).collect_view()}
                </tr>
            </thead>
            <tbody>
            {rows.iter().map(|(label, cells)| {
                view! {
                    <tr style="border-bottom:1px solid #eee;">
                        <td style="padding:0.25rem 0.8rem 0.25rem 0; font-weight:bold; white-space:nowrap;">{*label}</td>
                        {cells.iter().flat_map(|elem_cells| {
                            elem_cells.iter().map(|(val, text)| {
                                view! {
                                    <td style=analysis_cell_style(*val, green_threshold)>{text.clone()}</td>
                                }
                            }).collect::<Vec<_>>()
                        }).collect_view()}
                    </tr>
                }
            }).collect_view()}
            </tbody>
        </table>
    }
}

/// Construit le tableau d'analyse par type d'artefact (Attaque/Défense/PV/Support).
/// Lignes = sous-effets 400-412, colonnes = types, cellules = Top 1/2/3.
/// Structure : pour chaque sous-effet (13 lignes), on affiche 4 colonnes de type,
/// chacune contenant 3 sous-cellules (Top 1, Top 2, Top 3).
fn type_analysis_table(arts: Vec<Artifact>) -> impl IntoView {
    // Pré-calcul : pour chaque sous-effet (400-412), pour chaque type d'artefact,
    // les 3 valeurs top (Top 1/2/3).
    // rows: Vec<(sub_id, sub_label, Vec<[(f64, String); 3]>)>
    //   index extérieur = sous-effet, intérieur = type d'artefact
    let rows: Vec<(i32, &'static str, Vec<[(f64, String); 3]>)> = TYPE_ANALYSIS_SUBS
        .iter()
        .map(|&(sub_id, sub_label)| {
            let cells: Vec<[(f64, String); 3]> = TYPE_ANALYSIS_STYLES
                .iter()
                .map(|&(style, _)| top3_for_style(&arts, style, sub_id))
                .collect();
            (sub_id, sub_label, cells)
        })
        .collect();

    view! {
        <table style="border-collapse:collapse; font-size:0.85rem; margin-top:0.5rem;">
            <thead>
                // Ligne 1 : grosses colonnes par type d'artefact (colspan = 3 pour Top 1/2/3)
                <tr style="text-align:center; border-bottom:2px solid #ccc;">
                    <th style="padding:0.3rem 0.8rem 0.3rem 0; text-align:left;" rowspan=2>"Sous-effet"</th>
                    {TYPE_ANALYSIS_STYLES.iter().map(|(_, label)| {
                        view! {
                            <th style="padding:0.3rem 0.8rem; border-left:2px solid #ccc; text-align:center; font-weight:bold;" colspan=3>{*label}</th>
                        }
                    }).collect_view()}
                </tr>
                // Ligne 2 : sous-colonnes Top 1 / Top 2 / Top 3 pour chaque type
                <tr style="text-align:center; border-bottom:1px solid #ddd;">
                    {TYPE_ANALYSIS_STYLES.iter().flat_map(|_| {
                        ["Top 1", "Top 2", "Top 3"].iter().map(|rank| {
                            view! {
                                <th style="padding:0.2rem 0.4rem; border-left:1px solid #eee; color:#555; font-size:0.75rem; font-weight:normal;">{*rank}</th>
                            }
                        }).collect::<Vec<_>>()
                    }).collect_view()}
                </tr>
            </thead>
            <tbody>
            {rows.iter().map(|(_sub_id, sub_label, cells)| {
                view! {
                    <tr style="border-bottom:1px solid #eee;">
                        <td style="padding:0.25rem 0.8rem 0.25rem 0; font-weight:bold; white-space:nowrap;">{*sub_label}</td>
                        {cells.iter().flat_map(|top3| {
                            top3.iter().map(|(_val, text)| {
                                view! {
                                    <td style=type_cell_style()>{text.clone()}</td>
                                }
                            }).collect::<Vec<_>>()
                        }).collect_view()}
                    </tr>
                }
            }).collect_view()}
            </tbody>
        </table>
    }
}

#[component]
pub fn ArtifactsScreen(state: AppState) -> impl IntoView {
    let bx = state.box_;
    let sub_menu = RwSignal::new(ArtifactsSubMenu::Inventory);
    // 0 = tous, 1 = attribut, 2 = type
    let filter_category = RwSignal::new(0u8);
    let filter_element = RwSignal::new(0u8);
    let filter_style = RwSignal::new(0u8);
    // 0 = tous, 1 = PV, 2 = ATQ, 3 = DÉF
    let filter_main = RwSignal::new(0u8);

    view! {
        <section>
            <h2>"Artefacts"</h2>
            <div style="display:flex; gap:0.5rem; margin-bottom:1rem;">
                {ArtifactsSubMenu::all().iter().map(|&sm| {
                    let sm_copy = sm;
                    view! {
                        <button
                            on:click=move |_| sub_menu.set(sm_copy)
                            style=move || sub_menu_style(sub_menu.get() == sm_copy)
                        >{sm.label()}</button>
                    }
                }).collect_view()}
            </div>
            {move || match sub_menu.get() {
                ArtifactsSubMenu::Inventory => view! {
                    <h3>"Inventaire — artefacts"</h3>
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
                }.into_any(),
                ArtifactsSubMenu::Analysis => view! {
                    <h3>"Analyse — Top 3 des artefacts (dégâts reçus élémentaires)"</h3>
                    <p style="color:#666; font-size:0.85rem; margin-top:0;">
                        "Pour chaque stat principale (ATK/PV/DÉF) et chaque rang (Top 1/2/3), la valeur du sous-effet dégâts reçus par attribut d'artefact. Cases vertes si ≥ 21%."
                    </p>
                    {move || {
                        let Some(b) = bx.get() else { return view! { <p>"Aucun export chargé."</p> }.into_any() };
                        analysis_table(b.artifacts.clone(), DAMAGE_TAKEN_SUBS, GREEN_THRESHOLD_TAKEN).into_any()
                    }}
                    <h3 style="margin-top:2rem;">"Analyse — Top 3 des artefacts (dégâts infligés élémentaires)"</h3>
                    <p style="color:#666; font-size:0.85rem; margin-top:0;">
                        "Pour chaque stat principale (ATK/PV/DÉF) et chaque rang (Top 1/2/3), la valeur du sous-effet dégâts infligés par attribut d'artefact. Cases vertes si ≥ 17%."
                    </p>
                    {move || {
                        let Some(b) = bx.get() else { return view! { <p>"Aucun export chargé."</p> }.into_any() };
                        analysis_table(b.artifacts.clone(), DAMAGE_DEALT_SUBS, GREEN_THRESHOLD_DEALT).into_any()
                    }}
                    <h3 style="margin-top:2rem;">"Analyse — Top 3 par type d'artefact (sous-effets 400-412)"</h3>
                    <p style="color:#666; font-size:0.85rem; margin-top:0;">
                        "Pour chaque type d'artefact (Attaque, Défense, PV, Support) et chaque sous-effet 400-412, les 3 meilleures valeurs (Top 1/2/3)."
                    </p>
                    {move || {
                        let Some(b) = bx.get() else { return view! { <p>"Aucun export chargé."</p> }.into_any() };
                        type_analysis_table(b.artifacts.clone()).into_any()
                    }}
                }.into_any(),
            }}
        </section>
    }
}
