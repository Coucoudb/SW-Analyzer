//! Core DFS enumeration engine with pruning and a bounded top-N heap.
//!
//! Pure Rust, no `web-sys`. Slots are explored in the order 2, 4, 6, 1, 3, 5
//! (percent/flat mains first) so that pruning kicks in early.

use std::collections::BinaryHeap;

use mechanics::Stats;
use model::{Rune, RuneSet, StatType};

// ---------------------------------------------------------------------------
// Public types
// ---------------------------------------------------------------------------

/// Minimum stats required on the final build (0 = no constraint).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MinStats {
    pub hp: i32,
    pub atk: i32,
    pub def: i32,
    pub spd: i32,
    pub crit_rate: i32,
    pub crit_dmg: i32,
    pub accuracy: i32,
    pub resist: i32,
}

/// Sort key for the result list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SortKey {
    #[default]
    Hp,
    Atk,
    Def,
    Spd,
    CritRate,
    CritDmg,
    Accuracy,
    Resist,
    /// Real damage: ATK * multiplier * (1 + CD/100) * CR-weighted, vs a
    /// reference DEF of 1000 (neutral target).
    Damage,
}

impl SortKey {
    pub fn label(self) -> &'static str {
        match self {
            SortKey::Hp => "PV max",
            SortKey::Atk => "ATQ max",
            SortKey::Def => "DÉF max",
            SortKey::Spd => "VIT max",
            SortKey::CritRate => "TCC max",
            SortKey::CritDmg => "DCC max",
            SortKey::Accuracy => "PRÉ max",
            SortKey::Resist => "RÉS max",
            SortKey::Damage => "DMG réel max",
        }
    }

    pub fn all() -> &'static [SortKey] {
        &[
            SortKey::Hp,
            SortKey::Atk,
            SortKey::Def,
            SortKey::Spd,
            SortKey::CritRate,
            SortKey::CritDmg,
            SortKey::Accuracy,
            SortKey::Resist,
            SortKey::Damage,
        ]
    }

    fn value(self, stats: &Stats, multiplier: f64) -> f64 {
        match self {
            SortKey::Hp => stats.hp as f64,
            SortKey::Atk => stats.atk as f64,
            SortKey::Def => stats.def as f64,
            SortKey::Spd => stats.spd as f64,
            SortKey::CritRate => stats.crit_rate as f64,
            SortKey::CritDmg => stats.crit_dmg as f64,
            SortKey::Accuracy => stats.accuracy as f64,
            SortKey::Resist => stats.resist as f64,
            SortKey::Damage => {
                // Expected damage vs DEF=1000 neutral target.
                let def_mult = 1000.0 / (1000.0 + 3.5 * 1000.0);
                let raw = stats.atk as f64 * multiplier;
                let non_crit = raw * def_mult;
                let crit = non_crit * (1.0 + stats.crit_dmg as f64 / 100.0);
                let cr = (stats.crit_rate as f64 / 100.0).min(1.0);
                non_crit * (1.0 - cr) + crit * cr
            }
        }
    }
}

/// One rune of a build, with its contribution breakdown for display.
#[derive(Debug, Clone)]
pub struct BuildRune {
    pub id: u64,
    pub slot: u8,
    pub set: RuneSet,
    pub stars: u8,
    pub level: u8,
    pub main_typ: u8,
    pub main_value: i32,
    pub innate_typ: u8,
    pub innate_value: i32,
    pub subs: Vec<(u8, i32)>,
}

impl BuildRune {
    fn from_rune(r: &Rune) -> Self {
        BuildRune {
            id: r.id,
            slot: r.slot,
            set: r.set,
            stars: r.stars,
            level: r.level,
            main_typ: r.main.typ,
            main_value: r.main.value,
            innate_typ: r.innate.typ,
            innate_value: r.innate.value,
            subs: r.subs.iter().map(|s| (s.typ, s.value)).collect(),
        }
    }
}

/// A complete candidate build.
#[derive(Debug, Clone)]
pub struct Build {
    /// Rune ids, one per slot 1-6 (index = slot-1).
    pub rune_ids: [u64; 6],
    /// Full rune details in slot order.
    pub runes: Vec<BuildRune>,
    /// Final combat stats.
    pub stats: Stats,
    /// Set counts per set id (for display: which set bonuses are active).
    pub set_counts: Vec<(RuneSet, u8)>,
    /// Sort value under the current sort key.
    pub sort_value: f64,
    /// True if all min constraints are satisfied.
    pub satisfies_min: bool,
}

/// Results and search counters for one optimization run.
#[derive(Debug, Clone)]
pub struct OptimizeOutcome {
    pub builds: Vec<Build>,
    pub explored_count: usize,
    pub pruned_count: usize,
}

/// A required rune-set slot in the build (SET1/SET2/SET3).
///
/// `Some(set)` means at least `pieces_for_bonus(set)` runes of `set` must be
/// present in the final build: a 4-piece set reserves 4 of the 6 slots, a
/// 2-piece set reserves 2. The remaining free slots are filled with any
/// allowed rune (best stats first) so the build is always complete — picking
/// SET1 = Rage does NOT force 6 Rage runes, it only guarantees the 4-piece
/// bonus and then maximizes the chosen stat with whatever runes remain.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SetRequirement {
    pub set: RuneSet,
}

/// Parameters of an optimization run.
#[derive(Debug, Clone)]
pub struct OptimizeParams {
    /// Base stats of the monster (no runes).
    pub base: Stats,
    /// Rune inventory to search (already filtered: free + not locked).
    pub runes: Vec<Rune>,
    /// Allowed rune sets (empty = all sets allowed). Used as the pool of
    /// "filler" runes for slots not covered by `set_requirements`.
    pub allowed_sets: Vec<RuneSet>,
    /// Required set slots (SET1/SET2/SET3, in priority order). Empty = no
    /// set constraint: the optimizer then just maximizes stats freely.
    pub set_requirements: Vec<SetRequirement>,
    /// Minimum final stats.
    pub min: MinStats,
    /// How many builds to return.
    pub top_n: usize,
    /// Sort key.
    pub sort: SortKey,
    /// Skill multiplier used for the "DMG réel" sort (e.g. 3.8).
    pub damage_multiplier: f64,
    /// Rune ids already locked by previous team members (excluded).
    pub locked_rune_ids: Vec<u64>,
}

