//! Écran Profil : informations du joueur, ressources et résumé de la box.
//! Toutes les données viennent du [`model::PlayerBox`] importé.

use leptos::prelude::*;
use std::collections::HashSet;

use crate::state::AppState;

fn fmt_ts(ts: i64) -> String {
    // SWEX `tvalue` is a Unix timestamp (UTC).
    if ts <= 0 {
        return "-".into();
    }
    let secs = ts % 86_400;
    let days = ts / 86_400;
    // Civil-from-days (Howard Hinnant's algorithm) to avoid chrono dep.
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02} UTC",
        y,
        m,
        d,
        secs / 3600,
        (secs % 3600) / 60,
        secs % 60
    )
}

#[component]
pub fn ProfilScreen(state: AppState) -> impl IntoView {
    let bx = state.box_;
    view! {
        <section>
            <h2>"Profil du joueur"</h2>
            {move || bx.get().map(|b| {
                let w = b.wizard.clone();
                view! {
                    <div style="display:grid; grid-template-columns: repeat(auto-fit, minmax(220px, 1fr)); gap:1rem;">
                        <div style="border:1px solid #ddd; border-radius:8px; padding:1rem;">
                            <h3 style="margin-top:0">{w.wizard_name.clone()}</h3>
                            <p>"ID invocateur : " <code>{w.wizard_id}</code></p>
                            <p>"Niveau : " <strong>{w.wizard_level}</strong> " (" {w.experience} " XP)"</p>
                            <p>"Dernière connexion : " {w.wizard_last_login.clone()}
                                " (" {w.wizard_last_country.clone()} "/" {w.wizard_last_lang.clone()} ")"</p>
                            <p>"Export du : " {fmt_ts(b.export_time)}</p>
                        </div>
                        <div style="border:1px solid #ddd; border-radius:8px; padding:1rem;">
                            <h3 style="margin-top:0">"Ressources"</h3>
                            <p>"Mana : " <strong>{w.wizard_mana}</strong></p>
                            <p>"Cristaux : " <strong>{w.wizard_crystal}</strong>
                                " (+" {w.wizard_crystal_paid} " payants)"</p>
                            <p>"Énergie : " {w.wizard_energy} "/" {w.energy_max}
                                " — arène : " {w.arena_energy} "/" {w.arena_energy_max}</p>
                            <p>"Points sociaux : " {w.social_point_current} "/" {w.social_point_max}</p>
                            <p>"Points d'honneur : " {w.honor_point} " — points de guilde : " {w.guild_point}</p>
                        </div>
                        <div style="border:1px solid #ddd; border-radius:8px; padding:1rem;">
                            <h3 style="margin-top:0">"Box"</h3>
                            <p>"Monstres : " <strong>{b.monsters.len()}</strong></p>
                            <p>"Runes : " <strong>{b.runes.len()}</strong>
                                " (" {b.free_runes().count()} " libres)"</p>
                            <p>"Artefacts : " <strong>{b.artifacts.len()}</strong></p>
                            <p>"Reliques : " <strong>{b.relics.iter().map(|r| r.id).collect::<HashSet<_>>().len()}</strong></p>
                        </div>
                    </div>
                }
            })}
        </section>
    }
}
