//! Écran Optimiseur (étape 5) : constituer une team de 1-4 monstres, choisir
//! celui à optimiser, définir les sets de runes + stats minimales, lancer le
//! calcul dans un worker dédié **sans bloquer l'UI**,
//! parcourir les top-N builds, inspecter un build en détail et locker ses
//! runes avant de passer au membre suivant.

use std::sync::Arc;

use leptos::prelude::*;
use model::{Monster, RuneSet, StatType};
use optimizer::{MinStats, OptimizeParams, SetRequirement, SortKey};

use super::helpers::{GemMarker, element_color, element_label, monster_name, set_label, stat_label, sub_effect_view};
use crate::state::AppState;
use crate::team::{OptimizationStatus, OptimizerConfig, OptimizerState};
use crate::worker::{cancel_optimization, run_optimization};

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// All selectable rune sets, with their piece count for the bonus.
const SET_CHOICES: &[(RuneSet, &str, u8)] = &[
    (RuneSet::Violent, "Violent", 4),
    (RuneSet::Swift, "Vif", 4),
    (RuneSet::Despair, "Désespoir", 4),
    (RuneSet::Rage, "Rage", 4),
    (RuneSet::Vampire, "Vampire", 4),
    (RuneSet::Fatal, "Fatal", 4),
    (RuneSet::Blade, "Lame", 2),
    (RuneSet::Energy, "Énergie", 2),
    (RuneSet::Guard, "Garde", 2),
    (RuneSet::Focus, "Focus", 2),
    (RuneSet::Endure, "Endurance", 2),
    (RuneSet::Shield, "Bouclier", 2),
    (RuneSet::Will, "Volonté", 2),
    (RuneSet::Nemesis, "Némésis", 2),
];

/// Options available for a SET dropdown at position `slot_idx` (0-based),
/// given the sets already chosen in the previous slots. A 4-piece set chosen
/// earlier forbids other 4-piece sets later (only 2-piece sets remain).
fn set_options_for_slot(slot_idx: usize, chosen: &[Option<RuneSet>]) -> Vec<(RuneSet, String)> {
    let used_pieces: u8 = chosen[..slot_idx]
        .iter()
        .flatten()
        .map(|s| s.pieces_for_bonus())
        .sum();
    let remaining = 6u8.saturating_sub(used_pieces);
    SET_CHOICES
        .iter()
        .filter(|(_, _, pieces)| *pieces <= remaining)
        .map(|(s, name, pieces)| (*s, format!("{name} ({pieces})")))
        .collect()
}

/// Parse a skill multiplier string like `"3.8*{ATK} + 30"` into a single
/// ATK multiplier (flat additions and secondary terms are ignored).
fn parse_multiplier(s: &str) -> f64 {
    let s = s.trim();
    if s.is_empty() {
        return 0.0;
    }
    if let Some(star) = s.find('*') {
        if let Ok(m) = s[..star].trim().parse::<f64>() {
            return m;
        }
    }
    0.0
}

/// Bestiary skill display label (the `name` field is private in `data`).
fn skill_name(sid: u32) -> String {
    format!("Skill #{sid}")
}

/// Base stats (no runes) of a monster from the bestiary at its current level.
fn base_stats_of(m: &Monster) -> mechanics::Stats {
    use mechanics::stats::BaseStats;
    if let Some(e) = data::bestiary_entry(m.master_id) {
        let b = BaseStats::at_level(
            e.base_hp,
            e.max_lvl_hp,
            e.base_attack,
            e.max_lvl_attack,
            e.base_defense,
            e.max_lvl_defense,
            e.base_speed,
            e.base_crit_rate,
            e.base_crit_dmg,
            e.base_resist,
            e.base_accuracy,
            e.base_stars,
            m.stars,
            m.level,
        );
        mechanics::Stats {
            hp: b.hp,
            atk: b.atk,
            def: b.def,
            spd: b.spd,
            crit_rate: b.crit_rate,
            crit_dmg: b.crit_dmg,
            resist: b.resist,
            accuracy: b.accuracy,
        }
    } else {
        mechanics::Stats {
            hp: m.hp,
            atk: m.atk,
            def: m.def,
            spd: m.spd,
            crit_rate: m.crit_rate,
            crit_dmg: m.crit_dmg,
            resist: m.resist,
            accuracy: m.accuracy,
        }
    }
}

