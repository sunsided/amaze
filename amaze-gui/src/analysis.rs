//! Analysis of the map on the canvas for the overlays: distances, the longest path, dead
//! ends, chokepoints and texture metrics, computed once per map and distance source.
//!
//! Every map kind becomes the same graph first: maze cells joined by open passages, or
//! floor tiles joined to their edge neighbours. The measures then work on that graph alone.

use std::collections::VecDeque;

use amaze::chokepoints::Chokepoints;
use amaze::dungeon::DungeonGrid;
use amaze::preamble::{GetCoordinateBounds2D, GridCoord2D, Wall4Grid, Wall6Grid};
use amaze::stats::Texture;
use amaze::topology::{PassageGrid, SquareTopology, Topology};

/// The map as a graph: which cells can be walked on and which of them join.
struct Graph {
    /// Cells per row.
    width: usize,
    /// The walkable neighbours of each cell, by index; empty for walls.
    adjacency: Vec<Vec<usize>>,
    /// Whether each cell can be walked on.
    walkable: Vec<bool>,
}

/// One measure shown in the metrics HUD.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Metric {
    /// What is measured, in sentence case.
    pub(crate) label: &'static str,
    /// The value, formatted.
    pub(crate) value: String,
    /// One sentence on what the value means.
    pub(crate) hint: &'static str,
}

/// What the overlays show of one map.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Analysis {
    /// Cells per row.
    pub(crate) width: usize,
    /// Steps from the distance source to each cell; `None` for walls and unreachable cells.
    pub(crate) distance: Vec<Option<usize>>,
    /// The largest finite distance, at least one.
    pub(crate) farthest: usize,
    /// Walkable neighbours of each cell.
    pub(crate) degree: Vec<usize>,
    /// Whether each cell is a dead end: walkable with exactly one way on.
    pub(crate) dead_ends: Vec<bool>,
    /// Whether each cell is an articulation point: removing it splits the map.
    pub(crate) chokepoints: Vec<bool>,
    /// The chokepoints worth marking: those not inside a run of corridor, where every
    /// cell is a chokepoint and a mark per cell would hide the map.
    pub(crate) gates: Vec<bool>,
    /// Whether the map is a perfect maze, where every cell but the dead ends is a
    /// chokepoint and the overlay would say nothing.
    pub(crate) perfect: bool,
    /// The longest shortest path, between the two cells farthest apart, by index.
    pub(crate) solution: Vec<usize>,
    /// The measures for the HUD.
    pub(crate) metrics: Vec<Metric>,
}

impl Analysis {
    /// Analyses a square maze, with distances from `source` or from one end of the
    /// longest path.
    pub(crate) fn of_maze(maze: &Wall4Grid, source: Option<usize>) -> Self {
        let grid = PassageGrid::<SquareTopology>::from(maze);
        let texture = Texture::measure(&grid);

        Self::of(
            &passages(&grid, maze.width()),
            source,
            maze_metrics(&texture),
        )
    }

    /// Analyses a hex maze, with distances from `source` or from one end of the longest
    /// path.
    #[cfg(feature = "generators-hex")]
    pub(crate) fn of_hex_maze(maze: &Wall6Grid, source: Option<usize>) -> Self {
        let grid = PassageGrid::<amaze::topology::HexTopology>::from(maze);
        let texture = Texture::measure(&grid);

        Self::of(
            &passages(&grid, maze.width()),
            source,
            maze_metrics(&texture),
        )
    }

    /// Analyses the floor of a dungeon or cave, with distances from `source` or from one
    /// end of the longest path.
    pub(crate) fn of_dungeon(dungeon: &DungeonGrid, source: Option<usize>) -> Self {
        let graph = floor(dungeon);
        let floor = graph.walkable.iter().filter(|&&w| w).count();
        #[expect(clippy::cast_precision_loss, reason = "tile counts are small")]
        let share = floor as f64 / graph.walkable.len().max(1) as f64;
        let metrics = vec![Metric {
            label: "Floor",
            value: percent(share),
            hint: "Share of the map that can be walked on.",
        }];

        Self::of(&graph, source, metrics)
    }

