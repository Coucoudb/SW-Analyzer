//! Team / optimizer session state: which monsters are in the team (1-4),
//! which one is currently being optimized, and which runes are locked
//! (already assigned to a previous team member).

use leptos::prelude::*;
use model::RuneSet;
use optimizer::{Build, MinStats, SortKey};

use crate::worker::invalidate_result_cache;

/// Lifecycle of the active optimizer request and its worker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptimizationStatus {
    Idle,
    Starting,
    Running,
    Cancelling,
    Succeeded,
    Failed,
}

/// One team member: a monster plus its locked build (once validated).
#[derive(Debug, Clone)]
pub struct TeamMember {
    pub unit_id: u64,
    pub master_id: u32,
    /// Locked build (None while the member is still being optimized).
    pub locked_build: Option<Build>,
}

/// Configuration of the current optimization (form inputs).
#[derive(Debug, Clone)]
pub struct OptimizerConfig {
    /// SET1/SET2/SET3 dropdowns (None = empty/not set).
    pub set_slots: [Option<RuneSet>; 3],
    pub min: MinStats,
    pub top_n: usize,
    pub sort: SortKey,
    /// Skill multiplier used for the "DMG réel" sort.
    pub damage_multiplier: f64,
    /// Which skill slot (1-3) is used as the damage reference.
    pub damage_skill_slot: usize,
}

impl Default for OptimizerConfig {
    fn default() -> Self {
        OptimizerConfig {
            set_slots: [None, None, None],
            min: MinStats::default(),
            top_n: 50,
            sort: SortKey::Damage,
            damage_multiplier: 3.8,
            damage_skill_slot: 0,
        }
    }
}

/// Global optimizer session, provided at the root alongside [`AppState`].
#[derive(Clone)]
pub struct OptimizerState {
    /// Team members (1-4). Empty = no team yet.
    pub team: RwSignal<Vec<TeamMember>>,
    /// Index of the member currently being optimized.
    pub active: RwSignal<usize>,
    /// Rune ids locked by previous members (excluded from future searches).
    pub locked_rune_ids: RwSignal<Vec<u64>>,
    /// Current form configuration.
    pub config: RwSignal<OptimizerConfig>,
    /// Results of the last run for the active member.
    pub results: RwSignal<Vec<Build>>,
    /// Index of the selected result (for the detail panel), None = none.
    pub selected: RwSignal<Option<usize>>,
    /// Current optimizer/worker lifecycle state.
    pub status: RwSignal<OptimizationStatus>,
    /// True once the worker has initialized its WASM engine.
    pub worker_ready: RwSignal<bool>,
    /// Current result page (50 builds per page).
    pub results_page: RwSignal<usize>,
    /// Number of leaves explored in the last run.
    pub explored: RwSignal<usize>,
    /// Error message of the last run, if any.
    pub error: RwSignal<Option<String>>,
    /// Duration of the last run in milliseconds (for display).
    pub elapsed_ms: RwSignal<f64>,
}

impl OptimizerState {
    pub fn new() -> Self {
        Self {
            team: RwSignal::new(Vec::new()),
            active: RwSignal::new(0),
            locked_rune_ids: RwSignal::new(Vec::new()),
            config: RwSignal::new(OptimizerConfig::default()),
            results: RwSignal::new(Vec::new()),
            selected: RwSignal::new(None),
            status: RwSignal::new(OptimizationStatus::Starting),
            worker_ready: RwSignal::new(false),
            results_page: RwSignal::new(0),
            explored: RwSignal::new(0),
            error: RwSignal::new(None),
            elapsed_ms: RwSignal::new(0.0),
        }
    }

    /// Add a monster to the team (max 4). Returns false if already present/full.
    pub fn add_member(&self, unit_id: u64, master_id: u32) -> bool {
        let mut t = self.team.get();
        if t.len() >= 4 || t.iter().any(|m| m.unit_id == unit_id) {
            return false;
        }
        t.push(TeamMember {
            unit_id,
            master_id,
            locked_build: None,
        });
        invalidate_result_cache();
        let idx = t.len() - 1;
        self.team.set(t);
        self.active.set(idx);
        self.results.set(Vec::new());
        self.selected.set(None);
        self.results_page.set(0);
        true
    }

    pub fn remove_member(&self, idx: usize) {
        let mut t = self.team.get();
        if idx < t.len() {
            t.remove(idx);
            invalidate_result_cache();
        }
        // Recompute locked ids from remaining locked builds.
        let locked: Vec<u64> = t
            .iter()
            .filter_map(|m| m.locked_build.as_ref())
            .flat_map(|b| b.rune_ids.iter().copied())
            .collect();
        self.locked_rune_ids.set(locked);
        let active = self.active.get().min(t.len().saturating_sub(1));
        self.active.set(active);
        self.team.set(t);
        self.results.set(Vec::new());
        self.selected.set(None);
        self.results_page.set(0);
    }

    /// Lock the currently selected build for the active member and advance
    /// to the next un-optimized member (if any).
    pub fn lock_and_next(&self) -> bool {
        let sel = self.selected.get();
        let Some(sel) = sel else { return false };
        let results = self.results.get();
        let Some(build) = results.get(sel).cloned() else {
            return false;
        };
        let mut t = self.team.get();
        let active = self.active.get();
        if active >= t.len() {
            return false;
        }
        t[active].locked_build = Some(build);
        invalidate_result_cache();
        let locked: Vec<u64> = t
            .iter()
            .filter_map(|m| m.locked_build.as_ref())
            .flat_map(|b| b.rune_ids.iter().copied())
            .collect();
        // Advance to the next member without a locked build (compute before moving `t`).
        let next = t.iter().position(|m| m.locked_build.is_none());
        self.locked_rune_ids.set(locked);
        self.team.set(t);
        if let Some(n) = next {
            self.active.set(n);
        }
        self.results.set(Vec::new());
        self.selected.set(None);
        self.results_page.set(0);
        true
    }

    pub fn select_member(&self, idx: usize) {
        let t = self.team.get();
        if idx < t.len() {
            invalidate_result_cache();
            self.active.set(idx);
            self.results.set(Vec::new());
            self.selected.set(None);
            self.results_page.set(0);
        }
    }
}
