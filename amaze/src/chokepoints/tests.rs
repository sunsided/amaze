//! Tests of chokepoint detection.

use super::Chokepoints;
use crate::dungeon::{CaveDungeon, DungeonGrid, TileType};
use crate::generators::{MazeGenerator, Wilson};
use crate::grid_coord_2d::GridCoord2D;
use crate::topology::{PassageGrid, SquareTopology, Topology, Wrap, WrappedSquareTopology};

/// Returns how many components the graph has without `removed` nodes and `cut` links.
fn components(
    adjacency: &[Vec<usize>],
    removed: Option<usize>,
    cut: Option<(usize, usize)>,
) -> usize {
    let mut seen = vec![false; adjacency.len()];
    let mut count = 0;
    for root in (0..adjacency.len()).filter(|&n| Some(n) != removed) {
        if seen[root] {
            continue;
        }

        count += 1;
        seen[root] = true;
        let mut stack = vec![root];
        while let Some(node) = stack.pop() {
            for &next in &adjacency[node] {
                let link = (node.min(next), node.max(next));
                if Some(next) != removed && Some(link) != cut && !seen[next] {
                    seen[next] = true;
                    stack.push(next);
                }
            }
        }
    }

    count
}

/// Asserts that the chokepoints match removing each node and link by brute force.
fn assert_matches_brute_force(adjacency: &[Vec<usize>]) {
    let found = Chokepoints::of(adjacency);
    let base = components(adjacency, None, None);
    for node in 0..adjacency.len() {
        let isolated = adjacency[node].is_empty();
        let splits = components(adjacency, Some(node), None) > base - usize::from(isolated);
        assert_eq!(found.articulation[node], splits, "node {node}");
    }

    let mut links: Vec<(usize, usize)> = (0..adjacency.len())
        .flat_map(|a| adjacency[a].iter().map(move |&b| (a, b)))
        .filter(|&(a, b)| a < b)
        .collect();
    links.sort_unstable();
    links.dedup();
    for link in links {
        let parallel = adjacency[link.0].iter().filter(|&&n| n == link.1).count() > 1;
        let splits = !parallel && components(adjacency, None, Some(link)) > base;
        assert_eq!(found.bridges.contains(&link), splits, "link {link:?}");
    }
}

#[test]
fn caves_match_brute_force() {
    for seed in 0..3 {
        let dungeon = CaveDungeon::new(seed).generate(30, 20);
        let adjacency: Vec<Vec<usize>> = (0..30 * 20)
            .map(|i| {
                let floor = |j: usize| {
                    dungeon.get(GridCoord2D::new(j % 30, j / 30)) == Some(TileType::Floor)
                };
                if !floor(i) {
                    return Vec::new();
                }

                let (x, y) = (i % 30, i / 30);
                [
                    (x > 0).then(|| i - 1),
                    (x + 1 < 30).then(|| i + 1),
                    (y > 0).then(|| i - 30),
                    (y + 1 < 20).then(|| i + 30),
                ]
                .into_iter()
                .flatten()
                .filter(|&j| floor(j))
                .collect()
            })
            .collect();
        assert_matches_brute_force(&adjacency);
    }
}

#[test]
fn perfect_mazes_are_all_bridges() {
    let grid = Wilson::new(4).generate(SquareTopology::new(9, 9));
    let found = grid.chokepoints();

    assert_eq!(found.bridges.len(), 80);
    for cell in grid.topology().cells() {
        assert_eq!(
            found.articulation[cell],
            grid.degree(cell) > 1,
            "cell {cell}"
        );
    }
}

#[test]
fn parallel_links_are_no_bridges() {
    // A 2 × 1 torus links its two cells east and west.
    let mut grid = PassageGrid::new(WrappedSquareTopology::new(
        2,
        1,
        Wrap::Periodic,
        Wrap::Bounded,
    ));
    grid.set_slot(0, 1, true);
    grid.set_slot(0, 3, true);
    let found = grid.chokepoints();

    assert_eq!(found.bridges, Vec::<(usize, usize)>::new());
    assert_matches_brute_force(&[vec![1, 1], vec![0, 0]]);
}

#[test]
fn floor_chokepoints_are_the_narrow_tiles() {
    let mut dungeon = DungeonGrid::new(7, 3);
    for (x, y) in [
        (0, 0),
        (1, 0),
        (0, 1),
        (1, 1),
        (2, 1),
        (3, 1),
        (4, 1),
        (5, 1),
        (6, 1),
        (5, 0),
        (6, 0),
    ] {
        dungeon.set(GridCoord2D::new(x, y), TileType::Floor);
    }
    let cells: Vec<(usize, usize)> = dungeon
        .floor_chokepoints()
        .into_iter()
        .map(|c| (c.x, c.y))
        .collect();

    assert_eq!(cells, [(1, 1), (2, 1), (3, 1), (4, 1), (5, 1)]);
}

#[test]
fn empty_graphs_have_no_chokepoints() {
    assert_eq!(Chokepoints::of(&[]), Chokepoints::default());
    assert_matches_brute_force(&[vec![], vec![2], vec![1]]);
}
