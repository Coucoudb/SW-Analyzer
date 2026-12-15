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

// ---------------------------------------------------------------------------
// Artefacts
// ---------------------------------------------------------------------------


/// Seuils de coloration verte des sous-effets d'artefact, par ID.
/// Ajouter une entrée ici pour activer un seuil dans les tableaux d'analyse.
const ARTIFACT_SUB_EFFECT_GREEN_THRESHOLDS: &[(i32, f64)] = &[
    (200, 53.0),
    (201, 53.0),
    (202, 53.0),
    (203, 27.0),
    (204, 17.0),
    (205, 17.0),
    (206, 21.0),
    (207, 27.0),
    (208, 13.0),
    (209, 13.0),
    (210, 13.0),
    (211, 12.0),
    (212, 17.0),
    (213, 12.0),
    (214, 13.0),
    (215, 29.0),
    (216, 21.0),
    (217, 21.0),
    (218, 0.9),
    (219, 13.0),
    (220, 13.0),
    (221, 150.0),
    (222, 21.0),
    (223, 45.0),
    (224, 13.0),
    (225, 13.0),
    (226, 17.0),
    (300, 17.0),
    (301, 17.0),
    (302, 17.0),
    (303, 17.0),
    (304, 17.0),
    (305, 21.0),
    (306, 21.0),
    (307, 21.0),
    (308, 21.0),
    (309, 21.0),
    (400, 21.0),
    (401, 21.0),
    (402, 21.0),
    (403, 21.0),
    (404, 21.0),
    (405, 21.0),
    (406, 21.0),
    (407, 21.0),
    (408, 21.0),
    (409, 21.0),
    (410, 21.0),
    (411, 21.0),
];
/// Seuil de coloration verte d'un sous-effet, ou `None` si aucun seuil n'est défini.
pub fn artifact_sub_effect_green_threshold(id: i32) -> Option<f64> {
    ARTIFACT_SUB_EFFECT_GREEN_THRESHOLDS
        .iter()
        .find_map(|&(sub_id, threshold)| (sub_id == id).then_some(threshold))
}


/// Libellé de l'effet **principal** d'un artefact (`pri_effect[0]`).
pub fn artifact_main_effect_label(id: i32) -> &'static str {
    match id {
        100 => "PV +",
        101 => "ATQ +",
        102 => "DÉF +",
        _ => "Effet principal inconnu",
    }
}

/// Indique si l'ID de sous-effet d'artefact représente une valeur en pourcentage.
/// Basé sur les IDs documentés dans [`mechanics::artifacts`](../../mechanics/src/artifacts.rs).
pub fn artifact_sub_is_pct(id: i32) -> bool {
    matches!(
        id,
        // Stats en %
        202 | 204 | 206 | 208 | 209 | 210
        // Dégâts / conditions en %
        | 214 | 218 | 219 | 220 | 221 | 222 | 223 | 224 | 226
        // Dégâts élémentaires en %
        | 300
            ..=309
        // Dégâts crit / récup en %
        | 400 | 401 | 404 | 407
    )
}

/// Libellé d'un **sous-effet** d'artefact (`sec_effects[i][0]`).
///
/// Source : swcalc.cz "Artifacts" + observations sur exports SWEX réels.
pub fn artifact_sub_effect_label(id: i32) -> &'static str {
    match id {
        200 => "ATQ+ prop. PV perdus",
        201 => "DEF+ prop. PV perdus",
        202 => "VIT+ prop. PV perdus",
        203 => "VIT+ sous eff. d'inc.",
        204 => "Eff. renforcement ATQ",
        205 => "Eff. renforcement DEF",
        206 => "Effet aug. VIT",
        207 => "Eff. renforcement TCC",
        208 => "Dgts contre-attaque",
        209 => "Dgts d'att. conjointe",
        210 => "Dgts de bombe",
        211 => "Eff. renforcement renvoi de dgts",
        212 => "Dgts Coups dévastateurs",
        213 => "Dgts reçus sous eff. d'inc.",
        214 => "Dgts Crit reçus",
        215 => "Drain de vie",
        216 => "PV après résurrection",
        217 => "Jge ATQ après résurrection",
        218 => "Dgts supp. des PV",
        219 => "Dgts supp. de l'ATQ",
        220 => "Dgts supp. de la DEF",
        221 => "Dgts supp. de la VIT",
        222 => "D.Crit suiv. bon état PV",
        223 => "D.Crit suiv. mauv. état PV",
        224 => "D.Crit comp cible unique pdt tour",
        225 => "Dgts de contre-attaque/attaque conjointe",
        226 => "Effet renforcement ATQ/DEF",
        300 => "Dgts infligés au Feu",
        301 => "Dgts infligés à l'Eau",
        302 => "Dgts infligés au Vent",
        303 => "Dgts infligés à Lum.",
        304 => "Dgts infligés aux Tén.",
        305 => "Dgts reçus du Feu",
        306 => "Dgts reçus de l'Eau",
        307 => "Dgts reçus du Vent",
        308 => "Dgts reçus de Lum.",
        309 => "Dgts reçus de Tén.",
        400 => "Dgts Crit [S1]",
        401 => "Dgts Crit [S2]",
        402 => "Dgts Crit [S3]",
        403 => "Dgts Crit [S4]",
        404 => "Récup. [S1]",
        405 => "Récup. [S2]",
        406 => "Récup. [S3]",
        407 => "Précision [S1]",
        408 => "Précision [S2]",
        409 => "Précision [S3]",
        410 => "Dgts Crit [S3/S4]",
        411 => "Dgts Crit 1re attaque",
        _ => "Effet d'artefact inconnu",
    }
}