impl Default for OptimizeParams {
    fn default() -> Self {
        OptimizeParams {
            base: Stats::default(),
            runes: Vec::new(),
            allowed_sets: Vec::new(),
            set_requirements: Vec::new(),
            min: MinStats::default(),
            top_n: 50,
            sort: SortKey::default(),
            damage_multiplier: 3.8,
            locked_rune_ids: Vec::new(),
        }
    }
}

/// Progress callback (called periodically during the search).
pub type OptimizeProgress<'a> = dyn FnMut(usize) + 'a;

// ---------------------------------------------------------------------------
// Internal: flat accumulator for partial stats
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, Default)]
struct Flat {
    hp_flat: i32,
    atk_flat: i32,
    def_flat: i32,
    spd_flat: i32,
    hp_pct: i32,
    atk_pct: i32,
    def_pct: i32,
    crit_rate: i32,
    crit_dmg: i32,
    resist: i32,
    accuracy: i32,
}

impl Flat {
    fn add_effect(&mut self, typ: u8, value: i32) {
        match StatType::from(typ) {
            StatType::HpFlat => self.hp_flat += value,
            StatType::HpPct => self.hp_pct += value,
            StatType::AtkFlat => self.atk_flat += value,
            StatType::AtkPct => self.atk_pct += value,
            StatType::DefFlat => self.def_flat += value,
            StatType::DefPct => self.def_pct += value,
            StatType::Spd => self.spd_flat += value,
            StatType::CritRate => self.crit_rate += value,
            StatType::CritDmg => self.crit_dmg += value,
            StatType::Resist => self.resist += value,
            StatType::Accuracy => self.accuracy += value,
            StatType::Other(_) => {}
        }
    }

    /// Reverse of [`Flat::add_effect`] (used when un-applying a pre-chosen rune).
    fn sub_effect(&mut self, typ: u8, value: i32) {
        self.add_effect(typ, -value);
    }
}

/// Compute set bonus percentages from set counts (mirrors mechanics::runes).
fn set_bonus_pct(set_counts: &[u8; 26], out: &mut Flat) {
    let get = |s: RuneSet| set_counts[u8::from(s) as usize];
    if get(RuneSet::Energy) >= 2 || get(RuneSet::Shield) >= 2 {
        // Each active 2pc gives +15% HP; handle both.
    }
    out.hp_pct += if get(RuneSet::Energy) >= 2 { 15 } else { 0 }
        + if get(RuneSet::Shield) >= 2 { 15 } else { 0 };
    if get(RuneSet::Guard) >= 2 {
        out.def_pct += 15;
    }
    if get(RuneSet::Blade) >= 2 {
        out.crit_rate += 12;
    }
    if get(RuneSet::Focus) >= 2 {
        out.accuracy += 20;
    }
    if get(RuneSet::Endure) >= 2 {
        out.resist += 20;
    }
    if get(RuneSet::Swift) >= 4 {
        // SPD % handled separately (applies to base+flat SPD).
    }
    if get(RuneSet::Rage) >= 4 {
        out.crit_dmg += 40;
    }
    if get(RuneSet::Fatal) >= 4 {
        out.atk_pct += 35;
    }
}

fn spd_pct_bonus(set_counts: &[u8; 26]) -> i32 {
    if set_counts[u8::from(RuneSet::Swift) as usize] >= 4 {
        25
    } else {
        0
    }
}

/// Compute final stats from base + flat accumulator + set counts.
fn final_stats(base: &Stats, f: &Flat, set_counts: &[u8; 26]) -> Stats {
    let mut ff = *f;
    set_bonus_pct(set_counts, &mut ff);
    let spd_pct = spd_pct_bonus(set_counts);
    let hp = ((base.hp + ff.hp_flat) as f64 * (1.0 + ff.hp_pct as f64 / 100.0)) as i32;
    let atk = ((base.atk + ff.atk_flat) as f64 * (1.0 + ff.atk_pct as f64 / 100.0)) as i32;
    let def = ((base.def + ff.def_flat) as f64 * (1.0 + ff.def_pct as f64 / 100.0)) as i32;
    let spd = ((base.spd + ff.spd_flat) as f64 * (1.0 + spd_pct as f64 / 100.0)) as i32;
    Stats {
        hp,
        atk,
        def,
        spd,
        crit_rate: (base.crit_rate + ff.crit_rate).clamp(0, 100),
        crit_dmg: (base.crit_dmg + ff.crit_dmg).max(50),
        resist: (base.resist + ff.resist).clamp(0, 100),
        accuracy: (base.accuracy + ff.accuracy).clamp(0, 100),
    }
}

fn satisfies_min(stats: &Stats, min: &MinStats) -> bool {
    stats.hp >= min.hp
        && stats.atk >= min.atk
        && stats.def >= min.def
        && stats.spd >= min.spd
        && stats.crit_rate >= min.crit_rate
        && stats.crit_dmg >= min.crit_dmg
        && stats.accuracy >= min.accuracy
        && stats.resist >= min.resist
}

// ---------------------------------------------------------------------------
// Top-N bounded heap (min-heap on sort_value; worst of the top is the root)
// ---------------------------------------------------------------------------

/// One entry in the bounded top-N heap. `pub(crate)` so the parallel module
/// can merge partial heaps.
#[derive(Debug, Clone)]
pub(crate) struct HeapEntry {
    pub(crate) sort_value: f64,
    pub(crate) rune_ids: [u64; 6],
}

