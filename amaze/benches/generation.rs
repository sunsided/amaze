//! Benchmarks of the maze generators on square and hexagonal grids.

use amaze::generators::{
    BinaryTree4, Eller4, GrowingTree4, HuntAndKill4, Kruskal4, MazeGenerator2D, MixedCell, Prim4,
    RecursiveBacktracker4, Sidewinder4, Wilson4,
};
use criterion::measurement::WallTime;
use criterion::{BenchmarkGroup, BenchmarkId, Criterion};

#[cfg(feature = "generators-hex")]
use amaze::generators::{AldousBroder6, GrowingTree6, MazeGenerator6D, RecursiveBacktracker6};

/// The grid side lengths in cells, with their benchmark labels.
const SIZES: [(usize, &str); 3] = [(16, "16x16"), (64, "64x64"), (256, "256x256")];

/// The seed of every generator, so each run builds the same mazes.
const SEED: u64 = 1337;

/// Returns the square-grid generators to measure, with their benchmark names.
fn square_generators() -> Vec<(&'static str, Box<dyn MazeGenerator2D>)> {
    vec![
        (
            "recursive_backtracker",
            Box::new(RecursiveBacktracker4::new_from_seed(SEED)),
        ),
        (
            "growing_tree",
            Box::new(GrowingTree4::<MixedCell>::new_from_seed(SEED)),
        ),
        ("kruskal", Box::new(Kruskal4::new_from_seed(SEED))),
        ("eller", Box::new(Eller4::new_from_seed(SEED))),
        ("wilson", Box::new(Wilson4::new_from_seed(SEED))),
        ("hunt_and_kill", Box::new(HuntAndKill4::new_from_seed(SEED))),
        ("sidewinder", Box::new(Sidewinder4::new_from_seed(SEED))),
        ("binary_tree", Box::new(BinaryTree4::new_from_seed(SEED))),
        ("prim", Box::new(Prim4::new_from_seed(SEED))),
    ]
}

/// Returns the hexagonal-grid generators to measure, with their benchmark names.
#[cfg(feature = "generators-hex")]
fn hex_generators() -> Vec<(&'static str, Box<dyn MazeGenerator6D>)> {
    use amaze::generators::NewestCell;

    vec![
        (
            "hex_recursive_backtracker",
            Box::new(RecursiveBacktracker6::new_from_seed(SEED)),
        ),
        (
            "hex_growing_tree",
            Box::new(GrowingTree6::<NewestCell>::new_from_seed(SEED)),
        ),
        (
            "hex_aldous_broder",
            Box::new(AldousBroder6::new_from_seed(SEED)),
        ),
    ]
}

/// Measures `generate` under `name` for each size in [`SIZES`].
///
/// The maze that `generate` returns goes back to criterion, so the work is not
/// optimized away.
fn bench_sizes<G, M>(group: &mut BenchmarkGroup<'_, WallTime>, name: &str, generate: G)
where
    G: Fn(usize) -> M,
{
    for &(size, label) in &SIZES {
        let id = BenchmarkId::new(name, label);
        group.bench_with_input(id, &size, |b, &size| b.iter(|| generate(size)));
    }
}

/// Measures every generator on every size, ten samples each.
fn bench_generators(c: &mut Criterion) {
    let mut group = c.benchmark_group("generators");
    group.sample_size(10);

    for (name, generator) in square_generators() {
        bench_sizes(&mut group, name, |size| generator.generate(size, size));
    }

    #[cfg(feature = "generators-hex")]
    for (name, generator) in hex_generators() {
        bench_sizes(&mut group, name, |size| generator.generate(size, size));
    }

    group.finish();
}

/// Runs the benchmarks with the command-line options of criterion.
fn main() {
    let mut criterion = Criterion::default().configure_from_args();
    bench_generators(&mut criterion);
    criterion.final_summary();
}