/// Formate un sous-effet d'artefact : `#219 = 4% — Dgts reçus -%`.
///
/// La valeur est suffixée par `%` lorsque le libellé contient déjà `%`.
/// Si la valeur est un pourcentage inférieur à 1 % (ex. `0.3`), elle est
/// affichée avec 1 chiffre après la virgule (`0.3%`) au lieu d'être arrondie
/// à `0%`.
pub fn format_artifact_sub(id: i32, value: f64) -> String {
    let label = artifact_sub_effect_label(id);
    let is_pct = artifact_sub_is_pct(id) || label.contains('%');
    let value_str = if is_pct && value > 0.0 && value < 1.0 {
        format!("{:.1}", value)
    } else if is_pct && value.fract() != 0.0 {
        // Autres valeurs fractionnaires > 1 : 1 décimale aussi (ex. 4.5)
        format!("{:.1}", value)
    } else {
        format!("{}", value as i64)
    };
    format!(
        "#{} = {}{} — {}",
        id,
        value_str,
        if is_pct { "%" } else { "" },
        label
    )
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

/// Libellé de l'effet **principal** d'une relique (`pri_effect[0]`).
///
/// En main, seules les stats en pourcentage existent : `100/101/102` = PV%/ATQ%/DEF%.
pub fn relic_main_effect_label(id: i32) -> &'static str {
    match id {
        100 => "PV %",
        101 => "ATQ %",
        102 => "DEF %",
        _ => "Effet principal de relique inconnu",
    }
}

/// Libellé d'un **sous-effet** de relique (`sec_effect[0]`).
///
/// Les IDs `1-15` sont les effets spéciaux de relique (bonus de compétence,
/// conditions de début de combat, etc.).
pub fn relic_sub_effect_label(id: i32) -> &'static str {
    match id {
        1 => "Dgts infligés +1% de l'ATQ au début du combat",
        2 => "",
        3 => "Dgts infligés +1% du max des PV au début du combat",
        4 => "Dgts reçus -1M de l'ATQ au début du combat",
        5 => "Dgts reçus -1% de DEF au début du combat",
        6 => "Dgts reçus -1% du max des PV au début du combat",
        7 => "ATQ +2% de la VIT au début du combat",
        8..=15 => "Sous-effet de relique inconnu",
        _ => "Sous-effet de relique inconnu",
    }
}

/// Libellé du **type** de relique (`kind` / `type` dans SWEX).
///
/// Les types 1-6 sont les reliques « classiques » (Conquest, Resolute, …) ;
/// les autres valeurs (7-14+) retombent sur `Type #<n>`.
pub fn relic_type_label(kind: u8) -> String {
    match kind {
        1 => "Conquest".to_string(),
        2 => "Resolute".to_string(),
        3 => "Valiant".to_string(),
        4 => "Timeless".to_string(),
        5 => "Primal".to_string(),
        6 => "Restore".to_string(),
        other => format!("Type #{other}"),
    }
}

/// Indique si l'ID de sous-effet de relique représente une valeur en pourcentage.
///
/// Aucun des sous-effets 1-15 n'est un % : ce sont des valeurs brutes
/// (ex. `sec_effect: [4, 1500, 1]` = 1500 flat).
pub fn relic_sub_is_pct(_id: i32) -> bool {
    false
}

/// Indique si l'ID d'effet principal de relique représente une valeur en pourcentage.
/// Tous les effets principaux (100/101/102) sont en %.
pub fn relic_main_is_pct(_id: i32) -> bool {
    true
}

