//! Fuzzes the small text formats with arbitrary text: cellular-automaton rules, room
//! prefabs, chiselled sketches and MarkovJunior-style rewrite programs. Each must return an
//! error on bad input, never panic.

#![no_main]

use amaze::automaton::Rule;
use amaze::chisel::SketchPath;
use amaze::dungeon::Prefab;
use amaze::rewrite::Program;
use libfuzzer_sys::fuzz_target;

/// The largest sketch scale tried, which keeps the scaled grid small enough to fuzz fast.
const MAX_SCALE: usize = 4;

fuzz_target!(|input: (u8, &str)| {
    let (scale, text) = input;

    let _ = text.parse::<Rule>();
    let _ = text.parse::<Prefab>();
    let _ = SketchPath::parse(text, 1 + usize::from(scale) % MAX_SCALE);
    let _ = Program::parse(text);
});
