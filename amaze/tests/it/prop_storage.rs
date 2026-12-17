//! Property tests of the maze storage formats: every generated grid survives a binary and
//! a JSON round trip unchanged.

#![cfg(all(feature = "binary-format", feature = "json-format"))]

use amaze::generators::RecursiveBacktracker4;
use amaze::preamble::Wall4Grid;
use amaze::storage::{FromBinary, FromJson, ToBinary, ToJson};
use proptest::prelude::*;

/// Returns a square-grid maze of the given size carved from `seed`.
fn maze(seed: u64, width: usize, height: usize) -> Wall4Grid {
    RecursiveBacktracker4::new_from_seed(seed).generate(width, height)
}

proptest! {
    #[test]
    fn square_mazes_round_trip_through_binary(seed: u64, width in 1..40_usize, height in 1..40_usize) {
        let grid = maze(seed, width, height);
        let encoded = grid.to_binary().expect("a maze encodes");
        prop_assert_eq!(Wall4Grid::from_binary(&encoded).expect("its encoding decodes"), grid);
    }

    #[test]
    fn square_mazes_round_trip_through_json(seed: u64, width in 1..40_usize, height in 1..40_usize) {
        let grid = maze(seed, width, height);
        let encoded = grid.to_json().expect("a maze encodes");
        prop_assert_eq!(Wall4Grid::from_json(&encoded).expect("its encoding decodes"), grid);
    }
}

/// Round trips of hex mazes, which need a hex generator.
#[cfg(feature = "generator-hex-recursive-backtracker")]
mod hex {
    use amaze::generators::RecursiveBacktracker6;
    use amaze::preamble::Wall6Grid;
    use amaze::storage::{FromBinary, FromJson, ToBinary, ToJson};
    use proptest::prelude::*;

    proptest! {
        #[test]
        fn hex_mazes_round_trip_through_both_formats(seed: u64, width in 1..30_usize, height in 1..30_usize) {
            let grid = RecursiveBacktracker6::new_from_seed(seed).generate(width, height);
            let binary = grid.to_binary().expect("a maze encodes");
            prop_assert_eq!(&Wall6Grid::from_binary(&binary).expect("its encoding decodes"), &grid);
            let json = grid.to_json().expect("a maze encodes");
            prop_assert_eq!(Wall6Grid::from_json(&json).expect("its encoding decodes"), grid);
        }
    }
}