    /// Analyses `graph` and appends the measures every map kind shares to `metrics`.
    fn of(graph: &Graph, source: Option<usize>, mut metrics: Vec<Metric>) -> Self {
        let solution = longest_path(graph);
        let source = source
            .filter(|&s| graph.walkable.get(s).copied().unwrap_or(false))
            .or_else(|| solution.first().copied());
        let distance = source.map_or_else(|| vec![None; graph.walkable.len()], |s| bfs(graph, s).0);
        let degree: Vec<usize> = graph.adjacency.iter().map(Vec::len).collect();
        let dead_ends: Vec<bool> = degree.iter().map(|&d| d == 1).collect();
        let chokepoints = Chokepoints::of(&graph.adjacency).articulation;
        let perfect = is_perfect(graph, &degree, &distance);
        let gates = gates(graph, &chokepoints);

        let count = |cells: &[bool]| cells.iter().filter(|&&c| c).count();
        metrics.extend([
            Metric {
                label: "Longest path",
                value: format!("{} steps", solution.len().saturating_sub(1)),
                hint: "Steps between the two cells farthest apart.",
            },
            Metric {
                label: "Dead ends",
                value: count(&dead_ends).to_string(),
                hint: "Cells with exactly one way on.",
            },
            Metric {
                label: "Chokepoints",
                value: if perfect {
                    "every junction".to_owned()
                } else {
                    count(&chokepoints).to_string()
                },
                hint: "Cells whose removal splits the map in two.",
            },
        ]);

        Self {
            width: graph.width,
            farthest: distance.iter().flatten().copied().max().unwrap_or(0).max(1),
            distance,
            degree,
            dead_ends,
            chokepoints,
            gates,
            perfect,
            solution,
            metrics,
        }
    }
}

/// Returns the graph of a maze `width` cells wide: cells joined by open passages.
fn passages<T: Topology>(grid: &PassageGrid<T>, width: usize) -> Graph {
    let adjacency: Vec<Vec<usize>> = grid
        .topology()
        .cells()
        .map(|cell| grid.open_neighbours(cell).collect())
        .collect();

    Graph {
        width,
        walkable: vec![true; adjacency.len()],
        adjacency,
    }
}

/// Returns the graph of a dungeon: floor tiles joined to the floor tiles beside them.
fn floor(dungeon: &DungeonGrid) -> Graph {
    let (width, height) = (dungeon.width(), dungeon.height());
    let walkable: Vec<bool> = (0..width * height)
        .map(|i| dungeon.is_floor(GridCoord2D::new(i % width, i / width)))
        .collect();
    let adjacency = (0..width * height)
        .map(|i| {
            if !walkable[i] {
                return Vec::new();
            }

            let (x, y) = (i % width, i / width);
            [
                (x > 0).then(|| i - 1),
                (x + 1 < width).then(|| i + 1),
                (y > 0).then(|| i - width),
                (y + 1 < height).then(|| i + width),
            ]
            .into_iter()
            .flatten()
            .filter(|&n| walkable[n])
            .collect()
        })
        .collect();

    Graph {
        width,
        adjacency,
        walkable,
    }
}

/// Returns the steps from `source` to every cell and the cell each was reached from.
fn bfs(graph: &Graph, source: usize) -> (Vec<Option<usize>>, Vec<usize>) {
    let mut distance = vec![None; graph.adjacency.len()];
    let mut parent: Vec<usize> = (0..graph.adjacency.len()).collect();
    let mut queue = VecDeque::from([source]);
    distance[source] = Some(0);
    while let Some(cell) = queue.pop_front() {
        let next = distance[cell].map_or(0, |d| d + 1);
        for &n in &graph.adjacency[cell] {
            if distance[n].is_none() {
                distance[n] = Some(next);
                parent[n] = cell;
                queue.push_back(n);
            }
        }
    }

    (distance, parent)
}

