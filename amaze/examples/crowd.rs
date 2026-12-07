//! Prints a crowd of agents walking through a cave, step by step.
//!
//! Run with `cargo run -p amaze --example crowd --features crowds --release`.

use amaze::crowds::{Crowd, Planner};
use amaze::dungeon::CaveDungeon;
use amaze::preamble::GridCoord2D;

/// Plans 12 agents with PIBT and prints the first, middle and last step.
fn main() {
    let (width, height) = (48, 24);
    let cave = CaveDungeon::new(3).generate(width, height);
    let crowd = Crowd::on_dungeon(&cave, 12, 1, Planner::Pibt).expect("the cave has room");
    let makespan = crowd.makespan();
    for time in [0, makespan / 2, makespan] {
        println!("Step {time} of {makespan}:");
        let positions = crowd.positions_at(time);
        for y in 0..height {
            let row: String = (0..width)
                .map(|x| {
                    let coord = GridCoord2D::new(x, y);
                    match positions.iter().position(|&p| p == coord) {
                        Some(agent) => char::from(b'a' + u8::try_from(agent).unwrap_or(0)),
                        None if cave.is_floor(coord) => '.',
                        None => '#',
                    }
                })
                .collect();
            println!("{row}");
        }

        println!();
    }
}
