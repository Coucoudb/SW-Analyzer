//! Fonctions de formatage partagées entre tous les écrans (UI en français,
//! conformément aux conventions du projet).

use leptos::prelude::*;
use mechanics::{GrindTier, grind_tier};
use model::{Element, Monster, RuneSet, StatType};

/// Onglet « Inventaire / Analyse » partagé par les écrans Runes et Artefacts.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum InventoryTab {
    #[default]
    Inventaire,
    Analyse,
}

impl InventoryTab {
    pub fn label(self) -> &'static str {
        match self {
            InventoryTab::Inventaire => "Inventaire",
            InventoryTab::Analyse => "Analyse",
        }
    }

    pub fn all() -> &'static [InventoryTab] {
        &[InventoryTab::Inventaire, InventoryTab::Analyse]
    }
}

/// Style d'un bouton d'onglet : mis en évidence s'il est actif (même rendu
/// que dans l'écran Runes : onglets « en onglets » avec bordure basse).
pub fn tab_style(active: bool) -> &'static str {
    if active {
        "background:#2b6cb0; color:#fff; border:1px solid #2b6cb0; border-radius:6px 6px 0 0; padding:0.4rem 1rem; cursor:pointer;"
    } else {
        "background:#fff; color:#2b6cb0; border:1px solid #2b6cb0; border-bottom:none; border-radius:6px 6px 0 0; padding:0.4rem 1rem; cursor:pointer;"
    }
}

/// Barre d'onglets Inventaire / Analyse, identique sur tous les écrans
/// d'inventaire (Runes, Artefacts, …).
pub fn inventory_tab_bar(tab: RwSignal<InventoryTab>) -> impl IntoView {
    view! {
        <div style="display:flex; gap:0.25rem; border-bottom:2px solid #2b6cb0; margin-bottom:1rem;">
            {InventoryTab::all().iter().map(|&t| {
                view! {
                    <button style=move || tab_style(tab.get() == t)
                        on:click=move |_| tab.set(t)>
                        {t.label()}
                    </button>
                }
            }).collect_view()}
        </div>
    }
}

pub fn element_label(e: Element) -> &'static str {
    match e {
        Element::Water => "Eau",
        Element::Fire => "Feu",
        Element::Wind => "Vent",
        Element::Light => "Lumière",
        Element::Dark => "Ténèbres",
        Element::Other(_) => "?",
    }
}

pub fn element_color(e: Element) -> &'static str {
    match e {
        Element::Water => "#2b7de9",
        Element::Fire => "#e04b2b",
        Element::Wind => "#3fae6a",
        Element::Light => "#c9a227",
        Element::Dark => "#7b4bd0",
        Element::Other(_) => "#888",
    }
}

pub fn set_label(s: RuneSet) -> &'static str {
    match s {
        RuneSet::Energy => "Énergie",
        RuneSet::Guard => "Gardien",
        RuneSet::Swift => "Rapide",
        RuneSet::Blade => "Lame",
        RuneSet::Rage => "Rage",
        RuneSet::Focus => "Focus",
        RuneSet::Endure => "Endurance",
        RuneSet::Fatal => "Fatal",
        RuneSet::Despair => "Désespoir",
        RuneSet::Vampire => "Vampire",
        RuneSet::Violent => "Violent",
        RuneSet::Nemesis => "Némésis",
        RuneSet::Will => "Volonté",
        RuneSet::Shield => "Bouclier",
        RuneSet::Revenge => "Revanche",
        RuneSet::Destroy => "Destruction",
        RuneSet::Fight => "Combat",
        RuneSet::Determination => "Détermination",
        RuneSet::Enhance => "Amélioration",
        RuneSet::Accuracy => "Précision",
        RuneSet::Tolerance => "Tolérance",
        RuneSet::Intangible => "Intangible",
        RuneSet::Fight2 => "Combat II",
        RuneSet::Other(_) => "Autre",
    }
}

pub fn stat_label(t: u8) -> &'static str {
    match StatType::from(t) {
        StatType::HpFlat | StatType::HpPct => "PV",
        StatType::AtkFlat | StatType::AtkPct => "ATQ",
        StatType::DefFlat | StatType::DefPct => "DEF",
        StatType::Spd => "VIT",
        StatType::CritRate => "TC",
        StatType::CritDmg => "DC",
        StatType::Resist => "RES",
        StatType::Accuracy => "ACC",
        StatType::Other(_) => "?",
    }
}