/// Damage multiplier of a monster's skill slot (0-based), from the bestiary.
fn skill_multiplier(m: &Monster, slot: usize) -> f64 {
    let entry = match data::bestiary_entry(m.master_id) {
        Some(e) => e,
        None => return 3.8,
    };
    let b = data::Bestiary::global();
    let Some(&sid) = entry.skill_ids.get(slot) else {
        return 3.8;
    };
    let Some(s) = b.skill(sid) else { return 3.8 };
    let mult = s.multiplier.clone().unwrap_or_default();
    let m = parse_multiplier(&mult);
    if m > 0.0 { m } else { 3.8 }
}

fn pct_suffix(typ: u8) -> &'static str {
    if StatType::from(typ).is_percent() {
        "%"
    } else {
        ""
    }
}

fn stat_row(label: &str, base: i32, final_: i32) -> impl IntoView {
    let delta = final_ - base;
    let sign = if delta >= 0 { "+" } else { "" };
    let delta_txt = format!("{sign}{delta}");
    let delta_class = if delta >= 0 { "delta-positive" } else { "delta-negative" };
    view! {
        <tr>
            <td class="stat-cell">{label}</td>
            <td class="stat-cell value">{base}</td>
            <td class="stat-cell value">{final_}</td>
            <td class=delta_class>{delta_txt}</td>
        </tr>
    }
}

fn stats_table(base: mechanics::Stats, final_: mechanics::Stats) -> impl IntoView {
    view! {
        <table class="table compact">
            <thead>
                <tr class="border-bottom-2">
                    <th class="stat-cell">"Stat"</th>
                    <th class="stat-cell value">"Base"</th>
                    <th class="stat-cell value">"Final"</th>
                    <th class="stat-cell value">"+Runes"</th>
                </tr>
            </thead>
            <tbody>
                {stat_row("PV", base.hp, final_.hp)}
                {stat_row("ATQ", base.atk, final_.atk)}
                {stat_row("DÉF", base.def, final_.def)}
                {stat_row("VIT", base.spd, final_.spd)}
                {stat_row("TCC", base.crit_rate, final_.crit_rate)}
                {stat_row("DCC", base.crit_dmg, final_.crit_dmg)}
                {stat_row("PRÉ", base.accuracy, final_.accuracy)}
                {stat_row("RÉS", base.resist, final_.resist)}
            </tbody>
        </table>
    }
}

/// A small numeric input bound to a signal, used for the min-stats form.
fn min_field(label: &'static str, sig: RwSignal<i32>) -> impl IntoView {
    view! {
        <label class="form-label">
            {label}
            <input type="number"
                prop:value=move || sig.get().to_string()
                on:input=move |ev| {
                    sig.set(event_target_value(&ev).parse().unwrap_or(0));
                } />
        </label>
    }
}

// ---------------------------------------------------------------------------
// Sub-components (take owned state clones so closures stay FnMut)
// ---------------------------------------------------------------------------

#[component]
fn TeamBar(state: AppState, open_picker: RwSignal<bool>) -> impl IntoView {
    let opt = state.opt.clone();
    let bx = state.box_;
    view! {
        {move || {
            let team = opt.team.get();
            let active = opt.active.get();
            let locked = opt.locked_rune_ids.get();
            let buttons: Vec<_> = team.iter().enumerate().map(|(i, m)| {
                let is_active = i == active;
                let name = bx.get()
                    .and_then(|b| b.monster(m.unit_id).map(|mm| monster_name(mm)))
                    .unwrap_or_else(|| format!("#{}", m.master_id));
                let st = if is_active { "team-chip active" } else { "team-chip" };
                let locked_badge = if m.locked_build.is_some() { " 🔒" } else { "" };
                let label = format!("{}{}", name, locked_badge);
                let opt2 = opt.clone();
                view! {
                    <button
                        class={st}
                        on:click=move |_| opt2.select_member(i)
                    >
                        {label}
                    </button>
                }
            }).collect();
            let remove_buttons: Vec<_> = team.iter().enumerate().map(|(i, _)| {
                let opt2 = opt.clone();
                view! {
                    <button
                        class="team-chip remove"
                        title="Retirer de la team"
                        on:click=move |_| opt2.remove_member(i)
                    >"✕"</button>
                }
            }).collect();
            let can_add = team.len() < 4;
            let op = open_picker;
            view! {
                <div class="team-bar">
                    <strong>"Team (" {team.len()} "/4) :"</strong>
                    {buttons}
                    <button
                        class="btn btn-outline add-member"
                        disabled=!can_add
                        on:click=move |_| op.set(true)
                    >"+ Ajouter un champion"</button>
                    <span class="muted">
                        {locked.len()} " runes lockées"
                    </span>
                    {remove_buttons}
                </div>
            }
        }}
    }
}