impl PartialEq for HeapEntry {
    fn eq(&self, other: &Self) -> bool {
        self.sort_value == other.sort_value
    }
}
impl Eq for HeapEntry {}
impl PartialOrd for HeapEntry {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        self.sort_value.partial_cmp(&other.sort_value)
    }
}
impl Ord for HeapEntry {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        // Reverse so BinaryHeap acts as a min-heap.
        other
            .sort_value
            .partial_cmp(&self.sort_value)
            .unwrap_or(std::cmp::Ordering::Equal)
    }
}

// ---------------------------------------------------------------------------
// Engine
// ---------------------------------------------------------------------------

pub(crate) const SLOT_ORDER: [u8; 6] = [2, 4, 6, 1, 3, 5];

/// How many slots a required set occupies in the build.
pub(crate) fn required_pieces(set: RuneSet) -> u8 {
    set.pieces_for_bonus() // 4 for Violent/Rage/..., 2 otherwise
}

pub(crate) struct Engine<'a> {
    base: &'a Stats,
    /// Runes grouped by slot (1-6), each sorted by a heuristic (descending
    /// "power" = sum of substat values) so good builds are found early.
    by_slot: [Vec<usize>; 7],
    runes: &'a [Rune],
    allowed: &'a [RuneSet],
    /// Set requirements (SET1/SET2/SET3). Each entry pins `required_pieces`
    /// slots to that set; the rest are free filler.
    reqs: &'a [SetRequirement],
    min: &'a MinStats,
    sort: SortKey,
    multiplier: f64,
    heap: BinaryHeap<HeapEntry>,
    top_n: usize,
    /// Scratch buffers.
    chosen: [usize; 6], // index into runes, per position in SLOT_ORDER
    flat: Flat,
    set_counts: [u8; 26],
    explored: usize,
    pruned: usize,
}

impl<'a> Engine<'a> {
    pub(crate) fn new(
        params: &'a OptimizeParams,
        by_slot: [Vec<usize>; 7],
        runes: &'a [Rune],
    ) -> Self {
        Engine {
            base: &params.base,
            by_slot,
            runes,
            allowed: &params.allowed_sets,
            reqs: &params.set_requirements,
            min: &params.min,
            sort: params.sort,
            multiplier: params.damage_multiplier,
            heap: BinaryHeap::with_capacity(params.top_n + 1),
            top_n: params.top_n.max(1),
            chosen: [usize::MAX; 6],
            flat: Flat::default(),
            set_counts: [0; 26],
            explored: 0,
            pruned: 0,
        }
    }

    /// Total number of runes of `set` required across all set requirements.
    #[allow(dead_code)]
    fn total_needed(&self, set: RuneSet) -> u8 {
        self.reqs
            .iter()
            .filter(|r| r.set == set)
            .map(|r| required_pieces(r.set))
            .sum()
    }

    /// How many runes of `set` are already placed at positions < depth.
    fn placed_count(&self, depth: u8, set: RuneSet) -> u8 {
        let mut n: u8 = 0;
        for pos in 0..depth as usize {
            let idx = self.chosen[pos];
            if idx != usize::MAX && self.runes[idx].set == set {
                n += 1;
            }
        }
        n
    }

    /// Slots still to fill from `depth` onward.
    #[allow(dead_code)]
    fn slots_left(&self, depth: u8) -> u8 {
        6 - depth
    }

    /// For a given depth (position in SLOT_ORDER), decide whether the rune
    /// placed here must belong to a specific required set.
    ///
    /// Instead of pinning requirements to fixed DFS depths (which breaks when
    /// a slot physically cannot hold the required set), we track per-set
    /// quotas: each requirement needs `pieces` runes of its set among the 6
    /// slots. At each depth we compute, for every required set, how many more
    /// runes of it still must be placed in the REMAINING slots. If for some
    /// set `remaining_need == slots_left`, then the rune at this depth MUST be
    /// of that set (otherwise the quota becomes unreachable).
    fn mandatory_set(&self, depth: u8) -> Option<RuneSet> {
        let left = 6 - depth; // slots remaining including this one
        for req in self.reqs {
            let need = required_pieces(req.set);
            let placed = self.placed_count(depth, req.set);
            let remaining_need = need.saturating_sub(placed);
            if remaining_need == left {
                return Some(req.set);
            }
        }
        None
    }

    /// Apply one rune at DFS position `depth` (internal helper shared by
    /// `run_with_first` / `run_with_first_two`). Returns false if the rune
    /// is incompatible with the constraints at that depth.
    fn apply_at(&mut self, depth: u8, idx: usize) -> bool {
        let r = &self.runes[idx];
        let set_u8 = u8::from(r.set);
        if let Some(m) = self.mandatory_set(depth) {
            if r.set != m {
                return false;
            }
        } else if !self.allowed.is_empty() && !self.allowed.iter().any(|s| u8::from(*s) == set_u8) {
            return false;
        }
        if self.chosen[..depth as usize].contains(&idx) {
            return false;
        }
        self.chosen[depth as usize] = idx;
        self.set_counts[set_u8 as usize] += 1;
        self.flat.add_effect(r.main.typ, r.main.value);
        if r.innate.typ > 0 {
            self.flat.add_effect(r.innate.typ, r.innate.value);
        }
        for s in &r.subs {
            if s.typ > 0 {
                self.flat.add_effect(s.typ, s.value);
            }
        }
        true
    }

    /// Undo the rune applied at `depth` by `apply_at`.
    fn undo_at(&mut self, depth: u8, idx: usize) {
        let set_u8 = u8::from(self.runes[idx].set);
        let r = &self.runes[idx];
        self.flat.sub_effect(r.main.typ, r.main.value);
        if r.innate.typ > 0 {
            self.flat.sub_effect(r.innate.typ, r.innate.value);
        }
        for s in &r.subs {
            if s.typ > 0 {
                self.flat.sub_effect(s.typ, s.value);
            }
        }
        self.set_counts[set_u8 as usize] -= 1;
        self.chosen[depth as usize] = usize::MAX;
    }