/// Returns the longest shortest path of the region holding the first walkable cell, from
/// one end to the other: two breadth-first searches, which is exact on trees and close on
/// other graphs.
fn longest_path(graph: &Graph) -> Vec<usize> {
    let Some(first) = graph.walkable.iter().position(|&w| w) else {
        return Vec::new();
    };

    let far = |distance: &[Option<usize>]| {
        (0..distance.len())
            .max_by_key(|&i| distance[i].map_or(0, |d| d + 1))
            .unwrap_or(first)
    };
    let start = far(&bfs(graph, first).0);
    let (distance, parent) = bfs(graph, start);
    let mut path = vec![far(&distance)];
    while let Some(&cell) = path.last().filter(|&&c| parent[c] != c) {
        path.push(parent[cell]);
    }

    path.reverse();
    path
}

/// Returns the chokepoints that are not inside a corridor run: a chokepoint with two
/// exits, both chokepoints too, is skipped.
fn gates(graph: &Graph, chokepoints: &[bool]) -> Vec<bool> {
    graph
        .adjacency
        .iter()
        .enumerate()
        .map(|(cell, next)| {
            let inside_run = next.len() == 2 && next.iter().all(|&n| chokepoints[n]);
            chokepoints[cell] && !inside_run
        })
        .collect()
}

/// Returns whether the graph is a perfect maze: connected and without loops.
fn is_perfect(graph: &Graph, degree: &[usize], distance: &[Option<usize>]) -> bool {
    let cells = graph.walkable.iter().filter(|&&w| w).count();
    let passages = degree.iter().sum::<usize>() / 2;
    let reached = distance.iter().flatten().count();

    cells > 0 && reached == cells && passages + 1 == cells
}

/// Returns Pullen's texture measures as HUD metrics.
fn maze_metrics(texture: &Texture) -> Vec<Metric> {
    vec![
        Metric {
            label: "River",
            value: format!("{:.1}", texture.river),
            hint: "Mean length of corridor runs: high for long winding corridors.",
        },
        Metric {
            label: "Branching",
            value: percent(texture.branching),
            hint: "Share of cells where the maze forks.",
        },
        Metric {
            label: "Bias",
            value: format!("{:+.2}", texture.bias),
            hint: "Horizontal minus vertical passages, from -1 to +1.",
        },
        Metric {
            label: "Solution",
            value: percent(texture.solution_ratio),
            hint: "Share of cells on the longest path.",
        },
    ]
}

/// Formats a ratio as a whole percentage.
fn percent(ratio: f64) -> String {
    format!("{:.0} %", ratio * 100.0)
}

/// Tests of the analysis.
#[cfg(test)]
mod tests {
    use super::*;
    use amaze::dungeon::TileType;

    /// A corridor of five floor tiles has two dead ends, three chokepoints and a longest
    /// path of four steps, and distances count from the given source.
    #[test]
    fn a_corridor_has_two_dead_ends_and_three_chokepoints() {
        let mut dungeon = DungeonGrid::new(5, 3);
        (0..5).for_each(|x| dungeon.set(GridCoord2D::new(x, 1), TileType::Floor));
        let analysis = Analysis::of_dungeon(&dungeon, Some(5));

        assert_eq!(analysis.dead_ends.iter().filter(|&&d| d).count(), 2);
        assert_eq!(analysis.chokepoints.iter().filter(|&&c| c).count(), 3);
        assert_eq!(analysis.gates.iter().filter(|&&g| g).count(), 2);
        assert_eq!(analysis.solution.len(), 5);
        assert_eq!(analysis.distance[9], Some(4));
        assert_eq!(analysis.distance[0], None);
        assert!(analysis.perfect);
    }

    /// The longest path of a perfect maze runs between two dead ends, and distances
    /// default to one end of it.
    #[test]
    fn a_perfect_maze_measures_from_its_longest_path() {
        let maze =
            crate::generate::generate_maze(crate::state::AlgorithmChoice::GrowingTree, 3, 12, 9);
        let analysis = Analysis::of_maze(&maze, None);
        let (start, end) = (analysis.solution[0], *analysis.solution.last().unwrap());

        assert!(analysis.perfect);
        assert!(analysis.dead_ends[start] && analysis.dead_ends[end]);
        assert_eq!(analysis.distance[start], Some(0));
        assert_eq!(analysis.distance[end], Some(analysis.solution.len() - 1));
    }
}