#[component]
fn MonsterPicker(state: AppState, open: RwSignal<bool>) -> impl IntoView {
    let opt = state.opt.clone();
    let bx = state.box_;
    let filter = RwSignal::new(String::new());
    view! {
        {move || {
            if !open.get() {
                return view! { <span/> }.into_any();
            }
            let Some(b) = bx.get() else { return view! { <span/> }.into_any() };
            let f = filter.get().to_lowercase();
            let team_ids: Vec<u64> = opt.team.get().iter().map(|m| m.unit_id).collect();
            let candidates: Vec<Monster> = b.monsters.iter()
                .filter(|m| !team_ids.contains(&m.unit_id))
                .filter(|m| {
                    if f.is_empty() {
                        return true;
                    }
                    monster_name(m).to_lowercase().contains(&f)
                        || format!("{}", m.master_id).contains(&f)
                })
                .take(200)
                .cloned()
                .collect();
            let cards: Vec<_> = candidates.iter().map(|m| {
                let name = monster_name(m);
                let el = m.element;
                let uid = m.unit_id;
                let mid = m.master_id;
                let stars = m.stars;
                let level = m.level;
                let opt2 = opt.clone();
                let op = open;
                view! {
                        <button
                            class="picker-card"
                            on:click=move |_| {
                                opt2.add_member(uid, mid);
                                op.set(false);
                            }
                        >
                            <strong>{name}</strong><br/>
                            <span class=move || format!("element element-{}", u8::from(el))>{element_label(el)}</span>
                            <span class="muted"> {stars} "★ niv. " {level}</span>
                        </button>
                }
            }).collect();
            view! {
                <div class="modal-overlay"
                    on:click=move |_| open.set(false)>
                    <div class="modal"
                        on:click=|ev| ev.stop_propagation()>
                        <h3 style="margin-top:0;">"Choisir un champion"</h3>
                        <input
                            type="text"
                            placeholder="Filtrer par nom ou id..."
                            class="form-input"
                            on:input=move |ev| filter.set(event_target_value(&ev))
                        />
                        <div class="picker-grid">
                            {cards}
                        </div>
                    </div>
                </div>
            }.into_any()
        }}
    }
}

