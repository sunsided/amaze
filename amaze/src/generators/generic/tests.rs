//! Property tests for the generic generators across topologies.

use super::*;
use crate::generators::{MixedCell, NewestCell, OldestCell, RandomCell};
use crate::topology::{
    CairoTopology, HexTopology, Layered, Masked, MeshTopology, OctagonSquareTopology, PassageGrid,
    PolarTopology, Portals, Square8Topology, SquareTopology, Topology, TriangleTopology,
    WeaveTopology, WrappedSquareTopology, component_labels,
};

/// Seeds every generator is checked with.
const SEEDS: [u64; 4] = [1, 2, 42, 0xDEAD_BEEF];

/// Asserts that `make` builds perfect, deterministic mazes on every topology for several
/// shapes, including degenerate ones, without crossing diagonals, and ends its step stream
/// with `Complete`.
fn assert_generates_perfect_mazes<G: MazeGenerator>(make: impl Fn(u64) -> G) {
    for seed in SEEDS {
        let generator = make(seed);
        for (width, height) in [(1, 1), (1, 7), (7, 1), (9, 6), (16, 16)] {
            let at = |name: &str| format!("{name} {width}x{height} seed {seed}");
            assert_perfect(
                &generator,
                SquareTopology::new(width, height),
                &at("square"),
            );
            assert_perfect(&generator, HexTopology::new(width, height), &at("hex"));
            assert_perfect(&generator, Square8Topology::new(width, height), &at("zeta"));
            let upsilon = OctagonSquareTopology::new(width, height);
            assert_perfect(&generator, upsilon, &at("upsilon"));
            assert_perfect(&generator, PolarTopology::new(height), &at("theta"));
            let torus = WrappedSquareTopology::torus(width, height);
            assert_perfect(&generator, torus, &at("torus"));
            let klein = WrappedSquareTopology::klein(width, height);
            assert_perfect(&generator, klein, &at("klein"));
            let weave = WeaveTopology::new(width, height);
            assert_perfect(&generator, weave, &at("weave"));
            assert_clean_tunnels(&generator.generate(weave));
            let town = MeshTopology::townscaper(height.min(4), seed);
            assert_perfect(&generator, town, &at("townscaper"));
            let cube = Layered::new(SquareTopology::new(width, height), 3);
            assert_perfect(&generator, cube, &at("3 levels of square"));
            let prisms = Layered::new(HexTopology::new(width, height), 2);
            assert_perfect(&generator, prisms, &at("2 levels of hex"));
            let zeta_stack = Layered::new(Square8Topology::new(width, height), 2);
            assert_perfect(&generator, zeta_stack, &at("2 levels of zeta"));

            // Thinner triangle and Cairo grids are disconnected; see the forest test.
            let delta = TriangleTopology::new(width.max(2), height);
            assert_perfect(&generator, delta, &at("delta (width >= 2)"));
            let cairo = CairoTopology::new(width.max(2), height.max(2));
            assert_perfect(&generator, cairo, &at("cairo (at least 2x2)"));

            let last = width * height - 1;
            if last > 0 {
                let portals = Portals::new(SquareTopology::new(width, height), vec![(0, last)]);
                assert_perfect(&generator, portals, &at("portals"));
            }

            let (_, steps) = generator.generate_steps(SquareTopology::new(width, height));
            assert_eq!(steps.last(), Some(&CellStep::Complete));
        }
    }
}

/// Asserts that `generator` builds a perfect maze on `topology` without crossing passages,
/// and the same maze when asked again.
fn assert_perfect<G, T>(generator: &G, topology: T, label: &str)
where
    G: MazeGenerator,
    T: Topology + Clone + PartialEq + core::fmt::Debug,
{
    let grid = generator.generate(topology.clone());

    assert!(grid.is_perfect(), "{label} is perfect");
    assert_no_crossings(&grid);
    assert_eq!(
        grid,
        generator.generate(topology),
        "{label} is deterministic"
    );
}

/// Asserts that `make` carves a spanning forest, one perfect maze per connected component,
/// on topologies that fall apart into several components.
fn assert_generates_spanning_forests<G: MazeGenerator>(make: impl Fn(u64) -> G) {
    for seed in SEEDS {
        let generator = make(seed);
        let mask = Masked::from_ascii("##..###\n##..#.#\n...###.\n#......");

        assert_spanning_forest(&generator.generate(mask), "mask");
        assert_spanning_forest(
            &generator.generate(TriangleTopology::new(1, 7)),
            "delta 1x7",
        );
        assert_spanning_forest(&generator.generate(CairoTopology::new(1, 7)), "cairo 1x7");
        assert_spanning_forest(&generator.generate(CairoTopology::new(7, 1)), "cairo 7x1");
    }
}

