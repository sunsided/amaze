//! Fuzzes the Moving AI `.map` and `.scen` parsers with arbitrary text; they must return
//! an error, never panic.

#![no_main]

use amaze::moving_ai::{MovingAiMap, Scenario};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|text: &str| {
    let _ = MovingAiMap::parse(text);
    let _ = Scenario::parse_all(text);
});
