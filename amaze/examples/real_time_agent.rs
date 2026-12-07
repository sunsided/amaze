//! Lets an LRTA* agent walk an unknown maze again and again, printing how its walks
//! shrink until they follow a shortest path.
//!
//! Run with `cargo run -p amaze --example real_time_agent --features heuristic-search`.

use amaze::generators::{MazeGenerator, Wilson};
use amaze::planning::{RealTimeAgent, shortest_path};
use amaze::postprocess::braid;
use amaze::topology::{SquareTopology, Topology};

/// Generates a braided maze and prints each trial's walk length against the shortest path.
fn main() {
    let mut maze = Wilson::new(11).generate(SquareTopology::new(24, 16));
    braid(&mut maze, 0.3, 11);
    let goal = maze.topology().cell_count() - 1;
    let shortest = shortest_path(&maze, 0, goal).expect("a braided maze stays connected");
    println!("shortest path: {} steps", shortest.len() - 1);

    let mut agent = RealTimeAgent::new(&maze, 0, goal);
    for trial in 1..=100 {
        let walk = agent.trial().expect("the goal is reachable");
        println!("trial {trial:>3}: walked {} steps", walk.len() - 1);
        if walk == shortest {
            println!("converged after {trial} trials");
            break;
        }
    }
}