/// Asserts that the open passages of `grid` form one tree per connected component of its
/// topology.
fn assert_spanning_forest<T: Topology>(grid: &PassageGrid<T>, label: &str) {
    let (labels, components) = component_labels(grid.topology());
    assert_eq!(
        grid.passage_count(),
        grid.topology().cell_count() - components,
        "{label} has one tree per component"
    );

    for cell in grid.topology().cells() {
        let reached = grid.distances(cell).iter().filter(|d| d.is_some()).count();
        let size = labels.iter().filter(|&&l| l == labels[cell]).count();
        assert_eq!(
            reached, size,
            "{label} connects all of cell {cell}'s component"
        );
    }
}

/// Asserts that every open tunnel of `grid` runs under a straight corridor across it.
fn assert_clean_tunnels(grid: &PassageGrid<WeaveTopology>) {
    for cell in grid.topology().cells() {
        for direction in 0..4 {
            let slot = direction + WeaveTopology::TUNNEL;
            if !grid.is_open(cell, slot) {
                continue;
            }

            let middle = grid.topology().tunnelled_cell(cell, slot).expect("tunnel");
            assert!(
                grid.is_open(middle, (direction + 1) % 4),
                "corridor across {middle}"
            );
            assert!(
                grid.is_open(middle, (direction + 3) % 4),
                "corridor across {middle}"
            );
            assert!(
                !grid.is_open(middle, direction),
                "no passage along {middle}"
            );
            assert!(
                !grid.is_open(middle, (direction + 2) % 4),
                "no passage along {middle}"
            );
        }
    }
}

#[test]
fn weave_mazes_contain_tunnels() {
    let grid = RecursiveBacktracker::new(5).generate(WeaveTopology::new(16, 16));
    let tunnels = grid
        .topology()
        .cells()
        .flat_map(|cell| (4..8).map(move |slot| (cell, slot)))
        .filter(|&(cell, slot)| grid.is_open(cell, slot))
        .count();

    assert!(tunnels > 0, "a 16x16 backtracker weave has tunnels");
}

/// Asserts that no two open passages of `grid` cross.
fn assert_no_crossings<T: Topology>(grid: &PassageGrid<T>) {
    for cell in grid.topology().cells() {
        for slot in 0..grid.topology().slot_count(cell) {
            let crossing = grid.topology().crossing(cell, slot);
            let crossed =
                crossing.is_some_and(|(other, other_slot)| grid.is_open(other, other_slot));
            assert!(
                !(grid.is_open(cell, slot) && crossed),
                "crossing at cell {cell} slot {slot}"
            );
        }
    }
}

/// Asserts that the carve steps rebuild exactly the generated maze, on square and
/// 8-connected grids.
fn assert_carves_match_grid<G: MazeGenerator>(generator: &G) {
    assert_carves_replay(generator, SquareTopology::new(10, 8));
    assert_carves_replay(generator, Square8Topology::new(10, 8));
}

/// Asserts that replaying the carve steps on `topology` rebuilds the generated maze.
fn assert_carves_replay<G: MazeGenerator, T: Topology + Copy + PartialEq + core::fmt::Debug>(
    generator: &G,
    topology: T,
) {
    let (grid, steps) = generator.generate_steps(topology);
    let mut replay = PassageGrid::new(topology);
    for step in steps {
        if let CellStep::Carve { from, to } = step {
            replay.open_passage(from, to);
        }
    }

    assert_eq!(replay, grid);
}

#[test]
fn recursive_backtracker_is_perfect() {
    assert_generates_perfect_mazes(RecursiveBacktracker::new);
    assert_generates_spanning_forests(RecursiveBacktracker::new);
    assert_carves_match_grid(&RecursiveBacktracker::new(3));
}

#[test]
fn growing_tree_is_perfect_for_every_selector() {
    assert_generates_perfect_mazes(|seed| GrowingTree::new(seed, NewestCell));
    assert_generates_perfect_mazes(|seed| GrowingTree::new(seed, OldestCell));
    assert_generates_perfect_mazes(|seed| GrowingTree::new(seed, RandomCell));
    assert_generates_perfect_mazes(|seed| GrowingTree::new(seed, MixedCell::default()));
    assert_generates_spanning_forests(|seed| GrowingTree::new(seed, MixedCell::default()));
    assert_carves_match_grid(&GrowingTree::new(3, RandomCell));
}

#[test]
fn kruskal_is_perfect() {
    assert_generates_perfect_mazes(Kruskal::new);
    assert_generates_spanning_forests(Kruskal::new);
    assert_carves_match_grid(&Kruskal::new(3));
}

#[test]
fn prim_is_perfect() {
    assert_generates_perfect_mazes(Prim::new);
    assert_generates_spanning_forests(Prim::new);
    assert_carves_match_grid(&Prim::new(3));
}