/// Active member panel: base stats, constraints form, results, detail.
#[component]
fn ActiveMemberPanel(state: AppState) -> impl IntoView {
    let opt = state.opt.clone();
    let cancel_opt = opt.clone();
    let bx = state.box_;

    // Form signals.
    let set1: RwSignal<Option<RuneSet>> = RwSignal::new(None);
    let set2: RwSignal<Option<RuneSet>> = RwSignal::new(None);
    let set3: RwSignal<Option<RuneSet>> = RwSignal::new(None);
    let min_hp = RwSignal::new(0i32);
    let min_atk = RwSignal::new(0i32);
    let min_def = RwSignal::new(0i32);
    let min_spd = RwSignal::new(0i32);
    let min_cr = RwSignal::new(0i32);
    let min_cd = RwSignal::new(0i32);
    let min_acc = RwSignal::new(0i32);
    let min_res = RwSignal::new(0i32);
    let top_n: RwSignal<String> = RwSignal::new("50".to_string());
    let sort_key: RwSignal<u8> = RwSignal::new(SortKey::Damage as u8);
    let skill_slot: RwSignal<usize> = RwSignal::new(0);

    view! {
        {move || {
            let cancel_opt = cancel_opt.clone();
            let team = opt.team.get();
            let active = opt.active.get();
            if team.is_empty() {
                return view! {
                    <p class="muted">"Ajoutez un champion à la team pour commencer l'optimisation."</p>
                }.into_any();
            }
            let Some(member) = team.get(active).cloned() else {
                return view! { <p>"Aucun champion sélectionné."</p> }.into_any();
            };
            let Some(b) = bx.get() else {
                return view! { <p>"Aucun export chargé."</p> }.into_any();
            };
            let Some(m) = b.monster(member.unit_id).cloned() else {
                return view! { <p>"Champion introuvable."</p> }.into_any();
            };
            let name = monster_name(&m);
            let el = m.element;
            let elc = element_color(el);
            let ell = element_label(el);
            let base = base_stats_of(&m);
            let mult = skill_multiplier(&m, skill_slot.get());
            let locked = member.locked_build.is_some();

            // Build the 3 SET dropdowns. Options of SET2/SET3 depend on what
            // is chosen before (a 4pc set in SET1 forbids 4pc sets in SET2/3).
            let mk_set_dropdown = |label: &'static str,
                                   sig: RwSignal<Option<RuneSet>>,
                                   _others: (RwSignal<Option<RuneSet>>, RwSignal<Option<RuneSet>>)| {
                let lbl = label;
                view! {
                    <label style="font-size:0.85rem;">
                        {lbl}
                        <select style="display:block; margin-top:0.15rem;"
                            on:change=move |ev| {
                                let v = event_target_value(&ev);
                                sig.set(if v.is_empty() { None } else { v.parse::<u8>().ok().map(RuneSet::from) });
                            }
                        >
                            <option value="">"— (aucun) —"</option>
                            {move || {
                                let idx = if lbl == "SET1" { 0 } else if lbl == "SET2" { 1 } else { 2 };
                                let chosen = [set1.get(), set2.get(), set3.get()];
                                set_options_for_slot(idx, &chosen).into_iter().map(|(s, name)| {
                                    let v = u8::from(s).to_string();
                                    let selected = sig.get() == Some(s);
                                    view! { <option value={v.to_string()} selected=selected>{name}</option> }
                                }).collect::<Vec<_>>()
                            }}
                        </select>
                    </label>
                }
            };
            let set_dropdowns = vec![
                mk_set_dropdown("SET1", set1, (set2, set3)),
                mk_set_dropdown("SET2", set2, (set1, set3)),
                mk_set_dropdown("SET3", set3, (set1, set2)),
            ];

            // Skill options.
            let skill_opts: Vec<AnyView> = data::bestiary_entry(m.master_id)
                .map(|e| e.skill_ids.iter().enumerate().map(|(i, &sid)| {
                    let label = skill_name(sid);
                    let selected = i == skill_slot.get();
                    let v = i.to_string();
                    view! { <option value=v selected=selected>{label}</option> }.into_any()
                }).collect())
                .unwrap_or_else(|| vec![view! { <option value="0" selected=true>"S1"</option> }.into_any()]);

            // Clone handles for the run button closure.
            let opt_run = opt.clone();
            let bx_run = bx;
            let _unit_id = member.unit_id;
            let m_run = m.clone();
            let min_hp_r = min_hp; let min_atk_r = min_atk; let min_def_r = min_def;
            let min_spd_r = min_spd; let min_cr_r = min_cr; let min_cd_r = min_cd;
            let min_acc_r = min_acc; let min_res_r = min_res;
            let set1_r = set1; let set2_r = set2; let set3_r = set3;
            let top_n_r = top_n; let sort_key_r = sort_key;
            let skill_slot_r = skill_slot;

            view! {
                <div>
                    // ----- Monster header + base stats -----
                    <div class="card">
                        <h3 style="margin-top:0;">
                            {name}
                            <span class=move || format!("element element-{}", u8::from(el)) style="margin-left:0.5rem; font-size:0.9rem;">{ell}</span>
                            <span class="muted" style="font-size:0.85rem;">
                                " — " {m.stars} "★ niv. " {m.level} " — master #" {m.master_id}
                            </span>
                            {if locked { " 🔒 (build locké)" } else { "" }}
                        </h3>
                        <div style="display:flex; gap:2rem; flex-wrap:wrap;">
                            <div>
                                <strong>"Stats de base (sans runes) :"</strong>
                                {stats_table(base, base)}
                            </div>
                            <div>
                                <label>"Skill de référence pour DMG réel "
                                    <select on:change=move |ev| {
                                        skill_slot_r.set(event_target_value(&ev).parse().unwrap_or(0));
                                    }>
                                        {skill_opts}
                                    </select>
                                </label>
                                <p class="muted" style="font-size:0.85rem;">
                                    "Multiplicateur utilisé : " <code>{format!("{mult:.2}")}</code> " * ATQ"
                                </p>
                            </div>
                        </div>
                    </div>

                    // ----- Constraints form -----
                    <div class="card">
                        <h3 style="margin-top:0;">"Contraintes"</h3>
                        <div style="margin-bottom:0.75rem;">
                            <strong>"Sets de runes requis (SET1 → SET3) :"</strong>
                            <div style="display:flex; flex-wrap:wrap; gap:1rem; margin-top:0.3rem;">
                                {set_dropdowns}
                            </div>
                            <p class="muted" style="font-size:0.8rem;">
                                "SET1 4-pièces réserve 4 emplacements ; les SET suivants ne proposent alors que des sets 2-pièces. Laisser vide = aucun set imposé, l'optimiseur complète librement pour maximiser les stats."
                            </p>
                        </div>
                        <div class="grid">
                            {min_field("PV min", min_hp)}
                            {min_field("ATQ min", min_atk)}
                            {min_field("DÉF min", min_def)}
                            {min_field("VIT min", min_spd)}
                            {min_field("TCC min %", min_cr)}
                            {min_field("DCC min %", min_cd)}
                            {min_field("PRÉ min %", min_acc)}
                            {min_field("RÉS min %", min_res)}
                        </div>
                        <div class="filter-bar">
                            <label>"Top N "
                                <input type="number" min="1" max="500"
                                    prop:value=move || top_n.get()
                                    on:input=move |ev| top_n.set(event_target_value(&ev)) />
                            </label>
                            <label>"Trier par "
                                <select on:change=move |ev| {
                                    sort_key.set(event_target_value(&ev).parse().unwrap_or(8));
                                }>
                                    {SortKey::all().iter().map(|k| {
                                        let v = *k as u8;
                                        let selected = v == sort_key.get();
                                        let lbl = k.label();
                                        view! { <option value={v} selected=selected>{lbl}</option> }
                                    }).collect::<Vec<_>>()}
                                </select>
                            </label>
                            <button
                                class="btn btn-primary"
                                disabled=move || matches!(
                                    opt.status.get(),
                                    OptimizationStatus::Starting | OptimizationStatus::Running
                                )
                                on:click=move |_| {
                                    let Some(bx2) = bx_run.get() else { return };
                                    let base2 = base_stats_of(&m_run);
                                    let mult2 = skill_multiplier(&m_run, skill_slot_r.get());
                                    // SET1/SET2/SET3 -> requirements; empty = no constraint.
                                    let set_reqs: Vec<SetRequirement> = [set1_r.get(), set2_r.get(), set3_r.get()]
                                        .into_iter()
                                        .flatten()
                                        .map(|s| SetRequirement { set: s })
                                        .collect();
                                    // Filler pool: all sets (the engine picks freely for non-reserved slots).
                                    let sets: Vec<RuneSet> = Vec::new();
                                    let sort = match sort_key_r.get() {
                                        0 => SortKey::Hp, 1 => SortKey::Atk, 2 => SortKey::Def,
                                        3 => SortKey::Spd, 4 => SortKey::CritRate, 5 => SortKey::CritDmg,
                                        6 => SortKey::Accuracy, 7 => SortKey::Resist,
                                        _ => SortKey::Damage,
                                    };
                                    let params = OptimizeParams {
                                        base: base2,
                                        runes: bx2.runes.clone(),
                                        allowed_sets: sets,
                                        set_requirements: set_reqs,
                                        min: MinStats {
                                            hp: min_hp_r.get(),
                                            atk: min_atk_r.get(),
                                            def: min_def_r.get(),
                                            spd: min_spd_r.get(),
                                            crit_rate: min_cr_r.get(),
                                            crit_dmg: min_cd_r.get(),
                                            accuracy: min_acc_r.get(),
                                            resist: min_res_r.get(),
                                        },
                                        top_n: top_n_r.get().parse().unwrap_or(50).clamp(1, 500),
                                        sort,
                                        damage_multiplier: mult2,
                                        locked_rune_ids: opt_run.locked_rune_ids.get(),
                                    };
                                    opt_run.config.set(OptimizerConfig {
                                        set_slots: [set1_r.get(), set2_r.get(), set3_r.get()],
                                        min: params.min,
                                        top_n: params.top_n,
                                        sort: params.sort,
                                        damage_multiplier: params.damage_multiplier,
                                        damage_skill_slot: skill_slot_r.get(),
                                    });
                                    opt_run.status.set(OptimizationStatus::Starting);
                                    opt_run.error.set(None);
                                    // Step 5: launch the optimization in the background
                                    // using a dedicated Web Worker, UI stays responsive
                                    let opt_cb = opt_run.clone();
                                    run_optimization(
                                        params,
                                        opt_run.clone(),
                                        Arc::new(move |res| {
                                            match res {
                                                Ok(result) => {
                                                    opt_cb.results.set(result.builds);
                                                    opt_cb.selected.set(None);
                                                    opt_cb.results_page.set(0);
                                                    opt_cb.explored.set(result.explored_count);
                                                    opt_cb.elapsed_ms.set(result.elapsed_ms);
                                                    opt_cb.error.set(None);
                                                    opt_cb.status.set(OptimizationStatus::Succeeded);
                                                }
                                                Err(error) => {
                                                    opt_cb.error.set(Some(error));
                                                    opt_cb.status.set(OptimizationStatus::Failed);
                                                }
                                            }
                                        }),
                                    );
                                }
                            >
                                {move || if !opt.worker_ready.get() {
                                    "Initialisation du moteur…"
                                } else if matches!(
                                    opt.status.get(),
                                    OptimizationStatus::Starting | OptimizationStatus::Running
                                ) {
                                    "⏳ Calcul en cours…"
                                } else {
                                    "▶ Calculer"
                                }}
                            </button>
                            <button
                                class="btn btn-danger"
                                disabled=move || !matches!(
                                    opt.status.get(),
                                    OptimizationStatus::Starting | OptimizationStatus::Running
                                )
                                on:click=move |_| cancel_optimization(cancel_opt.clone())
                            >"Annuler"</button>
                        </div>
                        {move || opt.error.get().map(|e| view! {
                            <p class="error-msg">{e}</p>
                        })}
                        {move || {
                            let status = opt.status.get();
                            let ms = opt.elapsed_ms.get();
                            if !opt.worker_ready.get() {
                                view! {
                                    <p class="muted" style="font-size:0.85rem;">
                                        "Initialisation du moteur…"
                                    </p>
                                }.into_any()
                            } else if matches!(status, OptimizationStatus::Starting | OptimizationStatus::Running) {
                                view! {
                                    <div class="muted" style="font-size:0.85rem; margin-top:0.5rem;">
                                        <span class="spinner"></span>
                                        " Calcul dans un worker en arrière-plan — l'interface reste réactive…"
                                        <style>"@keyframes spin { to { transform: rotate(360deg); } }"</style>
                                    </div>
                                }.into_any()
                            } else if status == OptimizationStatus::Succeeded && ms > 0.0 {
                                view! {
                                    <p class="muted" style="font-size:0.8rem; margin-top:0.5rem;">
                                        "Dernier calcul : " {format!("{:.0} ms", ms)} " (dans un worker)"
                                    </p>
                                }.into_any()
                            } else {
                                view! { <span/> }.into_any()
                            }
                        }}
                    </div>

                    // ----- Results + detail -----
                    <ResultsPanel opt=opt.clone() base=base monster=m.clone() />
                </div>
            }.into_any()
        }}
    }
}