/// Format an effect as `+12 VIT` / `+8% ATQ`.
pub fn effect_label(typ: u8, value: i32) -> String {
    let pct = StatType::from(typ).is_percent();
    format!("+{} {}{}", value, stat_label(typ), if pct { "%" } else { "" })
}

/// Format a rune **substat** (`sec_eff` element) including its grindstone bonus
/// and gem indicator, matching what other tools display:
/// - `[2, 8, 0, 9]` → `+8 PV% +9`
/// - `[4, 11, 1, 6, 8]` → `+11 ATQ% +6 ⟲ 3` (gemmée : `value=11` inclut la
///   gemme, `gem=8` est la valeur d'origine, donc la gemme a ajouté `11-8=3`,
///   affichée avec le symbole `⟲ xxx`)
/// - `[8, 20, 0, 5]` → `+20 VIT +5`
/// - no grind (`grind == 0`) → plain [`effect_label`] (e.g. `+13 DEF%`).
///
/// `innate == 1` signifie que la ligne a été modifiée par une gemme/un
/// enchantement : dans l'export SWEX, `value` contient déjà la valeur totale
/// (base + gemme) et `gem` la valeur d'origine, donc la part ajoutée par la
/// gemme est `value - gem`, affichée `⟲ xxx`.
pub fn sub_effect_label(typ: u8, value: i32, innate: u8, grind: u8, gem: i32) -> String {
    let mut s = effect_label(typ, value);
    if grind > 0 {
        s.push_str(&format!(" +{grind}"));
    }
    let gem_delta = if innate == 1 && gem > 0 { value - gem } else { 0 };
    if gem_delta > 0 {
        s.push_str(&format!(" ⟲ {gem_delta}"));
    }
    s
}

/// Couleur associée à la rareté d'une meule (grindstone) :
/// bleu pour magique, violet pour héroïque, orange pour légendaire.
/// Retourne `None` quand il n'y a pas de meule (`grind == 0`).
pub fn grind_color(typ: u8, grind: u8) -> Option<&'static str> {
    match grind_tier(typ, grind)? {
        GrindTier::Magic => Some("#2b6cb0"),     // bleu
        GrindTier::Heroic => Some("#805ad5"),    // violet
        GrindTier::Legendary => Some("#ed8b16"), // orange
    }
}

/// Vue d'une sous-stat de rune avec le bonus de meule coloré selon sa rareté
/// (bleu = magique, violet = héroïque, orange = légendaire) et la part de
/// gemme affichée `⟲ xxx`, par ex. `+8 PV% ` + `+9` en couleur + ` ⟲ 3`.
///
/// `gem_suggestion` vaut `Some(gain)` quand cette sous-stat est celle qu'il
/// faut gemmer pour gagner le plus d'efficience : on affiche alors
/// `⟲ +xx` (gain en points d'efficience) à la place du `⟲ xxx` de gemme
/// appliquée.
///
/// Quand il n'y a ni meule ni gemme (ni suggestion), retourne un simple texte
/// identique à [`effect_label`].
pub fn sub_effect_view(
    typ: u8,
    value: i32,
    innate: u8,
    grind: u8,
    gem: i32,
    gem_suggestion: Option<f64>,
) -> AnyView {
    let base = effect_label(typ, value);
    let gem_delta = if innate == 1 && gem > 0 { value - gem } else { 0 };
    // La suggestion de gemme (⟲ +xx) a priorité sur la gemme déjà appliquée.
    let suggestion = gem_suggestion.map(|g| format!(" ⟲ +{}", (g * 10.0).round() as i64 / 10));
    if grind > 0 {
        let color = grind_color(typ, grind).unwrap_or("#2b6cb0");
        if let Some(s) = &suggestion {
            return view! {
                <span style="white-space:nowrap;">
                    {base}
                    " "
                    <span style=format!("color:{color}; font-weight:600;")>{"+"}{grind}</span>
                    <span style="color:#0f766e; font-weight:600;">{s.clone()}</span>
                </span>
            }
            .into_any();
        }
        if gem_delta > 0 {
            view! {
                <span style="white-space:nowrap;">
                    {base}
                    " "
                    <span style=format!("color:{color}; font-weight:600;")>{"+"}{grind}</span>
                    <span style="color:#666;">{" ⟲ "}{gem_delta}</span>
                </span>
            }
            .into_any()
        } else {
            view! {
                <span style="white-space:nowrap;">
                    {base}
                    " "
                    <span style=format!("color:{color}; font-weight:600;")>{"+"}{grind}</span>
                </span>
            }
            .into_any()
        }
    } else if let Some(s) = &suggestion {
        view! {
            <span style="white-space:nowrap;">
                {base}
                <span style="color:#0f766e; font-weight:600;">{s.clone()}</span>
            </span>
        }
        .into_any()
    } else if gem_delta > 0 {
        view! {
            <span style="white-space:nowrap;">
                {base}
                <span style="color:#666;">{" ⟲ "}{gem_delta}</span>
            </span>
        }
        .into_any()
    } else {
        view! { <span style="white-space:nowrap;">{base}</span> }.into_any()
    }
}

