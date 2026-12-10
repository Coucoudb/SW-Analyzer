//! Dictionnaires de signification des IDs d'effets SWEX.
//!
//! Deux familles d'IDs coexistent dans les exports SWEX :
//! - **Artefacts** : effet principal `100/101/102` (PV/ATQ/DÉF plat) et
//!   sous-effets `200+` (stats, conditions, dégâts élémentaires).
//! - **Reliques** : effet principal et secondaire utilisent les IDs de stats
//!   de runes `1-12` (comme [`model::StatType`]), auxquels s'ajoutent des
//!   IDs spéciaux de reliques (`300+` pour les bonus de compétence, etc.).
//!
//! Chaque fonction retourne un libellé court en français ; l'ID inconnu
//! retombe sur `"Effet #<id>"` pour ne jamais masquer l'information brute.

use model::StatType;

// ---------------------------------------------------------------------------
// Artefacts
// ---------------------------------------------------------------------------

/// Libellé de l'effet **principal** d'un artefact (`pri_effect[0]`).
pub fn artifact_main_effect_label(id: i32) -> &'static str {
    match id {
        100 => "PV +",
        101 => "ATQ +",
        102 => "DÉF +",
        _ => "Effet principal inconnu",
    }
}

/// Libellé d'un **sous-effet** d'artefact (`sec_effects[i][0]`).
///
/// Source : swcalc.cz "Artifacts" + observations sur exports SWEX réels.
pub fn artifact_sub_effect_label(id: i32) -> &'static str {
    match id {
        // --- Stats directes ---
        201 => "VIT +",
        202 => "DÉF +%",
        204 => "PV +%",
        205 => "ATQ +",
        206 => "Taux de crit +%",
        208 => "Résistance +%",
        209 => "Précision +%",
        210 => "Dégâts de crit +%",
        212 => "VIT +%",
        213 => "PV +",
        215 => "DÉF +",
        221 => "ATQ + (proportionnelle)",
        // --- Conditions : PV pleins / bas ---
        200 => "ATQ +% si PV pleins",
        203 => "PV +% (conditionnel)",
        207 => "Dégâts +% (conditionnel)",
        220 => "Taux de crit +% si PV bas",
        222 => "Dégâts de crit +% si PV bas",
        // --- Conditions : incapacités ---
        214 => "ATQ +% sous incapacité",
        216 => "PV +% sous incapacité",
        217 => "Taux de crit +% sous incapacité",
        223 => "Résistance +% sous incapacité",
        224 => "Précision +% sous incapacité",
        225 => "VIT + sous incapacité",
        226 => "Dégâts +% sous incapacité",
        // --- Dégâts / survie ---
        218 => "Dégâts des compétences +%",
        219 => "Dégâts reçus -%",
        227 => "Dégâts reçus -% (élémentaire)",
        211 => "Soins reçus +%",
        // --- Bonus élémentaires offensifs (300-304) ---
        300 => "Dégâts Feu +%",
        301 => "Dégâts Eau +%",
        302 => "Dégâts Vent +%",
        303 => "Dégâts Lumière +%",
        304 => "Dégâts Ténèbres +%",
        // --- Réduction dégâts élémentaires (310-314) ---
        310 => "Dégâts reçus Feu -%",
        311 => "Dégâts reçus Eau -%",
        312 => "Dégâts reçus Vent -%",
        313 => "Dégâts reçus Lumière -%",
        314 => "Dégâts reçus Ténèbres -%",
        _ => "Effet d'artefact inconnu",
    }
}

/// Formate un sous-effet d'artefact : `#219 = 4 — Dégâts reçus -4 %`.
///
/// La valeur est suffixée par `%` lorsque le libellé contient déjà `%` ou
/// lorsque l'ID est connu pour être un pourcentage.
pub fn format_artifact_sub(id: i32, value: i32) -> String {
    let label = artifact_sub_effect_label(id);
    let is_pct = label.contains('%');
    format!("#{} = {}{} — {}", id, value, if is_pct { "%" } else { "" }, label)
}

/// Formate l'effet principal d'un artefact : `PV +1500` ou `#xxx = v — …`.
pub fn format_artifact_main(main: &[i32]) -> String {
    let id = main.first().copied().unwrap_or(0);
    let val = main.get(1).copied().unwrap_or(0);
    match id {
        100 => format!("PV +{val}"),
        101 => format!("ATQ +{val}"),
        102 => format!("DÉF +{val}"),
        _ => format!("#{} = {} — {}", id, val, artifact_main_effect_label(id)),
    }
}

