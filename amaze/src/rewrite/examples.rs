//! Example programs for the rewrite engine, in `MarkovJunior`'s XML.

/// A recursive-backtracker maze (after `MarkovJunior`'s `MazeBacktracker`): the red head
/// digs two cells at a time into black rock, leaving green, and backs up over green
/// turning it white once stuck. `W` and `R` are passages, `B` is rock.
pub const MAZE_BACKTRACKER: &str = r#"
<markov values="BRGW" origin="True">
  <one in="RBB" out="GGR"/>
  <one in="RGG" out="WWR"/>
</markov>
"#;

/// A growing-tree maze (after `MarkovJunior`'s `MazeGrowth`): any white cell may grow two
/// cells into black, so the maze branches everywhere. `W` cells and the `A` links between
/// them are passage, `B` is rock.
pub const MAZE_GROWTH: &str = r#"
<one values="BWA" origin="True" in="WBB" out="WAW"/>
"#;

/// A growing blob (after `MarkovJunior`'s `Growth`): white spreads into a random black
/// neighbour, a cell at a time, for a fixed number of steps. `W` is floor, `B` rock.
pub const GROWTH: &str = r#"
<one values="BW" origin="True" in="WB" out="WW" steps="300"/>
"#;
