//! Écran Reliques : liste des reliques du joueur avec leurs effets et leur
//! propriétaire.

use leptos::prelude::*;
use model::Relic;

use super::helpers::monster_name;
use crate::state::AppState;

#[component]
pub fn RelicsScreen(state: AppState) -> impl IntoView {
    let bx = state.box_;
    view! {
        <section>
            <h2>"Reliques"</h2>
            {move || {
                let Some(b) = bx.get() else { return view! { <p>"Aucun export chargé."</p> }.into_any() };
                let relics: Vec<Relic> = b.relics.clone();
                let total = relics.len();
                view! {
                    <p style="color:#666">{total} " reliques"</p>
                    <table style="border-collapse:collapse; width:100%; font-size:0.85rem;">
                        <thead>
                            <tr style="text-align:left; border-bottom:2px solid #ccc;">
                                <th>"ID"</th><th>"Type"</th><th>"Niv."</th><th>"Principale"</th><th>"Secondaire"</th><th>"Sur"</th>
                            </tr>
                        </thead>
                        <tbody>
                        <For
                            each=move || relics.clone()
                            key=|r| r.id
                            children=move |r| {
                                let owner = r.equipped_on.and_then(|uid| b.monster(uid)).map(|m| monster_name(m)).unwrap_or_else(|| "—".into());
                                let main = format!("#{} = {}", r.main.first().copied().unwrap_or(0), r.main.get(1).copied().unwrap_or(0));
                                let sub = format!("#{} = {}", r.sub.first().copied().unwrap_or(0), r.sub.get(1).copied().unwrap_or(0));
                                view! {
                                    <tr style="border-bottom:1px solid #eee;">
                                        <td><code style="font-size:0.75rem">{r.id}</code></td>
                                        <td>{r.kind}</td>
                                        <td>"+" {r.level}</td>
                                        <td>{main}</td>
                                        <td>{sub}</td>
                                        <td>{owner}</td>
                                    </tr>
                                }
                            }
                        />
                        </tbody>
                    </table>
                }.into_any()
            }}
        </section>
    }
}
