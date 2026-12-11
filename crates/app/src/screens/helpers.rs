//! Fonctions de formatage partagées entre tous les écrans (UI en français,
//! conformément aux conventions du projet).

use leptos::prelude::*;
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
    let pct = matches!(
        StatType::from(typ),
        StatType::HpPct | StatType::AtkPct | StatType::DefPct | StatType::CritRate | StatType::CritDmg | StatType::Resist | StatType::Accuracy
    );
    format!("+{} {}{}", value, stat_label(typ), if pct { "%" } else { "" })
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
