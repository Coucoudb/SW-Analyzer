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
    artifact_main_effect_label, artifact_sub_effect_green_threshold, artifact_sub_effect_label,
    format_artifact_main, format_artifact_sub,
};
use super::helpers::{InventoryTab, element_label, inventory_tab_bar, monster_name};
use crate::state::AppState;

/// Liste triée des IDs de sous-effets d'artefact connus (pour le tableau de
/// signification repliable affiché en haut de l'écran).
const ARTIFACT_SUB_IDS: &[i32] = &[
    200, 201, 202, 203, 204, 205, 206, 207, 208, 209, 210, 211, 212, 213, 214, 215, 216, 217, 218,
    219, 220, 221, 222, 223, 224, 225, 226, 227, 300, 301, 302, 303, 304, 310, 311, 312, 313, 314,
];

/// Liste triée des IDs d'effet principal d'artefact.
const ARTIFACT_MAIN_IDS: &[i32] = &[100, 101, 102];

/// Catégorie d'artefact : attribut (élémentaire) ou type (fonctionnel).
#[derive(Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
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

/// Groupes de sous-effets analyse globale artefact de type
/// affichés en lignes dans le tableau d'analyse par type.
/// `#402` (Dgts Crit [S3]), `#403` (Dgts Crit [S4]) et `#410` (Dgts Crit [S3/S4])
/// sont fusionnés sur une seule ligne.
const TYPE_ANALYSIS_SUB_GROUPS: &[&[i32]] = &[
    &[206],
    &[210],
    &[215],
    &[222],
    &[223],
    &[224],
    &[204, 205, 226],
    &[400],
    &[401],
    &[402, 403, 410],
    &[404],
    &[405],
    &[406],
    &[407],
    &[408],
    &[409],
    &[411],
    &[412],
];

/// Groupes de sous-effets analyse globale artefact d'attribut
/// affichés en lignes dans le tableau d'analyse.
const ATTRIBUT_ANALYSIS_SUB_GROUPS: &[&[i32]] = &[
    &[206],
    &[210],
    &[215],
    &[222],
    &[223],
    &[224],
    &[204, 205, 226],
];

/// Libellé d'une ligne de sous-effet(s) pour le tableau d'analyse par type,
/// dérivé de [`artifact_sub_effect_label`].
fn type_analysis_sub_label(sub_ids: &[i32]) -> String {
    let ids_prefix = sub_ids
        .iter()
        .map(|id| format!("#{id}"))
        .collect::<Vec<_>>()
        .join("/");
    let label_id = sub_ids.last().copied().unwrap_or(0);
    let label = artifact_sub_effect_label(label_id);
    if label.is_empty() {
        ids_prefix
    } else {
        format!("{ids_prefix} {label}")
    }
}

/// Types d'artefact affichés en colonnes : (style_id, libellé).
const TYPE_ANALYSIS_STYLES: &[(u8, &str)] =
    &[(1, "Attaque"), (2, "Défense"), (3, "PV"), (4, "Support")];

/// Attributs élémentaires affichés en grosses colonnes : (element_id, libellé).
const ANALYSIS_ELEMENTS: &[(u8, &str)] =
    &[(1, "Eau"), (2, "Feu"), (3, "Vent"), (4, "Lum"), (5, "Tén")];

/// Stats principales affichées en lignes : (main_id, libellé).
const ANALYSIS_MAIN_STATS: &[(i32, &str)] = &[(101, "ATK"), (100, "PV"), (102, "DÉF")];

type AnalysisCell = (f64, String, Option<f64>);

/// Formate une valeur de sous-effet en pourcentage.
fn fmt_pct(v: f64) -> String {
    if v.fract() != 0.0 {
        format!("{:.1}%", v)
    } else {
        format!("{}%", v as i64)
    }
}