// ---------------------------------------------------------------------------
// Reliques
// ---------------------------------------------------------------------------

/// Libellé d'un effet de relique. Les IDs `1-12` sont les stats de base
/// (identiques aux runes, cf. [`StatType`]) ; les IDs `300+` sont des bonus
/// de compétence propres aux reliques.
pub fn relic_effect_label(id: i32) -> &'static str {
    match id {
        // Stats de base (mêmes IDs que les runes)
        1 => "PV +",
        2 => "PV +%",
        3 => "ATQ +",
        4 => "ATQ +%",
        5 => "DÉF +",
        6 => "DÉF +%",
        8 => "VIT +",
        9 => "Taux de crit +%",
        10 => "Dégâts de crit +%",
        11 => "Résistance +%",
        12 => "Précision +%",
        // Bonus de compétence de relique (exemples observés)
        300 => "Dégâts compétence 1 +%",
        301 => "Dégâts compétence 2 +%",
        302 => "Dégâts compétence 3 +%",
        303 => "Dégâts compétence 4 +%",
        310 => "Soins compétence +%",
        311 => "VIT alliée +% (combat)",
        320 => "Dégâts reçus -%",
        321 => "PV récupérés au tour +%",
        330 => "Effet de contrôle +% (étourdissement)",
        331 => "Effet de contrôle +% (sleep)",
        332 => "Effet de contrôle +% (freeze)",
        _ => "Effet de relique inconnu",
    }
}

/// Indique si l'ID de relique représente une valeur en pourcentage.
pub fn relic_effect_is_pct(id: i32) -> bool {
    matches!(StatType::from(id as u8), t if t.is_percent()) || (300..=399).contains(&id)
}

/// Formate un effet de relique : `#2 = 20% — PV +%`.
pub fn format_relic_effect(effect: &[i32]) -> String {
    let id = effect.first().copied().unwrap_or(0);
    let val = effect.get(1).copied().unwrap_or(0);
    if id == 0 && val == 0 {
        return "—".to_string();
    }
    let label = relic_effect_label(id);
    let is_pct = relic_effect_is_pct(id);
    format!("#{} = {}{} — {}", id, val, if is_pct { "%" } else { "" }, label)
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn artifact_sub_labels_known_ids() {
        assert_eq!(artifact_sub_effect_label(219), "Dégâts reçus -%");
        assert_eq!(artifact_sub_effect_label(223), "Résistance +% sous incapacité");
        assert_eq!(artifact_sub_effect_label(221), "ATQ + (proportionnelle)");
        assert_eq!(artifact_sub_effect_label(222), "Dégâts de crit +% si PV bas");
    }

    #[test]
    fn artifact_main_labels() {
        assert_eq!(artifact_main_effect_label(100), "PV +");
        assert_eq!(artifact_main_effect_label(101), "ATQ +");
        assert_eq!(artifact_main_effect_label(102), "DÉF +");
    }

    #[test]
    fn format_artifact_sub_example_from_user() {
        // L'exemple de l'utilisateur : #219 = 4, #223 = 15, #221 = 101, #222 = 6
        assert_eq!(
            format_artifact_sub(219, 4),
            "#219 = 4% — Dégâts reçus -%"
        );
        assert_eq!(
            format_artifact_sub(223, 15),
            "#223 = 15% — Résistance +% sous incapacité"
        );
        assert_eq!(
            format_artifact_sub(221, 101),
            "#221 = 101 — ATQ + (proportionnelle)"
        );
        assert_eq!(
            format_artifact_sub(222, 6),
            "#222 = 6% — Dégâts de crit +% si PV bas"
        );
    }

    #[test]
    fn format_artifact_main_hp() {
        assert_eq!(format_artifact_main(&[100, 1500, 15, 0, 0]), "PV +1500");
        assert_eq!(format_artifact_main(&[101, 100]), "ATQ +100");
    }

    #[test]
    fn relic_labels_stats_and_special() {
        assert_eq!(relic_effect_label(2), "PV +%");
        assert_eq!(relic_effect_label(8), "VIT +");
        assert!(relic_effect_is_pct(2));
        assert!(!relic_effect_is_pct(1));
        assert!(!relic_effect_is_pct(8));
    }

    #[test]
    fn format_relic_effect_full() {
        assert_eq!(format_relic_effect(&[2, 20]), "#2 = 20% — PV +%");
        assert_eq!(format_relic_effect(&[8, 12]), "#8 = 12 — VIT +");
        assert_eq!(format_relic_effect(&[0, 0]), "—");
        assert_eq!(format_relic_effect(&[]), "—");
    }
}
