//! Écran Box : liste des monstres du joueur, filtrables par élément et par
//! étoiles natives (depuis le bestiaire, pas les étoiles courantes).

use leptos::prelude::*;
use model::Monster;

use super::helpers::{element_color, element_label, monster_image_url, monster_name, native_stars};
use crate::state::AppState;

#[component]
pub fn BoxScreen(state: AppState) -> impl IntoView {
    let bx = state.box_;
    let filter_element = RwSignal::new(0u8); // 0 = tous
    let filter_stars = RwSignal::new(0u8); // 0 = toutes

    view! {
        <section>
            <h2>"Box — monstres"</h2>
            <div style="display:flex; gap:1rem; flex-wrap:wrap; margin-bottom:1rem; align-items:end;">
                <label>"Élément "
                    <select on:change=move |ev| {
                        let v = event_target_value(&ev);
                        filter_element.set(v.parse().unwrap_or(0));
                    }>
                        <option value="0">"Tous"</option>
                        <option value="1">"Eau"</option>
                        <option value="2">"Feu"</option>
                        <option value="3">"Vent"</option>
                        <option value="4">"Lumière"</option>
                        <option value="5">"Ténèbres"</option>
                    </select>
                </label>
                <label>"Étoiles "
                    <select on:change=move |ev| {
                        let v = event_target_value(&ev);
                        filter_stars.set(v.parse().unwrap_or(0));
                    }>
                        <option value="0">"Toutes"</option>
                        <option value="5">"5★"</option>
                        <option value="4">"4★"</option>
                        <option value="3">"3★"</option>
                        <option value="2">"2★"</option>
                        <option value="1">"1★"</option>
                    </select>
                </label>
            </div>
            {move || {
                let Some(b) = bx.get() else { return view! { <p>"Aucun export chargé."</p> }.into_any() };
                let fe = filter_element.get();
                let fs = filter_stars.get();
                // Star filter compares against the STATIC `base_stars` from the
                // bestiary entry — NOT the current `m.stars`, which may be higher
                // after evolution / awakening / upgrade during gameplay.
                let mut monsters: Vec<Monster> = b.monsters.iter()
                    .filter(|m| {
                        let base = data::bestiary_entry(m.master_id)
                            .map(|e| e.base_stars)
                            .unwrap_or(0);
                        (fe == 0 || u8::from(m.element) == fe) && (fs == 0 || base == fs)
                    })
                    .cloned()
                    .collect();
                monsters.sort_by_key(|m| m.master_id);
                let total = b.monsters.len();
                view! {
                    <p style="color:#666">{monsters.len()} " / " {total} " monstres"</p>
                    <div style="display:grid; grid-template-columns: repeat(auto-fill, minmax(260px, 1fr)); gap:0.75rem;">
                        <For
                            each=move || monsters.clone()
                            key=|m| m.unit_id
                            children=move |m| {
                                let name = monster_name(&m);
                                let el = m.element;
                                let ns = native_stars(&m);
                                let img_url = monster_image_url(m.master_id);
                                let img_alt = name.clone();
                                let stars_txt = if ns == m.stars {
                                    format!("{}★", ns)
                                } else {
                                    format!("{}★ nat. → {}★", ns, m.stars)
                                };
                                let runes: Vec<&model::Rune> = b.runes.iter().filter(|r| r.equipped_on == Some(m.unit_id)).collect();
                                view! {
                                    <div style="border:1px solid #ddd; border-radius:8px; padding:0.75rem;">
                                        <div style="display:flex; gap:0.6rem; align-items:center;">
                                            {move || img_url.as_ref().map(|u| view! {
                                                <img src=u.clone()
                                                     alt=img_alt.clone()
                                                     style="width:56px; height:56px; object-fit:contain; image-rendering:auto; flex-shrink:0;"/>
                                            })}
                                            <div style="display:flex; flex-direction:column;">
                                                <div style="display:flex; justify-content:space-between; gap:0.5rem;">
                                                    <strong>{name}</strong>
                                                    <span style=move || format!("color:{}; font-weight:bold", element_color(el))>{element_label(el)}</span>
                                                </div>
                                        <div style="color:#666; font-size:0.85rem;">
                                            {stars_txt} " — niv. " {m.level} " — #" {m.master_id}
                                        </div>
                                        <div style="font-size:0.85rem; margin-top:0.25rem;">
                                            "PV " {m.hp} " · ATQ " {m.atk} " · DÉF " {m.def} " · VIT " {m.spd}<br/>
                                            "TC " {m.crit_rate} "% · DC " {m.crit_dmg} "% · RÉS " {m.resist} "% · PRÉ " {m.accuracy} "%"
                                        </div>
                                        <div style="font-size:0.8rem; color:#555; margin-top:0.25rem;">
                                            {runes.len()} " runes équipées, " {m.artifact_ids.len()} " artefacts, " {m.relic_ids.len()} " relique(s)"
                                        </div>
                                        </div>
                                    </div>
                                    </div>
                                }
                            }
                        />
                    </div>
                }.into_any()
            }}
        </section>
    }
}
