//! Écran détaillé d'un monstre de la box : aperçu, stats de base et
//! compétences issues du bestiaire embarqué (`data/bestiary.json`).
//! Atteinte en cliquant sur une carte de l'écran Box.

use leptos::prelude::*;
use model::Element;

use super::helpers::{element_color, element_label};
use crate::state::{AppState, Screen};

/// Libellé d'un emplacement de compétence : `S1`, `S2`, `S3` ou `Passive`.
fn skill_slot_label(slot: i32, passive: bool) -> &'static str {
    if passive {
        "Passive"
    } else {
        match slot {
            1 => "S1",
            2 => "S2",
            3 => "S3",
            _ => "Compétence",
        }
    }
}

#[component]
pub fn MonsterDetailScreen(state: AppState, master_id: u32) -> impl IntoView {
    let entry = data::bestiary_entry(master_id);

    view! {
        <section>
            <div style="display:flex; gap:0.5rem; align-items:center; margin-bottom:1rem; flex-wrap:wrap;">
                <button type="button" class="btn btn-outline btn-sm"
                    on:click=move |_| { state.screen.set(Screen::Box); }
                >
                    "← Retour à la Box"
                </button>
            </div>
            {move || {
                let Some(e) = entry else {
                    return view! {
                        <p>"Monstre #" {master_id} " introuvable dans le bestiaire."</p>
                    }.into_any();
                };

                let name: &str = &e.name;
                let element = Element::from(e.element);
                let el_label = element_label(element);
                let el_color = element_color(element);
                let ns = e.base_stars;
                let stars: String = (0..ns).map(|_| "★").collect();

                let skills: Vec<&data::BestiarySkill> = e
                    .skill_ids
                    .iter()
                    .filter_map(|sid| data::Bestiary::global().skill(*sid))
                    .collect();

                view! {
                    <h2>"Monstre — " {name}</h2>

                    <div class="card"
                        style="display:flex; gap:1rem; align-items:flex-start; flex-wrap:wrap;">
                        {e.image_filename.as_ref().map(|f| view! {
                            <img src=format!("/monsters/{f}") alt=name class="monster-img"/>
                        })}
                        <div style="flex:1; min-width:200px; display:flex; flex-direction:column; gap:0.25rem;">
                            <h3>{name}</h3>
                            <p>
                                <span style=format!("color:{el_color}; font-weight:700")>{el_label}</span>
                                " • " {stars} <span class="muted">{ns}"★" " native"</span>
                            </p>
                            <p class="muted">
                                "ID bestiaire : " <code>{e.master_id}</code>
                            </p>
                        </div>
                    </div>

                    <div class="card">
                        <h3>"Stats de base (bestiary)"</h3>
                        <table class="compact">
                            <tbody>
                                <tr>
                                    <td>"PV"</td>
                                    <td class="value">{e.base_hp}</td>
                                    <td>" → " {e.max_lvl_hp}</td>
                                </tr>
                                <tr>
                                    <td>"ATQ"</td>
                                    <td class="value">{e.base_attack}</td>
                                    <td>" → " {e.max_lvl_attack}</td>
                                </tr>
                                <tr>
                                    <td>"DÉF"</td>
                                    <td class="value">{e.base_defense}</td>
                                    <td>" → " {e.max_lvl_defense}</td>
                                </tr>
                                <tr>
                                    <td>"VIT"</td>
                                    <td class="value">{e.base_speed}</td>
                                    <td></td>
                                </tr>
                                <tr>
                                    <td>"TC"</td>
                                    <td class="value">{e.base_crit_rate}</td>
                                    <td>" %"</td>
                                </tr>
                                <tr>
                                    <td>"DC"</td>
                                    <td class="value">{e.base_crit_dmg}</td>
                                    <td>" %"</td>
                                </tr>
                                <tr>
                                    <td>"RÉS"</td>
                                    <td class="value">{e.base_resist}</td>
                                    <td>" %"</td>
                                </tr>
                                <tr>
                                    <td>"PRÉ"</td>
                                    <td class="value">{e.base_accuracy}</td>
                                    <td>" %"</td>
                                </tr>
                            </tbody>
                        </table>
                        <p class="muted" style="margin-top:0.5rem;">
                            "Valeurs au niveau 1 du bestiary ; la colonne de droite indique la valeur au niveau max pour la rareté native."
                        </p>
                    </div>

                    {if !skills.is_empty() {
                        view! {
                            <div class="card">
                                <h3>"Compétences (bestiary)"</h3>
                                <div class="skill-list">
                                    {skills.iter().map(|s| {
                                        let slot_label = skill_slot_label(s.slot, s.passive);
                                        let cooldown = s
                                            .cooltime
                                            .map(|c| format!(" (recharge {c})"))
                                            .unwrap_or_default();
                                        let multiplier = s.multiplier.as_deref().unwrap_or("");
                                        view! {
                                            <div class="skill-card">
                                                <div class="skill-header">
                                                    <strong>{slot_label} " — " {s.name.clone()}</strong>
                                                    {if !cooldown.is_empty() {
                                                        view! { <span class="muted">{cooldown}</span> }.into_any()
                                                    } else {
                                                        view! {}.into_any()
                                                    }}
                                                </div>
                                                {if !s.description.is_empty() {
                                                    view! {
                                                        <p class="skill-desc">{s.description.clone()}</p>
                                                    }.into_any()
                                                } else {
                                                    view! {}.into_any()
                                                }}
                                                {if !s.levelup.is_empty() {
                                                    view! {
                                                        <div class="skill-section">
                                                            <span class="skill-section-title">"Level-up Progress"</span>
                                                            <ul class="skill-levelup">
                                                                {s.levelup.iter().map(|bonus| {
                                                                    view! { <li>{bonus.clone()}</li> }
                                                                }).collect_view()}
                                                            </ul>
                                                        </div>
                                                    }.into_any()
                                                } else {
                                                    view! {}.into_any()
                                                }}
                                                {if !s.effects.is_empty() {
                                                    view! {
                                                        <div class="skill-section">
                                                            <span class="skill-section-title">"Skill effects"</span>
                                                            <ul class="skill-effects">
                                                                {s.effects.iter().map(|eff| {
                                                                    view! { <li>{eff.clone()}</li> }
                                                                }).collect_view()}
                                                            </ul>
                                                        </div>
                                                    }.into_any()
                                                } else {
                                                    view! {}.into_any()
                                                }}
                                                {if !multiplier.is_empty() {
                                                    view! {
                                                        <div class="skill-formula">
                                                            <span class="skill-section-title">"Multiplier Formula"</span>
                                                            <code>{multiplier}</code>
                                                        </div>
                                                    }.into_any()
                                                } else {
                                                    view! {}.into_any()
                                                }}
                                            </div>
                                        }
                                    }).collect_view()}
                                </div>
                            </div>
                        }.into_any()
                    } else {
                        view! {}.into_any()
                    }}

                    {if let Some(ls) = &e.leader_skill {
                        view! {
                            <div class="card">
                                <h3>"Bonus de chef"</h3>
                                <p>"{ls.attribute.clone()} +" {ls.amount} "% (" {ls.area.clone()} ")"</p>
                            </div>
                        }.into_any()
                    } else {
                        view! {}.into_any()
                    }}
                }.into_any()
            }}
        </section>
    }
}
