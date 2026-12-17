//! Fuzzes the JSON maze decoders: arbitrary text must never panic, and every grid they
//! accept must survive an encode-decode round trip unchanged.

#![no_main]

use amaze::preamble::{Wall4Grid, Wall6Grid};
use amaze::storage::{FromJson, ToJson};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|text: &str| {
    if let Ok(grid) = Wall4Grid::from_json(text) {
        let encoded = grid.to_json().expect("a decoded grid encodes");
        assert_eq!(Wall4Grid::from_json(&encoded).ok(), Some(grid));
    }

    if let Ok(grid) = Wall6Grid::from_json(text) {
        let encoded = grid.to_json().expect("a decoded grid encodes");
        assert_eq!(Wall6Grid::from_json(&encoded).ok(), Some(grid));
    }
});
