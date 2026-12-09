//! Parallel search: split the search space by the first DFS choice (slot 2
//! candidates) and let `rayon` distribute the chunks across threads. Each
//! chunk runs the same DFS engine and produces its own top-N heap; the
//! partial heaps are then merged into a single global top-N.
//!
//! Only compiled with the `threads` feature (native benchmarks/tests and the
//! multi-threaded WASM build via `wasm-bindgen-rayon`). Without the feature,
//! [`crate::optimize`] (mono-thread) is used as fallback.
//!
//! Pure Rust: no `web-sys`.

#[cfg(feature = "threads")]
mod imp {
    use rayon::prelude::*;

    use crate::engine::{Engine, HeapEntry, OptimizeParams, SLOT_ORDER};
    use model::Rune;

    /// Run the optimization in parallel using rayon.
    ///
    /// The search space is split on the first slot explored (SLOT_ORDER[0] =
    /// slot 2): one task per candidate rune in slot 2. Each task runs a DFS
    /// from depth 1 with that rune pre-chosen, collects its own top-N heap,
    /// and the heaps are merged at the end.
    pub fn optimize_parallel(params: &OptimizeParams) -> Vec<crate::Build> {
        let (runes, by_slot) = prepare(params);
        if (1..=6).any(|s| by_slot[s].is_empty()) {
            return Vec::new();
        }
        if !check_feasibility(params, &runes) {
            return Vec::new();
        }

        // First slot in SLOT_ORDER is slot 2. We split on the first TWO
        // depths (slot 2 x slot 4) so each worker gets a distinct pair of
        // choices; with only one level the parallel tasks would each redo
        // the same subtree pruning and the split would be uneven.
        let first_slot = SLOT_ORDER[0] as usize; // slot 2
        let second_slot = SLOT_ORDER[1] as usize; // slot 4
        let c1 = &by_slot[first_slot];
        let c2 = &by_slot[second_slot];

        // Build the list of (first_idx, second_idx) tasks.
        let mut tasks: Vec<(usize, usize)> = Vec::with_capacity(c1.len() * c2.len());
        for &a in c1.iter() {
            for &b in c2.iter() {
                if a != b {
                    tasks.push((a, b));
                }
            }
        }

        // Each task: DFS from depth 2 with the first two choices fixed.
        let partial_heaps: Vec<Vec<HeapEntry>> = tasks
            .par_iter()
            .map(|&(first_idx, second_idx)| {
                let mut engine = Engine::new(params, by_slot.clone(), &runes);
                engine.run_with_first_two(first_idx, second_idx);
                engine.into_heap_vec()
            })
            .collect();

        // Merge partial heaps into a global bounded top-N using the SAME
        // min-heap logic as the mono-thread engine (insertion with the
        // deterministic tie-break), so both paths produce the exact same
        // set of top builds regardless of how the work was split.
        let top_n = params.top_n.max(1);
        let mut global: std::collections::BinaryHeap<HeapEntry> =
            std::collections::BinaryHeap::with_capacity(top_n + 1);
        for entry in partial_heaps.into_iter().flatten() {
            if global.len() < top_n {
                global.push(entry);
            } else {
                let better = match global.peek() {
                    None => true,
                    Some(w) => {
                        entry.sort_value > w.sort_value
                            || (entry.sort_value == w.sort_value && entry.rune_ids < w.rune_ids)
                    }
                };
                if better {
                    global.pop();
                    global.push(entry);
                }
            }
        }
        let mut merged: Vec<HeapEntry> = global.into_vec();
        merged.sort_by(|a, b| {
            b.sort_value
                .partial_cmp(&a.sort_value)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.rune_ids.cmp(&b.rune_ids))
        });

        crate::engine::entries_to_builds(params, &runes, merged)
    }

    /// Shared pre-processing: filter locked runes, group by slot, sort.
    fn prepare(params: &OptimizeParams) -> (Vec<Rune>, [Vec<usize>; 7]) {
        let locked: std::collections::HashSet<u64> =
            params.locked_rune_ids.iter().copied().collect();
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
        for slot in 1..=6 {
            by_slot[slot].sort_by(|&a, &b| {
                let pa: i32 = runes[a].subs.iter().map(|s| s.value).sum();
                let pb: i32 = runes[b].subs.iter().map(|s| s.value).sum();
                pb.cmp(&pa)
            });
        }
        (runes, by_slot)
    }

    fn check_feasibility(params: &OptimizeParams, runes: &[Rune]) -> bool {
        use crate::engine::required_pieces;
        let total_reserved: u8 = params
            .set_requirements
            .iter()
            .map(|r| required_pieces(r.set))
            .sum();
        if total_reserved > 6 {
            return false;
        }
        for req in &params.set_requirements {
            let need = required_pieces(req.set);
            let avail = runes.iter().filter(|r| r.set == req.set).count() as u8;
            if avail < need {
                return false;
            }
        }
        true
    }
}

#[cfg(feature = "threads")]
pub use imp::optimize_parallel;

#[cfg(not(feature = "threads"))]
pub fn optimize_parallel(_params: &crate::OptimizeParams) -> Vec<crate::Build> {
    // Fallback: mono-thread when the `threads` feature is off.
    crate::optimize(_params)
}