/// Formate un effet de relique générique (alias de [`format_relic_sub`]).
pub fn format_relic_effect(effect: &[i32]) -> String {
    format_relic_sub(effect)
}

/// Formate l'effet **principal** d'une relique : `#100 = 40% — PV %`.
pub fn format_relic_main(main: &[i32]) -> String {
    let id = main.first().copied().unwrap_or(0);
    let val = main.get(1).copied().unwrap_or(0);
    if id == 0 && val == 0 {
        return "—".to_string();
    }
    let label = relic_main_effect_label(id);
    let is_pct = relic_main_is_pct(id);
    format!(
        "#{} = {}{} — {}",
        id,
        val,
        if is_pct { "%" } else { "" },
        label
    )
}

/// Formate le **sous-effet** d'une relique : `#1 = 4% — Dgts infligés +1% de l'ATQ…`.
pub fn format_relic_sub(sub: &[i32]) -> String {
    let id = sub.first().copied().unwrap_or(0);
    let val = sub.get(1).copied().unwrap_or(0);
    if id == 0 && val == 0 {
        return "—".to_string();
    }
    let label = relic_sub_effect_label(id);
    let is_pct = relic_sub_is_pct(id);
    format!(
        "#{} = {}{} — {}",
        id,
        val,
        if is_pct { "%" } else { "" },
        label
    )
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn artifact_sub_effect_green_thresholds_are_configured_by_id() {
        assert_eq!(artifact_sub_effect_green_threshold(300), Some(17.0));
        assert_eq!(artifact_sub_effect_green_threshold(309), Some(21.0));
        assert_eq!(artifact_sub_effect_green_threshold(206), Some(21.0));
        assert_eq!(artifact_sub_effect_green_threshold(999), None);
    }

    #[test]
    fn artifact_sub_labels_known_ids() {
        assert_eq!(artifact_sub_effect_label(219), "Dgts supp. de l'ATQ");
        assert_eq!(artifact_sub_effect_label(223), "D.Crit suiv. mauv. état PV");
        assert_eq!(artifact_sub_effect_label(221), "Dgts supp. de la VIT");
        assert_eq!(artifact_sub_effect_label(222), "D.Crit suiv. bon état PV");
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
            format_artifact_sub(219, 4.0),
            "#219 = 4% — Dgts supp. de l'ATQ"
        );
        assert_eq!(
            format_artifact_sub(223, 15.0),
            "#223 = 15% — D.Crit suiv. mauv. état PV"
        );
        assert_eq!(
            format_artifact_sub(221, 101.0),
            "#221 = 101% — Dgts supp. de la VIT"
        );
        assert_eq!(
            format_artifact_sub(222, 6.0),
            "#222 = 6% — D.Crit suiv. bon état PV"
        );
    }

    #[test]
    fn format_artifact_sub_fractional_percent() {
        // Valeurs < 1% : affichées avec 1 décimale (ex. 0.3%)
        assert_eq!(
            format_artifact_sub(218, 0.3),
            "#218 = 0.3% — Dgts supp. des PV"
        );
        assert_eq!(
            format_artifact_sub(219, 0.5),
            "#219 = 0.5% — Dgts supp. de l'ATQ"
        );
        // Valeur fractionnaire > 1 : 1 décimale aussi
        assert_eq!(
            format_artifact_sub(219, 4.5),
            "#219 = 4.5% — Dgts supp. de l'ATQ"
        );
        // Valeur entière : affichée sans décimale
        assert_eq!(
            format_artifact_sub(219, 4.0),
            "#219 = 4% — Dgts supp. de l'ATQ"
        );
    }

    #[test]
    fn artifact_sub_is_pct_detection() {
        // Stats en %
        assert!(artifact_sub_is_pct(202)); // DEF %
        assert!(artifact_sub_is_pct(204)); // HP %
        assert!(artifact_sub_is_pct(206)); // CR %
        assert!(artifact_sub_is_pct(210)); // CD %
        // Dégâts élémentaires en %
        assert!(artifact_sub_is_pct(300));
        assert!(artifact_sub_is_pct(304));
        // Non-% : flat
        assert!(!artifact_sub_is_pct(201)); // SPD flat
        assert!(!artifact_sub_is_pct(205)); // ATK flat
        assert!(!artifact_sub_is_pct(213)); // HP flat
        assert!(!artifact_sub_is_pct(215)); // DEF flat
    }

    #[test]
    fn format_artifact_main_hp() {
        assert_eq!(format_artifact_main(&[100, 1500, 15, 0, 0]), "PV +1500");
        assert_eq!(format_artifact_main(&[101, 100]), "ATQ +100");
    }

    #[test]
    fn relic_main_labels() {
        assert_eq!(relic_main_effect_label(100), "PV %");
        assert_eq!(relic_main_effect_label(101), "ATQ %");
        assert_eq!(relic_main_effect_label(102), "DEF %");
        assert_eq!(relic_main_effect_label(999), "Effet principal de relique inconnu");
    }

    #[test]
    fn relic_sub_labels_1_to_7() {
        assert_eq!(relic_sub_effect_label(1), "Dgts infligés +1% de l'ATQ au début du combat");
        assert_eq!(relic_sub_effect_label(2), "");
        assert_eq!(relic_sub_effect_label(3), "Dgts infligés +1% du max des PV au début du combat");
        assert_eq!(relic_sub_effect_label(4), "Dgts reçus -1M de l'ATQ au début du combat");
        assert_eq!(relic_sub_effect_label(5), "Dgts reçus -1% de DEF au début du combat");
        assert_eq!(relic_sub_effect_label(6), "Dgts reçus -1% du max des PV au début du combat");
        assert_eq!(relic_sub_effect_label(7), "ATQ +2% de la VIT au début du combat");
        assert_eq!(relic_sub_effect_label(15), "Sous-effet de relique inconnu");
    }

    #[test]
    fn relic_type_labels_1_to_6_and_fallback() {
        assert_eq!(relic_type_label(1), "Conquest");
        assert_eq!(relic_type_label(2), "Resolute");
        assert_eq!(relic_type_label(3), "Valiant");
        assert_eq!(relic_type_label(4), "Timeless");
        assert_eq!(relic_type_label(5), "Primal");
        assert_eq!(relic_type_label(6), "Restore");
        // Types observés dans de vrais exports SWEX, au-delà de 6.
        assert_eq!(relic_type_label(14), "Type #14");
        assert_eq!(relic_type_label(0), "Type #0");
        assert_eq!(relic_type_label(99), "Type #99");
    }

    #[test]
    fn relic_sub_is_pct_is_always_false() {
        // Aucun sous-effet de relique n'est un % : ce sont des valeurs brutes.
        for id in 1..=15 {
            assert!(!relic_sub_is_pct(id), "id {id} ne doit pas être %");
        }
    }

    #[test]
    fn format_relic_main_and_sub() {
        // Main : toujours en % (100/101/102).
        assert_eq!(format_relic_main(&[100, 8]), "#100 = 8% — PV %");
        assert_eq!(format_relic_main(&[101, 7]), "#101 = 7% — ATQ %");
        assert_eq!(format_relic_main(&[102, 10]), "#102 = 10% — DEF %");
        assert_eq!(format_relic_main(&[0, 0]), "—");
        assert_eq!(format_relic_main(&[]), "—");
        // Sous-effets : valeurs brutes, jamais de % (exemples issus d'un vrai SWEX).
        assert_eq!(
            format_relic_sub(&[14, 250, 2]),
            "#14 = 250 — Sous-effet de relique inconnu"
        );
        assert_eq!(
            format_relic_sub(&[4, 1500, 1]),
            "#4 = 1500 — Dgts reçus -1M de l'ATQ au début du combat"
        );
        assert_eq!(
            format_relic_sub(&[3, 27000, 1]),
            "#3 = 27000 — Dgts infligés +1% du max des PV au début du combat"
        );
        assert_eq!(
            format_relic_sub(&[1, 2000, 1]),
            "#1 = 2000 — Dgts infligés +1% de l'ATQ au début du combat"
        );
        assert_eq!(
            format_relic_sub(&[6, 18000, 1]),
            "#6 = 18000 — Dgts reçus -1% du max des PV au début du combat"
        );
        assert_eq!(
            format_relic_sub(&[5, 1500, 1]),
            "#5 = 1500 — Dgts reçus -1% de DEF au début du combat"
        );
        assert_eq!(format_relic_sub(&[0, 0]), "—");
        assert_eq!(format_relic_sub(&[]), "—");
    }

    #[test]
    fn format_relic_effect_delegates_to_sub() {
        assert_eq!(format_relic_effect(&[2, 20]), "#2 = 20 — ");
        assert_eq!(
            format_relic_effect(&[1, 2000]),
            "#1 = 2000 — Dgts infligés +1% de l'ATQ au début du combat"
        );
        assert_eq!(format_relic_effect(&[0, 0]), "—");
        assert_eq!(format_relic_effect(&[]), "—");
    }
}
