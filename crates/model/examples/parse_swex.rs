//! CLI helper: parse a SWEX JSON export with `model` and print box counters.
//!
//! Usage: `cargo run -p model --example parse_swex -- "path/to/export.json"`

use model::PlayerBox;
use std::env;
use std::time::Instant;

fn main() {
    let path = env::args().nth(1).unwrap_or_else(|| {
        eprintln!("usage: parse_swex <export.json>");
        std::process::exit(2);
    });
    let t0 = Instant::now();
    let json = std::fs::read_to_string(&path).expect("read export file");
    let read = t0.elapsed();
    let t1 = Instant::now();
    let bx = PlayerBox::from_swx_json(&json).expect("parse SWEX JSON");
    let parse = t1.elapsed();

    let equipped_runes = bx.runes.iter().filter(|r| r.equipped_on.is_some()).count();
    let free_runes = bx.runes.len() - equipped_runes;
    let equipped_arts = bx.artifacts.iter().filter(|a| a.equipped_on.is_some()).count();

    println!("file            : {path}");
    println!("read            : {read:?}");
    println!("parse           : {parse:?}");
    println!("wizard_id       : {}", bx.wizard_id);
    println!("export ts       : {}", bx.export_time);
    println!("monsters        : {}", bx.monsters.len());
    println!("runes (total)   : {}", bx.runes.len());
    println!("  equipped      : {equipped_runes}");
    println!("  free          : {free_runes}");
    println!("artifacts (total): {}", bx.artifacts.len());
    println!("  equipped      : {equipped_arts}");
    println!("  free          : {}", bx.artifacts.len() - equipped_arts);

    // Slot / set distribution of free runes (sanity overview).
    let mut per_slot = [0usize; 7];
    for r in bx.free_runes() {
        per_slot[r.slot as usize] += 1;
    }
    println!("free runes per slot: {per_slot:?}");
}