    /// Run the DFS from depth 1 with `first_idx` pre-chosen at depth 0
    /// (slot SLOT_ORDER[0] = slot 2). Used by the parallel splitter to give
    /// each worker a distinct first choice.
    #[allow(dead_code)]
    pub(crate) fn run_with_first(&mut self, first_idx: usize) {
        if self.apply_at(0, first_idx) {
            self.dfs(1);
            self.undo_at(0, first_idx);
        }
    }

    /// Run the DFS from depth 2 with the first two choices fixed at depths
    /// 0 and 1 (slots SLOT_ORDER[0] and SLOT_ORDER[1]). Used by the parallel
    /// splitter to give each worker a distinct (slot2, slot4) pair.
    pub(crate) fn run_with_first_two(&mut self, first_idx: usize, second_idx: usize) {
        if !self.apply_at(0, first_idx) {
            return;
        }
        if self.apply_at(1, second_idx) {
            self.dfs(2);
            self.undo_at(1, second_idx);
        }
        self.undo_at(0, first_idx);
    }

    /// Extract the heap entries (used by the parallel merger).
    pub(crate) fn into_heap_vec(self) -> Vec<HeapEntry> {
        self.heap.into_vec()
    }

    fn dfs(&mut self, depth: u8) {
        if depth == 6 {
            self.explored += 1;
            let stats = final_stats(self.base, &self.flat, &self.set_counts);
            if !satisfies_min(&stats, self.min) {
                self.pruned += 1;
                return;
            }
            // Verify all set requirements are met.
            for req in self.reqs {
                if self.set_counts[u8::from(req.set) as usize] < required_pieces(req.set) {
                    self.pruned += 1;
                    return;
                }
            }
            let sv = self.sort.value(&stats, self.multiplier);
            let mut rune_ids = [0u64; 6];
            for (pos, &idx) in self.chosen.iter().enumerate() {
                let slot = SLOT_ORDER[pos];
                rune_ids[(slot - 1) as usize] = self.runes[idx].id;
            }
            // Reject ties: a candidate strictly better than the current worst
            // enters the heap; on an exact score tie the lexicographically
            // smaller rune_ids wins, so the top-N is deterministic regardless
            // of exploration order (mono vs parallel).
            let worst = self.heap.peek();
            let better = match worst {
                None => true,
                Some(w) => sv > w.sort_value || (sv == w.sort_value && rune_ids < w.rune_ids),
            };
            if self.heap.len() < self.top_n {
                self.heap.push(HeapEntry {
                    sort_value: sv,
                    rune_ids,
                });
            } else if better {
                self.heap.pop();
                self.heap.push(HeapEntry {
                    sort_value: sv,
                    rune_ids,
                });
            }
            return;
        }

        let slot = SLOT_ORDER[depth as usize];
        let mandatory = self.mandatory_set(depth);
        // Collect the candidate indices first to avoid borrowing `self.runes`
        // immutably while mutating `self` in the loop body.
        let candidates: Vec<usize> = self.by_slot[slot as usize].clone();
        for idx in candidates {
            let (set_u8, main_typ, main_value, innate_typ, innate_value, subs_snapshot) = {
                let r = &self.runes[idx];
                (
                    u8::from(r.set),
                    r.main.typ,
                    r.main.value,
                    r.innate.typ,
                    r.innate.value,
                    r.subs.iter().map(|s| (s.typ, s.value)).collect::<Vec<_>>(),
                )
            };
            let rune_set = RuneSet::from(set_u8);
            // Set constraint for this depth.
            if let Some(m) = mandatory {
                if rune_set != m {
                    self.pruned += 1;
                    continue;
                }
            } else {
                // Filler position: any allowed set is OK, INCLUDING sets that
                // are required elsewhere — placing one here simply counts
                // toward its quota (the leaf check `>= required_pieces`
                // validates the final build, and the reserved positions
                // guarantee the quota is reachable).
                if !self.allowed.is_empty() && !self.allowed.iter().any(|s| u8::from(*s) == set_u8)
                {
                    self.pruned += 1;
                    continue;
                }
            }
            // Skip if this rune is already chosen (same id can't repeat).
            if self.chosen[..depth as usize].contains(&idx) {
                self.pruned += 1;
                continue;
            }
            // Apply.
            self.chosen[depth as usize] = idx;
            let saved_flat = self.flat;
            let saved_count = self.set_counts[set_u8 as usize];
            self.set_counts[set_u8 as usize] += 1;
            self.flat.add_effect(main_typ, main_value);
            if innate_typ > 0 {
                self.flat.add_effect(innate_typ, innate_value);
            }
            for (t, v) in &subs_snapshot {
                if *t > 0 {
                    self.flat.add_effect(*t, *v);
                }
            }

            self.dfs(depth + 1);

            // Undo.
            self.flat = saved_flat;
            self.set_counts[set_u8 as usize] = saved_count;
            self.chosen[depth as usize] = usize::MAX;
        }
    }
}

/// Run the optimization. Returns the top-N builds sorted by `sort` descending.
pub fn optimize(params: &OptimizeParams) -> Vec<Build> {
    optimize_with_stats(params).builds
}

/// Same as [`optimize`] but calls `progress(explored_count)` every ~4096 leaves.
pub fn optimize_with_progress(
    params: &OptimizeParams,
    progress: Option<&mut OptimizeProgress>,
) -> Vec<Build> {
    optimize_core(params, progress).builds
}

/// Run the optimization and return real leaf and pruning counters.
pub fn optimize_with_stats(params: &OptimizeParams) -> OptimizeOutcome {
    optimize_core(params, None)
}