#[test]
fn wilson_is_perfect() {
    assert_generates_perfect_mazes(Wilson::new);
    assert_generates_spanning_forests(Wilson::new);
    assert_carves_match_grid(&Wilson::new(3));
}

#[test]
fn aldous_broder_is_perfect() {
    assert_generates_perfect_mazes(AldousBroder::new);
    assert_generates_spanning_forests(AldousBroder::new);
    assert_carves_match_grid(&AldousBroder::new(3));
}

#[test]
fn hunt_and_kill_is_perfect() {
    assert_generates_perfect_mazes(HuntAndKill::new);
    assert_generates_spanning_forests(HuntAndKill::new);
    assert_carves_match_grid(&HuntAndKill::new(3));
}

#[test]
fn empty_topology_yields_only_complete() {
    let (grid, steps) = Wilson::new(1).generate_steps(SquareTopology::new(0, 0));

    assert!(grid.is_perfect());
    assert_eq!(steps, vec![CellStep::Complete]);
}

#[test]
fn houston_is_perfect() {
    assert_generates_perfect_mazes(Houston::new);
    assert_generates_spanning_forests(Houston::new);
    assert_carves_match_grid(&Houston::new(3));
}

#[test]
fn recursive_division_is_perfect() {
    assert_generates_perfect_mazes(RecursiveDivision::new);
    assert_generates_spanning_forests(RecursiveDivision::new);
    assert_carves_match_grid(&RecursiveDivision::new(3));
}

#[test]
fn blobby_division_is_perfect() {
    assert_generates_perfect_mazes(BlobbyDivision::new);
    assert_generates_spanning_forests(BlobbyDivision::new);
    assert_carves_match_grid(&BlobbyDivision::new(3));
}

#[test]
fn division_rooms_stay_open() {
    let topology = SquareTopology::new(12, 12);
    for grid in [
        RecursiveDivision::new(4)
            .with_room_size(9)
            .generate(topology),
        BlobbyDivision::new(4).with_room_size(9).generate(topology),
    ] {
        assert!(grid.is_connected());
        assert!(
            grid.passage_count() > topology.cell_count() - 1,
            "rooms add loops"
        );
    }
}

#[test]
fn recursive_division_draws_a_straight_wall_with_one_gap() {
    // With rooms just smaller than the grid, there is exactly one cut, across the longer
    // side: one column boundary with a single gap, and open rooms on both sides.
    let topology = SquareTopology::new(16, 4);
    for seed in SEEDS {
        let grid = RecursiveDivision::new(seed)
            .with_room_size(63)
            .generate(topology);
        let openings = |x: usize| {
            (0..4)
                .filter(|&y| grid.is_open(y * 16 + x, SquareTopology::EAST))
                .count()
        };

        let walls: Vec<usize> = (0..15).filter(|&x| openings(x) < 4).collect();
        assert_eq!(walls.len(), 1, "seed {seed}");
        assert_eq!(openings(walls[0]), 1, "seed {seed}");
    }
}

#[test]
fn origin_shift_is_perfect() {
    assert_generates_perfect_mazes(OriginShift::new);
    assert_generates_spanning_forests(OriginShift::new);
    assert_carves_match_grid(&OriginShift::new(3));
}

#[test]
fn live_origin_shift_stays_perfect_after_every_shift() {
    let mut zeta = LiveOriginShift::new(Square8Topology::new(5, 4), 3);
    let mut torus = LiveOriginShift::new(WrappedSquareTopology::torus(2, 3), 3);
    let mut moved = 0;
    for _ in 0..500 {
        moved += usize::from(zeta.shift().is_some());
        torus.shift();
        assert!(zeta.grid().is_perfect());
        assert_no_crossings(zeta.grid());
        assert!(torus.grid().is_perfect());
    }

    assert!(moved > 300, "most shifts are permitted");
}

#[test]
fn origin_shift_moves_the_origin_by_one_passage() {
    let mut maze = LiveOriginShift::new(SquareTopology::new(4, 4), 9);
    let origin = maze.origins()[0];
    let shift = maze.shift().expect("square grids permit every move");

    assert_eq!(shift.opened.0, origin);
    assert_eq!(maze.origins(), [shift.opened.1]);
    assert!(
        maze.grid().is_open(
            shift.opened.0,
            maze.grid()
                .topology()
                .slot_towards(origin, shift.opened.1)
                .unwrap()
        )
    );
}

#[test]
fn live_origin_shift_on_an_empty_grid_does_nothing() {
    let mut maze = LiveOriginShift::new(SquareTopology::new(0, 0), 1);

    assert_eq!(maze.shift(), None);
}

#[test]
fn reverse_aldous_broder_is_perfect() {
    assert_generates_perfect_mazes(ReverseAldousBroder::new);
    assert_generates_spanning_forests(ReverseAldousBroder::new);
    assert_carves_match_grid(&ReverseAldousBroder::new(3));
}