/// Légende des couleurs affichée en haut du tableau des runes :
/// bleu = meule magique, violet = héroïque, orange = légendaire,
/// ⟲ = stat à gemmer pour le max d'efficience.
pub fn grind_legend() -> impl IntoView {
    view! {
        <div style="display:flex; gap:1.2rem; flex-wrap:wrap; font-size:0.8rem; color:#444; margin-bottom:0.4rem;">
            <span><span style="color:#2b6cb0; font-weight:700;">"+x"</span>" meule magique (bleu)"</span>
            <span><span style="color:#805ad5; font-weight:700;">"+x"</span>" meule héroïque (violet)"</span>
            <span><span style="color:#ed8b16; font-weight:700;">"+x"</span>" meule légendaire (orange)"</span>
            <span><span style="color:#0f766e; font-weight:700;">"⟲ +xx"</span>" stat à gemmer (max d'efficience)"</span>
        </div>
    }
}

/// Monster display name: bestiary name if known, else `Monstre #master_id`.
pub fn monster_name(m: &Monster) -> String {
    data::bestiary_entry(m.master_id)
        .map(|b| b.name.clone())
        .unwrap_or_else(|| format!("Monstre #{}", m.master_id))
}

/// Natural star grade (base rarity at summoning) of a monster, from the
/// bestiary. Falls back to the current star grade if the family is unknown.
pub fn native_stars(m: &Monster) -> u8 {
    data::bestiary_entry(m.master_id)
        .map(|e| e.base_stars)
        .unwrap_or(m.stars)
}

/// URL locale de l'icône d'un monstre (`/monsters/<image_filename>`, servie
/// en statique depuis `dist/` — téléchargée par `scripts/download_monster_images.py`).
/// Returns `None` when the bestiary entry has no image filename.
pub fn monster_image_url(master_id: u32) -> Option<String> {
    data::monster_image_url(master_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sub_effect_label_shows_grind_like_other_tools() {
        // Exemples de l'utilisateur : [2, 8, 0, 9] → "+8 PV% +9"
        assert_eq!(sub_effect_label(2, 8, 0, 9, 0), "+8 PV% +9");
        // [4, 11, 1, 6, 8] → gemmée + meule : value=11 inclut la gemme (origine 8),
        // la part de gemme est 11-8=3, affichée "⟲ 3"
        assert_eq!(sub_effect_label(4, 11, 1, 6, 8), "+11 ATQ% +6 ⟲ 3");
        // [8, 20, 0, 5] → flat VIT + meule
        assert_eq!(sub_effect_label(8, 20, 0, 5, 0), "+20 VIT +5");
        // [6, 13, 0, 7] → DEF% + meule
        assert_eq!(sub_effect_label(6, 13, 0, 7, 0), "+13 DEF% +7");
    }

    #[test]
    fn sub_effect_label_without_grind_or_gem_is_plain() {
        assert_eq!(sub_effect_label(6, 13, 0, 0, 0), "+13 DEF%");
        // gemme seule, sans meule : ⟲ xxx
        assert_eq!(sub_effect_label(8, 20, 1, 0, 15), "+20 VIT ⟲ 5");
        assert_eq!(sub_effect_label(1, 2448, 0, 0, 0), "+2448 PV");
    }

    #[test]
    fn grind_color_matches_rarity_thresholds() {
        use mechanics::GrindTier;
        // Pas de meule → pas de couleur
        assert_eq!(grind_color(2, 0), None);
        // PV% (typ 2) : héroïque = 7, légendaire = 10
        assert_eq!(grind_color(2, 5), Some("#2b6cb0")); // magique = bleu
        assert_eq!(grind_color(2, 7), Some("#805ad5")); // héroïque = violet
        assert_eq!(grind_color(2, 10), Some("#ed8b16")); // légendaire = orange
        // Cohérence avec grind_tier
        assert_eq!(
            grind_color(8, 5).is_some(),
            matches!(mechanics::grind_tier(8, 5), Some(GrindTier::Legendary))
        );
    }
}
