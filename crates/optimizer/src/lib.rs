//! Optimization engine: given a monster, a rune inventory and constraints,
//! find the top-N builds as fast as possible.
//!
//! Pipeline: pre-filter -> index by slot -> DFS enumeration with pruning ->
//! bounded top-N heap. Locked rune ids (already assigned to earlier team
//! members) are excluded from the search.
//!
//! No allocation inside the hot loop; buffers are reused. Pure Rust, no
//! `web-sys` — `cargo check -p optimizer` must pass without the WASM target.

mod engine;
mod parallel;

pub use engine::{
    Build, BuildRune, MinStats, OptimizeOutcome, OptimizeParams, OptimizeProgress, SetRequirement,
    SortKey, optimize, optimize_with_progress, optimize_with_stats,
};
pub use parallel::optimize_parallel;
