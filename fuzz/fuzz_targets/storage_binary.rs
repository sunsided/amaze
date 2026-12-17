//! Fuzzes the binary maze decoders: arbitrary bytes must never panic, and every grid
//! they accept must survive an encode-decode round trip unchanged.

#![no_main]

use amaze::preamble::{Wall4Grid, Wall6Grid};
use amaze::storage::{FromBinary, ToBinary};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(grid) = Wall4Grid::from_binary(data) {
        let encoded = grid.to_binary().expect("a decoded grid encodes");
        assert_eq!(Wall4Grid::from_binary(&encoded).ok(), Some(grid));
    }

    if let Ok(grid) = Wall6Grid::from_binary(data) {
        let encoded = grid.to_binary().expect("a decoded grid encodes");
        assert_eq!(Wall6Grid::from_binary(&encoded).ok(), Some(grid));
    }
});