/// Top 3 des valeurs pour une combinaison (élément, stat principale, sous-effet).
/// Retourne un tableau de (valeur brute, texte affiché, seuil de coloration).
/// `valeur = -1.0` et texte "—" si pas assez d'artefacts.
fn top3_for(artifacts: &[Artifact], element: u8, main_id: i32, sub_id: i32) -> [AnalysisCell; 3] {
    let mut values: Vec<f64> = artifacts
        .iter()
        .filter(|a| a.element == element && a.main.first().copied().unwrap_or(0) == main_id)
        .filter_map(|a| {
            a.subs
                .iter()
                .find(|s| s.first().copied().unwrap_or(0.0) as i32 == sub_id)
                .map(|s| s.get(1).copied().unwrap_or(0.0))
        })
        .collect();
    values.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
    values.truncate(3);
    let mut out = [
        (-1.0, "—".to_string(), None),
        (-1.0, "—".to_string(), None),
        (-1.0, "—".to_string(), None),
    ];
    for (i, v) in values.iter().enumerate() {
        out[i] = (*v, fmt_pct(*v), artifact_sub_effect_green_threshold(sub_id));
    }
    out
}

/// Top 3 des valeurs pour une combinaison (type d'artefact, groupe de sous-effets 400-412).
/// Filtre uniquement sur le `style` (1=Attaque, 2=Défense, 3=PV, 4=Support).
/// Si plusieurs IDs du groupe sont présents sur un même artefact, retient la valeur maximale.
/// Le seuil de chaque valeur suit l'ID du sous-effet qui l'a produite.
/// `valeur = -1.0` et texte "—" si pas assez d'artefacts.
fn top3_for_style(artifacts: &[Artifact], style: u8, sub_ids: &[i32]) -> [AnalysisCell; 3] {
    let mut values: Vec<(f64, i32)> = artifacts
        .iter()
        .filter(|a| a.style == style)
        .filter_map(|a| {
            a.subs
                .iter()
                .filter_map(|s| {
                    let id = s.first().copied().unwrap_or(0.0) as i32;
                    sub_ids
                        .contains(&id)
                        .then_some((s.get(1).copied().unwrap_or(0.0), id))
                })
                .max_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal))
        })
        .collect();
    values.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    values.truncate(3);
    let mut out = [
        (-1.0, "—".to_string(), None),
        (-1.0, "—".to_string(), None),
        (-1.0, "—".to_string(), None),
    ];
    for (i, (value, sub_id)) in values.iter().enumerate() {
        out[i] = (
            *value,
            fmt_pct(*value),
            artifact_sub_effect_green_threshold(*sub_id),
        );
    }
    out
}

/// Top 3 des valeurs pour une combinaison (attribut, stat principale, groupe de sous-effets).
/// Si plusieurs IDs du groupe sont présents sur un même artefact, retient la valeur maximale.
fn top3_for_attribute(
    artifacts: &[Artifact],
    element: u8,
    main_id: i32,
    sub_ids: &[i32],
) -> [AnalysisCell; 3] {
    let mut values: Vec<(f64, i32)> = artifacts
        .iter()
        .filter(|a| a.element == element && a.main.first().copied().unwrap_or(0) == main_id)
        .filter_map(|a| {
            a.subs
                .iter()
                .filter_map(|s| {
                    let id = s.first().copied().unwrap_or(0.0) as i32;
                    sub_ids
                        .contains(&id)
                        .then_some((s.get(1).copied().unwrap_or(0.0), id))
                })
                .max_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal))
        })
        .collect();
    values.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    values.truncate(3);
    let mut out = [
        (-1.0, "—".to_string(), None),
        (-1.0, "—".to_string(), None),
        (-1.0, "—".to_string(), None),
    ];
    for (i, (value, sub_id)) in values.iter().enumerate() {
        out[i] = (
            *value,
            fmt_pct(*value),
            artifact_sub_effect_green_threshold(*sub_id),
        );
    }
    out
}

/// Style d'une cellule du tableau d'analyse : vert si la valeur atteint son seuil configuré.
fn analysis_cell_style(value: f64, threshold: Option<f64>) -> &'static str {
    if threshold.is_some_and(|threshold| value >= threshold) {
        "padding:0.25rem 0.4rem; border-left:1px solid #eee; text-align:center; background:#c6f6d5; color:#22543d; font-weight:bold;"
    } else {
        "padding:0.25rem 0.4rem; border-left:1px solid #eee; text-align:center;"
    }
}