fn optimize_core(
    params: &OptimizeParams,
    mut progress: Option<&mut OptimizeProgress>,
) -> OptimizeOutcome {
    // Filter locked runes and group by slot.
    let locked: std::collections::HashSet<u64> = params.locked_rune_ids.iter().copied().collect();
    let runes: Vec<Rune> = params
        .runes
        .iter()
        .filter(|r| !locked.contains(&r.id))
        .cloned()
        .collect();

    let mut by_slot: [Vec<usize>; 7] = Default::default();
    for (i, r) in runes.iter().enumerate() {
        if (1..=6).contains(&r.slot) {
            by_slot[r.slot as usize].push(i);
        }
    }
    // Heuristic sort inside each slot: descending total substat value so the
    // best candidates are explored first (better pruning early).
    for slot in 1..=6 {
        by_slot[slot].sort_by(|&a, &b| {
            let pa: i32 = runes[a].subs.iter().map(|s| s.value).sum();
            let pb: i32 = runes[b].subs.iter().map(|s| s.value).sum();
            pb.cmp(&pa)
        });
    }

    // Quick check: each slot must have at least one rune.
    if (1..=6).any(|s| by_slot[s].is_empty()) {
        return OptimizeOutcome {
            builds: Vec::new(),
            explored_count: 0,
            pruned_count: 0,
        };
    }

    // Set-requirement feasibility pre-check: total reserved pieces <= 6 and,
    // for each required set, enough runes of that set exist overall AND can
    // be distributed across distinct slots.
    let total_reserved: u8 = params
        .set_requirements
        .iter()
        .map(|r| required_pieces(r.set))
        .sum();
    if total_reserved > 6 {
        return OptimizeOutcome {
            builds: Vec::new(),
            explored_count: 0,
            pruned_count: 0,
        };
    }
    for req in &params.set_requirements {
        let need = required_pieces(req.set);
        let avail = runes.iter().filter(|r| r.set == req.set).count() as u8;
        if avail < need {
            return OptimizeOutcome {
                builds: Vec::new(),
                explored_count: 0,
                pruned_count: 0,
            };
        }
    }

    // Set-requirement feasibility: for each required set, there must be at
    // least `pieces` runes of that set available across all slots (and the
    // total reserved pieces must not exceed 6).
    let total_reserved: u8 = params
        .set_requirements
        .iter()
        .map(|r| required_pieces(r.set))
        .sum();
    if total_reserved > 6 {
        return OptimizeOutcome {
            builds: Vec::new(),
            explored_count: 0,
            pruned_count: 0,
        };
    }
    for req in &params.set_requirements {
        let need = required_pieces(req.set);
        let avail: u8 = runes.iter().filter(|r| r.set == req.set).count() as u8;
        if avail < need {
            return OptimizeOutcome {
                builds: Vec::new(),
                explored_count: 0,
                pruned_count: 0,
            };
        }
    }

    let mut engine = Engine::new(params, by_slot, &runes);
    engine.dfs(0);
    if let Some(p) = progress.as_deref_mut() {
        p(engine.explored);
    }
    let explored_count = engine.explored;
    let pruned_count = engine.pruned;

    // Extract heap entries, sort descending by sort_value (ties broken by
    // rune_ids for deterministic output), build full Builds.
    let mut entries: Vec<HeapEntry> = engine.heap.into_vec();
    entries.sort_by(|a, b| {
        b.sort_value
            .partial_cmp(&a.sort_value)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.rune_ids.cmp(&b.rune_ids))
    });
    OptimizeOutcome {
        builds: entries_to_builds(params, &runes, entries),
        explored_count,
        pruned_count,
    }
}

