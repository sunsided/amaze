//! Tests of Elite Lanes road networks.

use super::RoadExplorer;

#[test]
fn the_archive_spans_trees_and_grids_that_join_every_destination() {
    let elites = RoadExplorer::new().with_evaluations(800).run(48, 36, 2);
    let joined: Vec<_> = elites.iter().filter(|e| e.joins_all()).collect();

    assert!(joined.len() > 10, "{} of {}", joined.len(), elites.len());
    assert!(joined.iter().any(|e| e.redundancy == 0.0), "a tree");
    assert!(joined.iter().any(|e| e.redundancy > 0.8), "a grid");
    assert!(joined.iter().all(|e| e.detour >= 1.0));
}

#[test]
fn pruning_drops_dead_ends_and_runs_repeat() {
    let explorer = RoadExplorer::new().with_evaluations(200);
    let lattice = explorer.lattice(30, 30, 4).expect("fits");
    let all = vec![true; lattice.roads.len()];

    assert_eq!(lattice.prune(&all), all, "a full grid has no dead ends");
    assert_eq!(explorer.run(30, 30, 4), explorer.run(30, 30, 4));
    assert_eq!(explorer.run(4, 30, 4), Vec::new());
}
