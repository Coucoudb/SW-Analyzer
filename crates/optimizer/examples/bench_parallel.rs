//! Benchmark: mono-thread vs parallel (rayon) on a synthetic box.
//! Run with: cargo run --release --example bench_parallel --features threads

use std::time::Instant;

use mechanics::Stats;
use model::{Effect, Rune, RuneSet, StatType, SubEffect};
use optimizer::{MinStats, OptimizeParams, SortKey, optimize_parallel, optimize_with_stats};

const BASELINE_RESULT_FINGERPRINT: u64 = 0x15471085a4e335c1;

/// Deterministic pseudo-random generator (xorshift) so the synthetic box is
/// reproducible without extra dependencies.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

fn make_rune(rng: &mut Rng, id: u64, slot: u8) -> Rune {
    let sets = [
        RuneSet::Violent,
        RuneSet::Swift,
        RuneSet::Rage,
        RuneSet::Blade,
        RuneSet::Guard,
        RuneSet::Energy,
        RuneSet::Despair,
        RuneSet::Will,
        RuneSet::Focus,
        RuneSet::Endure,
        RuneSet::Fatal,
        RuneSet::Vampire,
    ];
    let set = sets[rng.below(sets.len() as u64) as usize];
    // Main stat depends on slot (like the game).
    let (typ, val) = match slot {
        1 => (3u8, 100 + rng.below(100) as i32),   // ATK flat
        2 => (8, 20 + rng.below(25) as i32),       // SPD
        3 => (5u8, 100 + rng.below(100) as i32),   // DEF flat
        4 => (10, 40 + rng.below(45) as i32),      // CD
        5 => (1u8, 1500 + rng.below(1500) as i32), // HP flat
        6 => (4u8, 40 + rng.below(45) as i32),     // ATK%
        _ => (0, 0),
    };
    let n_subs = 3 + rng.below(2) as usize;
    let mut subs = Vec::with_capacity(n_subs);
    for _ in 0..n_subs {
        let t = match rng.below(8) {
            0 => StatType::HpPct,
            1 => StatType::AtkPct,
            2 => StatType::Spd,
            3 => StatType::CritRate,
            4 => StatType::CritDmg,
            5 => StatType::Resist,
            6 => StatType::Accuracy,
            _ => StatType::DefPct,
        };
        let v = 3 + rng.below(8) as i32;
        subs.push(SubEffect {
            typ: u8::from(t),
            value: v,
            innate: 0,
            grind: 0,
            gem: 0,
        });
    }
    Rune {
        id,
        slot,
        set,
        stars: 6,
        grade: 6,
        level: 15,
        max_level: 15,
        main: Effect { typ, value: val },
        innate: Effect { typ: 0, value: 0 },
        subs,
        sell_value: 0,
        equipped_on: None,
        ancient: false,
    }
}

fn synthetic_box(n_runes_per_slot: usize) -> Vec<Rune> {
    let mut rng = Rng(0xDEADBEEF);
    let mut runes = Vec::new();
    let mut id = 1u64;
    for slot in 1..=6u8 {
        for _ in 0..n_runes_per_slot {
            runes.push(make_rune(&mut rng, id, slot));
            id += 1;
        }
    }
    runes
}

fn snapshot(builds: &[optimizer::Build]) -> Vec<([u64; 6], u64, [i32; 8])> {
    builds
        .iter()
        .map(|build| {
            (
                build.rune_ids,
                build.sort_value.to_bits(),
                [
                    build.stats.hp,
                    build.stats.atk,
                    build.stats.def,
                    build.stats.spd,
                    build.stats.crit_rate,
                    build.stats.crit_dmg,
                    build.stats.accuracy,
                    build.stats.resist,
                ],
            )
        })
        .collect()
}

fn fingerprint(builds: &[optimizer::Build]) -> u64 {
    let mut hash = 0xcbf29ce484222325u64;
    for (rune_ids, score, stats) in snapshot(builds) {
        for value in rune_ids
            .into_iter()
            .chain(std::iter::once(score))
            .chain(stats.into_iter().map(|value| value as u64))
        {
            hash = (hash ^ value).wrapping_mul(0x100000001b3);
        }
    }
    hash
}

fn main() {
    let per_slot = std::env::args()
        .nth(1)
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(60); // 60 runes/slot = 360 runes total
    let runes = synthetic_box(per_slot);
    println!(
        "Synthetic box: {} runes ({} per slot)",
        runes.len(),
        per_slot
    );

    let base = Stats {
        hp: 10000,
        atk: 800,
        def: 500,
        spd: 100,
        crit_rate: 15,
        crit_dmg: 50,
        resist: 15,
        accuracy: 0,
    };
    let params = OptimizeParams {
        base,
        runes,
        allowed_sets: vec![],
        set_requirements: vec![],
        min: MinStats::default(),
        top_n: 50,
        sort: SortKey::Spd,
        damage_multiplier: 3.8,
        locked_rune_ids: vec![],
    };

    // Mono
    let t0 = Instant::now();
    let outcome = optimize_with_stats(&params);
    let t_mono = t0.elapsed();
    let mono = outcome.builds;
    println!(
        "mono-thread : {:?} ({} builds, {} leaves, {} pruned, best score {:.1})",
        t_mono,
        mono.len(),
        outcome.explored_count,
        outcome.pruned_count,
        mono[0].sort_value
    );

    // Parallel
    let t0 = Instant::now();
    let par = optimize_parallel(&params);
    let t_par = t0.elapsed();
    println!(
        "parallel    : {:?} ({} builds, best score {:.1})",
        t_par,
        par.len(),
        par[0].sort_value
    );

    let speedup = t_mono.as_secs_f64() / t_par.as_secs_f64().max(1e-9);
    println!("speedup     : {:.2}x", speedup);
    println!("threads     : {}", rayon::current_num_threads());

    let result_fingerprint = fingerprint(&mono);
    println!("result fingerprint: {result_fingerprint:016x}");
    assert_eq!(result_fingerprint, BASELINE_RESULT_FINGERPRINT);
    assert_eq!(snapshot(&mono), snapshot(&par), "exact results must match");
    assert!(
        (mono[0].sort_value - par[0].sort_value).abs() < 1e-9,
        "same best score"
    );
}