/// Construit le tableau d'analyse (Top 3 par stat principale × attribut × sous-effet).
/// `subs` = liste des IDs de sous-effets à afficher en sous-colonnes.
/// `green_threshold` = seuil à partir duquel une cellule est colorée en vert.
fn analysis_table(arts: Vec<Artifact>, subs: &[(i32, &str)]) -> impl IntoView {
    // Pré-calcul : 9 lignes (3 stats × 3 tops).
    // rows: Vec<(label, Vec<Vec<(f64, String)>>>)
    //   index extérieur = élément (5), intérieur = sous-effet (5).
    let rows: Vec<(&'static str, Vec<Vec<AnalysisCell>>)> = {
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
                let cells: Vec<Vec<AnalysisCell>> = ANALYSIS_ELEMENTS
                    .iter()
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
                           elem_cells.iter().map(|(val, text, threshold)| {
                                view! {
                                    <td style=analysis_cell_style(*val, *threshold)>{text.clone()}</td>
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

/// Construit le tableau d'analyse par attribut d'artefact.
/// Lignes = groupes de sous-effets, colonnes = attribut × stat principale, cellules = Top 1/2/3.
fn attribute_analysis_table(arts: Vec<Artifact>) -> impl IntoView {
    let rows: Vec<(String, Vec<[AnalysisCell; 3]>)> = ATTRIBUT_ANALYSIS_SUB_GROUPS
        .iter()
        .map(|&sub_ids| {
            let sub_label = type_analysis_sub_label(sub_ids);
            let mut cells = Vec::with_capacity(ANALYSIS_ELEMENTS.len() * ANALYSIS_MAIN_STATS.len());
            for &(element, _) in ANALYSIS_ELEMENTS {
                for &(main_id, _) in ANALYSIS_MAIN_STATS {
                    cells.push(top3_for_attribute(&arts, element, main_id, sub_ids));
                }
            }
            (sub_label, cells)
        })
        .collect();
    view! {
        <table style="border-collapse:collapse; font-size:0.85rem; margin-top:0.5rem;">
            <thead>
                <tr style="text-align:center; border-bottom:2px solid #ccc;">
                    <th style="padding:0.3rem 0.8rem 0.3rem 0; text-align:left;" rowspan=3>"Sous-effet"</th>
                    {ANALYSIS_ELEMENTS.iter().map(|(_, element_label)| {
                        view! {
                            <th style="padding:0.3rem 0.8rem; border-left:2px solid #ccc; text-align:center; font-weight:bold;" colspan=9>{*element_label}</th>
                        }
                    }).collect_view()}
                </tr>
                <tr style="text-align:center; border-bottom:1px solid #ddd;">
                    {ANALYSIS_ELEMENTS.iter().flat_map(|_| {
                        ANALYSIS_MAIN_STATS.iter().map(|(_, main_label)| {
                            view! {
                                <th style="padding:0.2rem 0.4rem; border-left:1px solid #eee; color:#555; font-weight:bold;" colspan=3>{*main_label}</th>
                            }
                        }).collect::<Vec<_>>()
                    }).collect_view()}
                </tr>
                <tr style="text-align:center; border-bottom:1px solid #ddd;">
                    {ANALYSIS_ELEMENTS.iter().flat_map(|_| {
                        ANALYSIS_MAIN_STATS.iter().flat_map(|_| {
                            ["Top 1", "Top 2", "Top 3"].iter().map(|rank| {
                                view! {
                                    <th style="padding:0.2rem 0.4rem; border-left:1px solid #eee; color:#555; font-size:0.75rem; font-weight:normal;">{*rank}</th>
                                }
                            }).collect::<Vec<_>>()
                        }).collect::<Vec<_>>()
                    }).collect_view()}
                </tr>
            </thead>
            <tbody>
            {rows.iter().map(|(sub_label, cells)| {
                let sub_label = sub_label.clone();
                view! {
                    <tr style="border-bottom:1px solid #eee;">
                        <td style="padding:0.25rem 0.8rem 0.25rem 0; font-weight:bold; white-space:nowrap;">{sub_label}</td>
                        {cells.iter().flat_map(|top3| {
                            top3.iter().map(|(value, text, threshold)| {
                                view! {
                                    <td style=analysis_cell_style(*value, *threshold)>{text.clone()}</td>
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
/// Lignes = sous-effets 400-412 (#402/#403/#410 fusionnés), colonnes = types, cellules = Top 1/2/3.
/// Structure : pour chaque groupe de sous-effets (11 lignes), on affiche 4 colonnes de type,
/// chacune contenant 3 sous-cellules (Top 1, Top 2, Top 3).
fn type_analysis_table(arts: Vec<Artifact>) -> impl IntoView {
    // Pré-calcul : pour chaque groupe de sous-effets (400-412), pour chaque type d'artefact,
    // les 3 valeurs top (Top 1/2/3).
    // rows: Vec<(sub_label, Vec<[(f64, String); 3]>)>
    //   index extérieur = sous-effet, intérieur = type d'artefact
    let rows: Vec<(String, Vec<[AnalysisCell; 3]>)> = TYPE_ANALYSIS_SUB_GROUPS
        .iter()
        .map(|&sub_ids| {
            let sub_label = type_analysis_sub_label(sub_ids);
            let cells: Vec<[AnalysisCell; 3]> = TYPE_ANALYSIS_STYLES
                .iter()
                .map(|&(style, _)| top3_for_style(&arts, style, sub_ids))
                .collect();
            (sub_label, cells)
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
            {rows.iter().map(|(sub_label, cells)| {
                let sub_label = sub_label.clone();
                view! {
                    <tr style="border-bottom:1px solid #eee;">
                        <td style="padding:0.25rem 0.8rem 0.25rem 0; font-weight:bold; white-space:nowrap;">{sub_label}</td>
                        {cells.iter().flat_map(|top3| {
                            top3.iter().map(|(value, text, threshold)| {
                                view! {
                                    <td style=analysis_cell_style(*value, *threshold)>{text.clone()}</td>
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
    let sub_menu = RwSignal::new(InventoryTab::Inventaire);
    // 0 = tous, 1 = attribut, 2 = type
    let filter_category = RwSignal::new(0u8);
    let filter_element = RwSignal::new(0u8);
    let filter_style = RwSignal::new(0u8);
    // 0 = tous, 1 = PV, 2 = ATQ, 3 = DÉF
    let filter_main = RwSignal::new(0u8);

    view! {
        <section>
            <h2>"Artefacts"</h2>
            {inventory_tab_bar(sub_menu)}
            {move || match sub_menu.get() {
                InventoryTab::Inventaire => view! {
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
                InventoryTab::Analyse => view! {
                    <h3>"Analyse — Top 3 des artefacts (dégâts reçus élémentaires)"</h3>
                    <p style="color:#666; font-size:0.85rem; margin-top:0;">
                        "Pour chaque stat principale (ATK/PV/DÉF) et chaque rang (Top 1/2/3), la valeur du sous-effet dégâts reçus par attribut d'artefact. Cases vertes si ≥ 21%."
                    </p>
                    {move || {
                        let Some(b) = bx.get() else { return view! { <p>"Aucun export chargé."</p> }.into_any() };
                        analysis_table(b.artifacts.clone(), DAMAGE_TAKEN_SUBS).into_any()
                    }}
                    <h3 style="margin-top:2rem;">"Analyse — Top 3 des artefacts (dégâts infligés élémentaires)"</h3>
                    <p style="color:#666; font-size:0.85rem; margin-top:0;">
                        "Pour chaque stat principale (ATK/PV/DÉF) et chaque rang (Top 1/2/3), la valeur du sous-effet dégâts infligés par attribut d'artefact. Cases vertes si ≥ 17%."
                    </p>
                    {move || {
                        let Some(b) = bx.get() else { return view! { <p>"Aucun export chargé."</p> }.into_any() };
                        analysis_table(b.artifacts.clone(), DAMAGE_DEALT_SUBS).into_any()
                    }}
                    <h3 style="margin-top:2rem;">"Analyse — Top 3 par artefacts attributs"</h3>
                    <p style="color:#666; font-size:0.85rem; margin-top:0;">
                        "Pour chaque artefact d'attribut et chaque sous-effet, les 3 meilleures valeurs (Top 1/2/3)."
                    </p>
                    {move || {
                        let Some(b) = bx.get() else { return view! { <p>"Aucun export chargé."</p> }.into_any() };
                        attribute_analysis_table(b.artifacts.clone()).into_any()
                    }}
                    <h3 style="margin-top:2rem;">"Analyse — Top 3 par type d'artefact"</h3>
                    <p style="color:#666; font-size:0.85rem; margin-top:0;">
                        "Pour chaque type d'artefact (Attaque, Défense, PV, Support) et chaque sous-effet, les 3 meilleures valeurs (Top 1/2/3)."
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

#[cfg(test)]
mod tests {
    use super::*;

    fn make_art(id: u64, style: u8, subs: Vec<Vec<f64>>) -> Artifact {
        Artifact {
            id,
            kind: 2,
            element: 0,
            style,
            level: 15,
            rank: 4,
            main: vec![101, 100],
            subs,
            locked: false,
            equipped_on: None,
        }
    }

    #[test]
    fn type_analysis_sub_label_uses_artifact_sub_effect_label() {
        assert_eq!(type_analysis_sub_label(&[400]), "#400 Dgts Crit [S1]");
        assert_eq!(
            type_analysis_sub_label(&[402, 403, 410]),
            "#402/#403/#410 Dgts Crit [S3/S4]"
        );
        assert_eq!(type_analysis_sub_label(&[405]), "#405 Récup. [S2]");
        assert_eq!(type_analysis_sub_label(&[407]), "#407 Précision [S1]");
        assert_eq!(
            type_analysis_sub_label(&[411]),
            "#411 Dgts Crit 1re attaque"
        );
        assert_eq!(type_analysis_sub_label(&[412]), "#412");
    }

    #[test]
    fn top3_for_style_merges_s3_s4_crit_dmg_ids() {
        let arts = vec![
            make_art(1, 1, vec![vec![402.0, 18.0]]),
            make_art(2, 1, vec![vec![403.0, 22.0]]),
            make_art(3, 1, vec![vec![410.0, 15.0]]),
            make_art(4, 1, vec![vec![402.0, 10.0], vec![403.0, 25.0]]),
            make_art(5, 2, vec![vec![410.0, 30.0]]), // autre type (Défense)
        ];

        let top3 = top3_for_style(&arts, 1, &[402, 403, 410]);
        assert_eq!(top3[0], (25.0, "25%".to_string(), None));
        assert_eq!(top3[1], (22.0, "22%".to_string(), None));
        assert_eq!(top3[2], (18.0, "18%".to_string(), None));
    }

    #[test]
    fn top3_for_attribute_filters_element_and_main_stat_and_merges_group_ids() {
        let mut arts = vec![
            make_art(1, 1, vec![vec![402.0, 18.0]]),
            make_art(2, 1, vec![vec![402.0, 20.0], vec![403.0, 25.0]]),
            make_art(3, 1, vec![vec![410.0, 22.0]]),
            make_art(4, 1, vec![vec![403.0, 40.0]]),
            make_art(5, 1, vec![vec![403.0, 30.0]]),
        ];
        arts[0].element = 1;
        arts[1].element = 1;
        arts[2].element = 1;
        arts[3].element = 2;
        arts[4].element = 1;
        arts[4].main = vec![100, 1000];
        let top3 = top3_for_attribute(&arts, 1, 101, &[402, 403, 410]);
        assert_eq!(top3[0], (25.0, "25%".to_string(), None));
        assert_eq!(top3[1], (22.0, "22%".to_string(), None));
        assert_eq!(top3[2], (18.0, "18%".to_string(), None));
    }

    #[test]
    fn grouped_analysis_keeps_the_threshold_of_the_effect_with_the_top_value() {
        let mut artifact = make_art(1, 1, vec![vec![300.0, 18.0], vec![305.0, 22.0]]);
        artifact.element = 1;
        let top3 = top3_for_attribute(&[artifact], 1, 101, &[300, 305]);
        assert_eq!(top3[0], (22.0, "22%".to_string(), Some(21.0)));
    }
}