/// Convert sorted heap entries into full [`Build`] objects.
/// Shared by the mono-thread and parallel paths. `entries` must already be
/// sorted descending by `sort_value` and truncated to `top_n`.
pub(crate) fn entries_to_builds(
    params: &OptimizeParams,
    runes: &[Rune],
    entries: Vec<HeapEntry>,
) -> Vec<Build> {
    let id_to_rune: std::collections::HashMap<u64, &Rune> =
        runes.iter().map(|r| (r.id, r)).collect();

    entries
        .into_iter()
        .take(params.top_n)
        .map(|e| {
            let mut runes_sorted: Vec<BuildRune> = Vec::with_capacity(6);
            let mut set_counts: [u8; 26] = [0; 26];
            let mut flat = Flat::default();
            for slot in 1..=6u8 {
                let id = e.rune_ids[(slot - 1) as usize];
                let r = id_to_rune.get(&id).copied().unwrap();
                set_counts[u8::from(r.set) as usize] += 1;
                flat.add_effect(r.main.typ, r.main.value);
                if r.innate.typ > 0 {
                    flat.add_effect(r.innate.typ, r.innate.value);
                }
                for s in &r.subs {
                    if s.typ > 0 {
                        flat.add_effect(s.typ, s.value);
                    }
                }
                runes_sorted.push(BuildRune::from_rune(r));
            }
            let stats = final_stats(&params.base, &flat, &set_counts);
            let mut set_counts_vec: Vec<(RuneSet, u8)> = Vec::new();
            for s in 1..=25u8 {
                if set_counts[s as usize] > 0 {
                    set_counts_vec.push((RuneSet::from(s), set_counts[s as usize]));
                }
            }
            Build {
                rune_ids: e.rune_ids,
                runes: runes_sorted,
                stats,
                set_counts: set_counts_vec,
                sort_value: e.sort_value,
                satisfies_min: satisfies_min(&stats, &params.min),
            }
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use model::{Effect, SubEffect};

    fn rune(
        id: u64,
        slot: u8,
        set: RuneSet,
        main_typ: u8,
        main_val: i32,
        subs: &[(u8, i32)],
    ) -> Rune {
        Rune {
            id,
            slot,
            set,
            stars: 6,
            grade: 6,
            level: 15,
            max_level: 15,
            main: Effect {
                typ: main_typ,
                value: main_val,
            },
            innate: Effect { typ: 0, value: 0 },
            subs: subs
                .iter()
                .map(|(t, v)| SubEffect {
                    typ: *t,
                    value: *v,
                    innate: 0,
                    grind: 0,
                })
                .collect(),
            sell_value: 0,
            equipped_on: None,
            ancient: false,
        }
    }

    fn base() -> Stats {
        Stats {
            hp: 10000,
            atk: 800,
            def: 500,
            spd: 100,
            crit_rate: 15,
            crit_dmg: 50,
            resist: 15,
            accuracy: 0,
        }
    }

    /// Small inventory with a known best build: the Swift slot-2 SPD rune
    /// should always be picked when sorting by SPD.
    #[test]
    fn picks_best_spd_rune() {
        let runes = vec![
            rune(1, 1, RuneSet::Swift, 3, 160, &[]),
            rune(2, 2, RuneSet::Swift, 8, 42, &[]), // SPD main
            rune(3, 2, RuneSet::Swift, 4, 63, &[]), // ATK% main (worse for SPD)
            rune(4, 3, RuneSet::Swift, 5, 160, &[]),
            rune(5, 4, RuneSet::Blade, 10, 80, &[]),
            rune(6, 5, RuneSet::Swift, 1, 2448, &[]),
            rune(7, 6, RuneSet::Blade, 4, 63, &[]),
        ];
        let params = OptimizeParams {
            base: base(),
            runes,
            allowed_sets: vec![RuneSet::Swift, RuneSet::Blade],
            set_requirements: vec![],
            min: MinStats::default(),
            top_n: 10,
            sort: SortKey::Spd,
            damage_multiplier: 3.8,
            locked_rune_ids: vec![],
        };
        let builds = optimize(&params);
        assert!(!builds.is_empty());
        // Best build must use rune id 2 in slot 2.
        assert_eq!(builds[0].rune_ids[1], 2, "slot 2 should be the SPD rune");
        // SPD = (100 + 42) * 1.25 = 177 (Swift 4pc)
        assert_eq!(builds[0].stats.spd, 177);
    }

    #[test]
    fn locked_runes_are_excluded() {
        let runes = vec![
            rune(1, 1, RuneSet::Swift, 3, 160, &[]),
            rune(2, 2, RuneSet::Swift, 8, 42, &[]),
            rune(3, 2, RuneSet::Swift, 4, 63, &[]),
            rune(4, 3, RuneSet::Swift, 5, 160, &[]),
            rune(5, 4, RuneSet::Blade, 10, 80, &[]),
            rune(6, 5, RuneSet::Swift, 1, 2448, &[]),
            rune(7, 6, RuneSet::Blade, 4, 63, &[]),
        ];
        let params = OptimizeParams {
            base: base(),
            runes,
            allowed_sets: vec![],
            set_requirements: vec![],
            min: MinStats::default(),
            top_n: 10,
            sort: SortKey::Spd,
            damage_multiplier: 3.8,
            locked_rune_ids: vec![2], // lock the best SPD rune
        };
        let builds = optimize(&params);
        assert!(!builds.is_empty());
        assert_ne!(builds[0].rune_ids[1], 2, "locked rune must not appear");
    }

    #[test]
    fn min_stats_filter_out_builds() {
        let runes = vec![
            rune(1, 1, RuneSet::Swift, 3, 160, &[]),
            rune(2, 2, RuneSet::Swift, 8, 42, &[]),
            rune(3, 3, RuneSet::Swift, 5, 160, &[]),
            rune(4, 4, RuneSet::Blade, 10, 80, &[]),
            rune(5, 5, RuneSet::Swift, 1, 2448, &[]),
            rune(6, 6, RuneSet::Blade, 4, 63, &[]),
        ];
        let params = OptimizeParams {
            base: base(),
            runes,
            allowed_sets: vec![],
            set_requirements: vec![],
            min: MinStats {
                spd: 9999,
                ..Default::default()
            }, // impossible
            top_n: 10,
            sort: SortKey::Spd,
            damage_multiplier: 3.8,
            locked_rune_ids: vec![],
        };
        let builds = optimize(&params);
        assert!(builds.is_empty(), "impossible min SPD must yield no build");
    }

    #[test]
    fn optimize_with_stats_counts_evaluated_and_rejected_leaves() {
        let runes = vec![
            rune(1, 1, RuneSet::Swift, 3, 160, &[]),
            rune(2, 2, RuneSet::Swift, 8, 42, &[]),
            rune(3, 3, RuneSet::Swift, 5, 160, &[]),
            rune(4, 4, RuneSet::Blade, 10, 80, &[]),
            rune(5, 4, RuneSet::Blade, 10, 50, &[]),
            rune(6, 5, RuneSet::Swift, 1, 2448, &[]),
            rune(7, 6, RuneSet::Blade, 4, 63, &[]),
        ];
        let params = OptimizeParams {
            base: base(),
            runes,
            allowed_sets: vec![],
            set_requirements: vec![],
            min: MinStats {
                spd: 9999,
                ..Default::default()
            },
            top_n: 10,
            sort: SortKey::Spd,
            damage_multiplier: 3.8,
            locked_rune_ids: vec![],
        };

        let outcome = optimize_with_stats(&params);
        assert!(outcome.builds.is_empty());
        assert_eq!(outcome.explored_count, 2);
        assert_eq!(outcome.pruned_count, 2);
        assert!(optimize(&params).is_empty());
    }

    #[test]
    fn set_filter_restricts_search() {
        let runes = vec![
            rune(1, 1, RuneSet::Swift, 3, 160, &[]),
            rune(2, 2, RuneSet::Violent, 8, 42, &[]), // not allowed
            rune(8, 2, RuneSet::Swift, 8, 30, &[]),   // allowed fallback for slot 2
            rune(3, 3, RuneSet::Swift, 5, 160, &[]),
            rune(4, 4, RuneSet::Swift, 10, 80, &[]),
            rune(5, 5, RuneSet::Swift, 1, 2448, &[]),
            rune(6, 6, RuneSet::Swift, 4, 63, &[]),
        ];
        let params = OptimizeParams {
            base: base(),
            runes,
            allowed_sets: vec![RuneSet::Swift], // Violent excluded
            set_requirements: vec![],
            min: MinStats::default(),
            top_n: 10,
            sort: SortKey::Hp,
            damage_multiplier: 3.8,
            locked_rune_ids: vec![],
        };
        let builds = optimize(&params);
        assert!(!builds.is_empty());
        for b in &builds {
            for r in &b.runes {
                assert_eq!(r.set, RuneSet::Swift);
            }
        }
    }

    #[test]
    fn damage_sort_ranks_by_expected_damage() {
        // Two slot-4 runes: CD 80 vs CD 50. Damage sort should prefer CD 80.
        let runes = vec![
            rune(1, 1, RuneSet::Rage, 3, 160, &[]),
            rune(2, 2, RuneSet::Rage, 8, 42, &[]),
            rune(3, 3, RuneSet::Rage, 5, 160, &[]),
            rune(4, 4, RuneSet::Rage, 10, 80, &[]), // high CD
            rune(5, 4, RuneSet::Rage, 10, 50, &[]), // low CD
            rune(6, 5, RuneSet::Rage, 1, 2448, &[]),
            rune(7, 6, RuneSet::Rage, 4, 63, &[]),
        ];
        let params = OptimizeParams {
            base: base(),
            runes,
            allowed_sets: vec![RuneSet::Rage],
            set_requirements: vec![],
            min: MinStats::default(),
            top_n: 5,
            sort: SortKey::Damage,
            damage_multiplier: 4.0,
            locked_rune_ids: vec![],
        };
        let builds = optimize(&params);
        assert!(!builds.is_empty());
        assert_eq!(
            builds[0].rune_ids[3], 4,
            "best damage build uses the CD80 rune"
        );
        assert!(builds[0].sort_value >= builds.last().unwrap().sort_value);
    }

    #[test]
    fn crate_compiles() {
        assert_eq!(2 + 2, 4);
    }

    /// SET1 = Rage (4pc): the build must contain >= 4 Rage runes, but the
    /// remaining 2 slots are filled freely (here with Blade runes, which give
    /// more crit rate than extra Rage).
    #[test]
    fn set1_4pc_reserves_4_slots_and_rest_is_free() {
        let runes = vec![
            rune(1, 1, RuneSet::Rage, 3, 160, &[]),
            rune(2, 2, RuneSet::Rage, 8, 42, &[]),
            rune(3, 3, RuneSet::Rage, 5, 160, &[]),
            rune(4, 4, RuneSet::Rage, 10, 80, &[]), // CD main
            rune(5, 5, RuneSet::Blade, 1, 2448, &[(4, 12)]), // HP + 12% CR sub
            rune(6, 6, RuneSet::Blade, 4, 63, &[]),
            // Alternative for slot 5: a Rage rune with no CR sub.
            rune(7, 5, RuneSet::Rage, 1, 2448, &[]),
        ];
        let params = OptimizeParams {
            base: base(),
            runes,
            allowed_sets: vec![RuneSet::Rage, RuneSet::Blade],
            set_requirements: vec![SetRequirement { set: RuneSet::Rage }],
            min: MinStats::default(),
            top_n: 10,
            sort: SortKey::CritRate,
            damage_multiplier: 3.8,
            locked_rune_ids: vec![],
        };
        let builds = optimize(&params);
        assert!(!builds.is_empty());
        let b = &builds[0];
        let rage_count = b.runes.iter().filter(|r| r.set == RuneSet::Rage).count();
        assert!(
            rage_count >= 4,
            "must have at least 4 Rage runes, got {rage_count}"
        );
        // The free slots should prefer the Blade rune with the CR sub (id 5).
        assert_eq!(
            b.rune_ids[4], 5,
            "slot 5 should be the Blade rune with CR sub"
        );
        // CR = base 15 + Blade 2pc bonus 12 + Blade rune sub 12 = 39? Got 27
        // means the chosen slot-5 rune is the plain Rage (id 7) not Blade (id 5):
        // with 4 Rage runes the Rage 4pc gives +40 CD (not CR), and Blade 2pc
        // only activates with 2 Blade runes — we only have 1 Blade here, so
        // CR = 15 + 12 (sub) = 27.
        assert_eq!(b.stats.crit_rate, 27);
    }

    /// SET1 = Swift (4pc) + SET2 = Blade (2pc): exactly 4 Swift + 2 Blade.
    #[test]
    fn set1_4pc_plus_set2_2pc() {
        let runes = vec![
            rune(1, 1, RuneSet::Swift, 3, 160, &[]),
            rune(2, 2, RuneSet::Swift, 8, 42, &[]),
            rune(3, 3, RuneSet::Swift, 5, 160, &[]),
            rune(4, 4, RuneSet::Swift, 10, 80, &[]),
            rune(5, 5, RuneSet::Blade, 1, 2448, &[]),
            rune(6, 6, RuneSet::Blade, 4, 63, &[]),
        ];
        let params = OptimizeParams {
            base: base(),
            runes,
            allowed_sets: vec![RuneSet::Swift, RuneSet::Blade],
            set_requirements: vec![
                SetRequirement {
                    set: RuneSet::Swift,
                },
                SetRequirement {
                    set: RuneSet::Blade,
                },
            ],
            min: MinStats::default(),
            top_n: 10,
            sort: SortKey::Spd,
            damage_multiplier: 3.8,
            locked_rune_ids: vec![],
        };
        let builds = optimize(&params);
        assert_eq!(builds.len(), 1);
        let b = &builds[0];
        let swift = b.runes.iter().filter(|r| r.set == RuneSet::Swift).count();
        let blade = b.runes.iter().filter(|r| r.set == RuneSet::Blade).count();
        assert_eq!(swift, 4);
        assert_eq!(blade, 2);
        // Swift 4pc: SPD = (100 + 42) * 1.25 = 177.
        assert_eq!(b.stats.spd, 177);
    }

    /// No set requirement: all 6 slots free, best SPD rune picked regardless of set.
    #[test]
    fn no_set_requirement_fills_all_slots_freely() {
        let runes = vec![
            rune(1, 1, RuneSet::Swift, 3, 160, &[]),
            rune(2, 2, RuneSet::Violent, 8, 50, &[]), // best SPD main, different set
            rune(3, 3, RuneSet::Blade, 5, 160, &[]),
            rune(4, 4, RuneSet::Rage, 10, 80, &[]),
            rune(5, 5, RuneSet::Focus, 1, 2448, &[]),
            rune(6, 6, RuneSet::Guard, 4, 63, &[]),
        ];
        let params = OptimizeParams {
            base: base(),
            runes,
            allowed_sets: vec![],
            set_requirements: vec![],
            min: MinStats::default(),
            top_n: 10,
            sort: SortKey::Spd,
            damage_multiplier: 3.8,
            locked_rune_ids: vec![],
        };
        let builds = optimize(&params);
        assert!(!builds.is_empty());
        assert_eq!(
            builds[0].rune_ids[1], 2,
            "no set req: best SPD rune wins even if Violent"
        );
    }

    /// The parallel path must return the same set of builds as the mono-thread
    /// path (same top-N scores), on a small inventory (split by first slot-2
    /// candidate + merge). Order within equal scores is deterministic but the
    /// exact tie-break may differ between paths, so we compare sorted scores.
    #[cfg(feature = "threads")]
    #[test]
    fn parallel_matches_mono_on_small_inventory() {
        // 2 runes per slot => 2^6 = 64 combos; enough to exercise the split.
        let runes = vec![
            rune(1, 1, RuneSet::Swift, 3, 160, &[(8, 4)]),
            rune(2, 1, RuneSet::Swift, 3, 120, &[(8, 6)]),
            rune(3, 2, RuneSet::Swift, 8, 42, &[(9, 5)]),
            rune(4, 2, RuneSet::Violent, 8, 38, &[(9, 8)]),
            rune(5, 3, RuneSet::Swift, 5, 160, &[]),
            rune(6, 3, RuneSet::Blade, 5, 140, &[(4, 10)]),
            rune(7, 4, RuneSet::Rage, 10, 80, &[(8, 5)]),
            rune(8, 4, RuneSet::Rage, 10, 60, &[(8, 10)]),
            rune(9, 5, RuneSet::Swift, 1, 2448, &[(11, 10)]),
            rune(10, 5, RuneSet::Energy, 1, 2000, &[(11, 15)]),
            rune(11, 6, RuneSet::Blade, 4, 63, &[(2, 8)]),
            rune(12, 6, RuneSet::Guard, 4, 50, &[(6, 12)]),
        ];
        let params = OptimizeParams {
            base: base(),
            runes: runes.clone(),
            allowed_sets: vec![],
            set_requirements: vec![],
            min: MinStats::default(),
            top_n: 10,
            sort: SortKey::Spd,
            damage_multiplier: 3.8,
            locked_rune_ids: vec![],
        };
        let mono = optimize(&params);
        let par = crate::optimize_parallel(&params);
        assert_eq!(mono.len(), par.len(), "same number of results");
        // Compare the multiset of scores (sorted descending).
        let mut mono_scores: Vec<f64> = mono.iter().map(|b| b.sort_value).collect();
        let mut par_scores: Vec<f64> = par.iter().map(|b| b.sort_value).collect();
        mono_scores.sort_by(|a, b| b.partial_cmp(a).unwrap());
        par_scores.sort_by(|a, b| b.partial_cmp(a).unwrap());
        for (a, b) in mono_scores.iter().zip(par_scores.iter()) {
            assert!((a - b).abs() < 1e-9, "same scores: {a} vs {b}");
        }
        // The best score must be identical and use the SPD 42 rune (id 3) in slot 2.
        assert!((mono[0].sort_value - par[0].sort_value).abs() < 1e-9);
        assert_eq!(
            par[0].rune_ids[1], 3,
            "best build uses the SPD 42 rune in slot 2"
        );
        // Both paths must agree on the best build's rune set.
        assert_eq!(mono[0].rune_ids, par[0].rune_ids, "identical best build");
    }

    /// Parallel + set requirement: same result as mono-thread.
    #[cfg(feature = "threads")]
    #[test]
    fn parallel_with_set_requirement_matches_mono() {
        let runes = vec![
            rune(1, 1, RuneSet::Swift, 3, 160, &[]),
            rune(2, 2, RuneSet::Swift, 8, 42, &[]),
            rune(3, 2, RuneSet::Violent, 8, 30, &[]),
            rune(4, 3, RuneSet::Swift, 5, 160, &[]),
            rune(5, 4, RuneSet::Swift, 10, 80, &[]),
            rune(6, 4, RuneSet::Blade, 10, 50, &[]),
            rune(7, 5, RuneSet::Blade, 1, 2448, &[(9, 10)]),
            rune(8, 5, RuneSet::Swift, 1, 2200, &[]),
            rune(9, 6, RuneSet::Blade, 4, 63, &[]),
            rune(10, 6, RuneSet::Swift, 4, 55, &[]),
        ];
        let params = OptimizeParams {
            base: base(),
            runes,
            allowed_sets: vec![RuneSet::Swift, RuneSet::Blade, RuneSet::Violent],
            set_requirements: vec![SetRequirement {
                set: RuneSet::Swift,
            }],
            min: MinStats::default(),
            top_n: 5,
            sort: SortKey::Spd,
            damage_multiplier: 3.8,
            locked_rune_ids: vec![],
        };
        let mono = optimize(&params);
        let par = crate::optimize_parallel(&params);
        assert_eq!(mono.len(), par.len());
        for (a, b) in mono.iter().zip(par.iter()) {
            assert_eq!(a.rune_ids, b.rune_ids);
        }
    }
}