/// Asserts that `make` samples the 192 spanning trees of a 3x3 grid uniformly: every tree
/// appears, and a chi-square test over 19,200 seeds passes at the 0.1 % level.
fn assert_uniform_on_3x3<G: MazeGenerator>(make: impl Fn(u64) -> G) {
    const TREES: u32 = 192;
    const PER_TREE: u32 = 100;
    // The 99.9th percentile of the chi-square distribution with 191 degrees of freedom.
    const CHI_SQUARE_LIMIT: f64 = 259.0;

    let mut counts = crate::collections::HashMap::new();
    for seed in 1..=u64::from(TREES * PER_TREE) {
        let grid = make(seed).generate(SquareTopology::new(3, 3));
        let key: u64 = (0..36)
            .filter(|&bit| grid.is_open(bit / 4, bit % 4))
            .map(|bit| 1 << bit)
            .sum();
        *counts.entry(key).or_insert(0_u32) += 1;
    }

    assert_eq!(counts.len(), 192, "every spanning tree appears");
    let expected = f64::from(PER_TREE);
    let chi_square: f64 = counts
        .values()
        .map(|&count| (f64::from(count) - expected).powi(2) / expected)
        .sum();
    assert!(chi_square < CHI_SQUARE_LIMIT, "chi-square {chi_square:.1}");
}

#[test]
fn reverse_aldous_broder_is_uniform() {
    assert_uniform_on_3x3(ReverseAldousBroder::new);
}

#[test]
fn wilson_and_aldous_broder_are_uniform() {
    assert_uniform_on_3x3(Wilson::new);
    assert_uniform_on_3x3(AldousBroder::new);
}

#[test]
#[should_panic(expected = "every spanning tree appears")]
fn uniformity_check_rejects_a_biased_generator() {
    // Depth-first trees from a fixed start cannot reach every spanning tree.
    assert_uniform_on_3x3(RecursiveBacktracker::new);
}

#[test]
fn true_prim_is_perfect() {
    assert_generates_perfect_mazes(TruePrim::new);
    assert_generates_spanning_forests(TruePrim::new);
    assert_carves_match_grid(&TruePrim::new(3));
}

#[test]
fn weighted_kruskal_is_perfect_for_every_weighting() {
    let directional = EdgeWeights::Directional { bias: 0.8 };
    let noise = EdgeWeights::Noise {
        frequency: 0.2,
        strength: 0.7,
    };
    for weights in [EdgeWeights::Uniform, directional, noise] {
        assert_generates_perfect_mazes(|seed| WeightedKruskal::new(seed, weights));
        assert_generates_spanning_forests(|seed| WeightedKruskal::new(seed, weights));
        assert_carves_match_grid(&WeightedKruskal::new(3, weights));
    }

    assert_generates_perfect_mazes(|seed| TruePrim::new(seed).with_weights(noise));
}

/// Returns the number of open horizontal and vertical passages of a square maze.
fn passage_directions(grid: &PassageGrid<SquareTopology>) -> (usize, usize) {
    let cells = grid.topology().cells();
    let horizontal = cells
        .clone()
        .filter(|&c| grid.is_open(c, SquareTopology::EAST))
        .count();
    let vertical = cells
        .filter(|&c| grid.is_open(c, SquareTopology::SOUTH))
        .count();

    (horizontal, vertical)
}

#[test]
fn directional_weights_favour_horizontal_passages() {
    let topology = SquareTopology::new(20, 20);
    let rivers = EdgeWeights::Directional { bias: 1.0 };

    // Every horizontal passage is lighter than every vertical one, so Kruskal opens all
    // 20 rows completely and joins them with 19 vertical passages.
    let kruskal = WeightedKruskal::new(5, rivers).generate(topology);
    assert_eq!(passage_directions(&kruskal), (380, 19));

    let prim = TruePrim::new(5).with_weights(rivers).generate(topology);
    let (horizontal, vertical) = passage_directions(&prim);
    assert!(
        horizontal > 3 * vertical,
        "{horizontal} horizontal, {vertical} vertical"
    );
}

#[test]
fn fast_forward_aldous_broder_is_uniform() {
    assert_uniform_on_3x3(FastForwardAldousBroder::new);
}

#[test]
fn fast_forward_aldous_broder_spans_every_topology() {
    assert_generates_spanning_forests(FastForwardAldousBroder::new);
}

#[test]
fn fast_forward_aldous_broder_jumps_to_spanning_trees() {
    // Grids large enough that the walk dawdles and jumps, including diagonal passages
    // that may not cross.
    for seed in SEEDS {
        let generator = FastForwardAldousBroder::new(seed);
        assert_spanning_forest(&generator.generate(SquareTopology::new(24, 18)), "square");
        assert_spanning_forest(&generator.generate(Square8Topology::new(16, 12)), "square8");
    }
}