#[component]
fn ResultsPanel(opt: OptimizerState, base: mechanics::Stats, monster: Monster) -> impl IntoView {
    let _ = &monster;
    view! {
        {move || {
            let results = opt.results.get();
            if results.is_empty() {
                return view! { <span/> }.into_any();
            }
            let sort = opt.config.get().sort;
            let page_count = results.len().div_ceil(50);
            let page = opt.results_page.get().min(page_count.saturating_sub(1));
            let start = page * 50;
            let rows: Vec<_> = results.iter().enumerate().skip(start).take(50).map(|(pos, b)| {
                let opt2 = opt.clone();
                let sv = b.sort_value;
                let s = b.stats;
                let ok = b.satisfies_min;
                let _ids = b.rune_ids;
                view! {
                    <tr class="result-row cursor"
                        on:click=move |_| opt2.selected.set(Some(pos))>
                        <td>{pos + 1}</td>
                        <td>{format!("{sv:.0}")}</td>
                        <td>{s.hp}</td>
                        <td>{s.atk}</td>
                        <td>{s.def}</td>
                        <td>{s.spd}</td>
                        <td>{s.crit_rate}"%"</td>
                        <td>{s.crit_dmg}"%"</td>
                        <td>{s.accuracy}"%"</td>
                        <td>{s.resist}"%"</td>
                        <td class=if ok { "delta-positive" } else { "delta-negative" }>{if ok { "✓" } else { "✗" }}</td>
                    </tr>
                }
            }).collect();

            let detail = {
                let sel = opt.selected.get();
                let results = opt.results.get();
                match sel.and_then(|i| results.get(i)) {
                    Some(b) => {
                        let b = b.clone();
                        let b_stats = b.stats;
                        let rune_rows: Vec<_> = b.runes.iter().map(|r| {
                            let subs: Vec<AnyView> = r.subs.iter()
                                .map(|(t, v, g, innate)| sub_effect_view(*t, *v, *innate, *g, GemMarker::None))
                                .collect();
                            let main = format!("+{} {}{}", r.main_value, stat_label(r.main_typ), pct_suffix(r.main_typ));
                            let innate = if r.innate_typ > 0 {
                                format!("+{} {}{}", r.innate_value, stat_label(r.innate_typ), pct_suffix(r.innate_typ))
                            } else {
                                "—".to_string()
                            };
                            view! {
                                <tr class="border-bottom">
                                    <td>{r.slot}</td>
                                    <td>{set_label(r.set)}</td>
                                    <td>{r.stars}"★+"{r.level}</td>
                                    <td>{main}</td>
                                    <td>{innate}</td>
                                    <td>{subs.into_iter().map(|s| view! { <span class="sub-effect-item">{s}</span> }).collect_view()}</td>
                                </tr>
                            }
                        }).collect();
                        let sets_str = b.set_counts.iter()
                            .map(|(s, c)| format!("{}×{}", set_label(*s), c))
                            .collect::<Vec<_>>()
                            .join(", ");
                        let opt2 = opt.clone();
                            view! {
                                <div class="detail-panel">
                                    <h3 style="margin-top:0;">"Détail du build"</h3>
                                    {stats_table(base, b_stats)}
                                    <h4>"Sets actifs"</h4>
                                    <p class="muted" style="font-size:0.85rem;">{sets_str}</p>
                                    <h4>"Runes (par slot)"</h4>
                                    <table class="table">
                                        <thead>
                                            <tr class="text-align-left border-bottom">
                                                <th>"Slot"</th><th>"Set"</th><th>"★/niv"</th><th>"Principale"</th><th>"Innate"</th><th>"Sous-stats"</th>
                                            </tr>
                                        </thead>
                                        <tbody>{rune_rows}</tbody>
                                    </table>
                                    <button
                                        class="btn btn-primary"
                                        style="margin-top:0.75rem;"
                                        on:click=move |_| { opt2.lock_and_next(); }
                                    >
                                        "🔒 Locker ces runes et passer au suivant"
                                    </button>
                                </div>
                        }.into_any()
                    }
                    None => view! { <span/> }.into_any(),
                }
            };

            view! {
                <div class="results-grid">
                    <div class="results-panel">
                        <h3 style="margin-top:0;">"Résultats (" {results.len()} ") — tri : " {sort.label()}</h3>
                        <table class="table">
                            <thead>
                                <tr class="text-align-left border-bottom-2">
                                    <th>"#"</th><th>"Score"</th><th>"PV"</th><th>"ATQ"</th><th>"DÉF"</th>
                                    <th>"VIT"</th><th>"TCC"</th><th>"DCC"</th><th>"PRÉ"</th><th>"RÉS"</th><th>"OK"</th>
                                </tr>
                            </thead>
                            <tbody>{rows}</tbody>
                        </table>
                        <div class="pagination">
                            <button
                                class="btn"
                                disabled=move || opt.results_page.get() == 0
                                on:click=move |_| opt.results_page.update(|p| *p = p.saturating_sub(1))
                            >"Précédent"</button>
                            <span>"Page " {page + 1} " / " {page_count}</span>
                            <button
                                class="btn"
                                disabled=move || opt.results_page.get() + 1 >= page_count
                                on:click=move |_| opt.results_page.update(|p| *p = (*p + 1).min(page_count.saturating_sub(1)))
                            >"Suivant"</button>
                        </div>
                    </div>
                    {detail}
                </div>
            }.into_any()
        }}
    }
}

// ---------------------------------------------------------------------------
// Screen
// ---------------------------------------------------------------------------

#[component]
pub fn OptimizerScreen(state: AppState) -> impl IntoView {
    let picker_open = RwSignal::new(false);
    view! {
        <section>
            <h2>"Optimiseur de runage — Team"</h2>
            <TeamBar state=state.clone() open_picker=picker_open />
            <MonsterPicker state=state.clone() open=picker_open />
            <ActiveMemberPanel state=state.clone() />
        </section>
    }
}
