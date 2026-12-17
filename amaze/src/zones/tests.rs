//! Tests of spanning-tree zones.

use super::partition;
use crate::collections::HashSet;
use crate::topology::{HexTopology, Masked, SquareTopology, Topology};

/// Asserts that every zone of `zones` is connected over the topology's neighbours.
fn assert_connected<T: Topology>(topology: &T, zones: &[usize], count: usize) {
    for zone in 0..count {
        let cells: Vec<usize> = (0..zones.len()).filter(|&c| zones[c] == zone).collect();
        let mut seen = HashSet::from([cells[0]]);
        let mut stack = vec![cells[0]];
        while let Some(at) = stack.pop() {
            for next in topology.neighbours(at) {
                if zones[next] == zone && seen.insert(next) {
                    stack.push(next);
                }
            }
        }

        assert_eq!(seen.len(), cells.len(), "zone {zone} is split");
    }
}

#[test]
fn zones_are_balanced_and_connected() {
    for seed in 0..5 {
        let grid = SquareTopology::new(24, 18);
        let zones = partition(&grid, 5, 0.1, seed).unwrap();
        for zone in 0..5 {
            let size = zones.iter().filter(|&&z| z == zone).count();
            assert!(
                (78..=95).contains(&size),
                "seed {seed}: zone {zone} has {size}"
            );
        }

        assert!(zones.iter().all(|&z| z < 5));
        assert_connected(&grid, &zones, 5);
    }
}

#[test]
fn works_on_other_topologies() {
    let hex = HexTopology::new(12, 10);
    assert_connected(&hex, &partition(&hex, 3, 0.15, 1).unwrap(), 3);

    let ring = Masked::new(SquareTopology::new(12, 12), |c| {
        (c % 12).abs_diff(6) + (c / 12).abs_diff(6) > 2
    });
    assert_connected(&ring, &partition(&ring, 4, 0.2, 2).unwrap(), 4);
}

#[test]
fn impossible_requests_fail() {
    let grid = SquareTopology::new(4, 4);
    assert_eq!(partition(&grid, 0, 0.1, 1), None);
    assert_eq!(partition(&grid, 17, 0.1, 1), None);
    assert_eq!(partition(&grid, 16, 0.0, 1).map(|z| z.len()), Some(16));
    let split = Masked::new(SquareTopology::new(5, 1), |c| c != 2);
    assert_eq!(partition(&split, 2, 0.5, 1), None);
}

#[test]
fn sizes_out_of_reach_fail_without_searching() {
    // 40 000 cells do not split into 7 equal zones; this took half a minute before.
    assert_eq!(partition(&SquareTopology::new(200, 200), 7, 0.0, 1), None);
}

#[test]
fn same_seed_gives_same_zones() {
    let grid = SquareTopology::new(16, 16);
    assert_eq!(partition(&grid, 4, 0.05, 9), partition(&grid, 4, 0.05, 9));
}
