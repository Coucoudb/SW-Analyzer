//! Écran Box : liste des monstres du joueur, filtrables par élément et par
//! étoiles natives (depuis le bestiaire, pas les étoiles courantes).
//! Chaque carte est cliquable et ouvre la page détaillée du monstre.

use leptos::prelude::*;
use model::Monster;

use super::helpers::{element_label, monster_image_url, monster_name, native_stars};
use crate::state::{AppState, Screen};

#[component]
pub fn BoxScreen(state: AppState) -> impl IntoView {
    let bx = state.box_;
    let filter_element = RwSignal::new(0u8); // 0 = tous
    let filter_stars = RwSignal::new(0u8); // 0 = toutes
    let filter_name = RwSignal::new(String::new()); // recherche par nom
    let screen = state.screen;

    view! {
        <section>
            <h2>"Box — monstres"</h2>
            <div class="filter-bar">
                <label>"Recherche "
                    <input type="search" placeholder="Nom du monstre…"
                        on:input=move |ev| {
                            filter_name.set(event_target_value(&ev));
                        } />
                </label>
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
                let fn_ = filter_name.get();
                let fn_lower = fn_.to_lowercase();
                // Star filter compares against the STATIC `base_stars` from the
                // bestiary entry — NOT the current `m.stars`, which may be higher
                // after evolution / awakening / upgrade during gameplay.
                let mut monster_counts: std::collections::HashMap<u32, (Monster, usize)> =
                    std::collections::HashMap::new();
                for m in b.monsters.iter() {
                    let base = data::bestiary_entry(m.master_id)
                        .map(|e| e.base_stars)
                        .unwrap_or(0);
                    let name = monster_name(m);
                    if (fe == 0 || u8::from(m.element) == fe)
                        && (fs == 0 || base == fs)
                        && (fn_.is_empty() || name.to_lowercase().contains(&fn_lower))
                    {
                        let entry = monster_counts.entry(m.master_id).or_insert((m.clone(), 0));
                        entry.1 += 1;
                    }
                }
                let mut monsters: Vec<(Monster, usize)> =
                    monster_counts.into_iter().map(|(_, (m, c))| (m, c)).collect();
                monsters.sort_by_key(|(m, _)| m.master_id);
                let total = b.monsters.len();
                let distinct = monsters.len();
                view! {
                    <p class="muted">{distinct} " / " {total} " monstres"</p>
                    <div class="grid monsters">
                        <For
                            each=move || monsters.clone()
                            key=|(m, _)| m.master_id
                            children=move |(m, count)| {
                                let master_id = m.master_id;
                                let name = monster_name(&m);
                                let el = m.element;
                                let ns = native_stars(&m);
                                let img_url = monster_image_url(m.master_id);
                                let img_alt = name.clone();
                                let el_label = element_label(el);
                                let stars: String = (0..ns).map(|_| "★").collect();
                                view! {
                                    <button type="button" class="monster-card"
                                        on:click=move |_| {
                                            screen.set(Screen::MonsterDetail { master_id });
                                        }>
                                        {move || img_url.as_ref().map(|u| view! {
                                            <img src=u.clone()
                                                 alt=img_alt.clone()
                                                 class="monster-img"/>
                                        })}
                                        <div class="card-header">
                                            <div style="display:flex; flex-direction:column;">
                                                <div class="name-row">
                                                    <strong class="name">{name}</strong>
                                                    {if count > 1 { view! { <span class="monster-count">"x" {count}</span> }.into_any() } else { view! {}.into_any() }}
                                                    <span class=move || format!("element element-{}", u8::from(el))>{el_label}</span>
                                                </div>
                                                <div class="stars">
                                                    {stars} <span class="muted">{ns}"★"</span>
                                                </div>
                                                <div class="muted">
                                                    "#" {master_id}
                                                </div>
                                            </div>
                                        </div>
                                    </button>
                                }
                            }
                        />
                    </div>
                }.into_any()
            }}
        </section>
    }
}
