//! Explores a generator with MAP-Elites and prints its archive as a table.
//!
//! Run with `cargo run -p amaze --example explore --features evolve --release [generator]`.

use amaze::evolve::{Explorer, Measure};
use amaze::registry;

/// Explores caves (or the generator named on the command line) along open share and dead
/// ends, and prints how connected the best map of each archive cell is.
fn main() {
    let id = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "caves".to_owned());
    let generator = registry::find(&id).expect("run `amaze list` for the generator ids");
    let bins = 8;
    let elites = Explorer::new(generator, [Measure::Open, Measure::DeadEnds])
        .with_bins(bins)
        .with_evaluations(1_000)
        .run(1);

    println!(
        "{}: {} of {} cells filled",
        generator.name,
        elites.len(),
        bins * bins
    );
    println!(
        "Rows: dead-end share; columns: open share; '#' connected, '+' mostly, '.' scattered\n"
    );
    let mut table = vec![vec![' '; bins]; bins];
    for elite in &elites {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::cast_precision_loss,
            reason = "shares in 0..=1"
        )]
        let [x, y] = elite
            .measures
            .map(|m| ((m * bins as f64) as usize).min(bins - 1));
        table[y][x] = match elite.disconnected {
            d if d < 0.01 => '#',
            d if d < 0.2 => '+',
            _ => '.',
        };
    }

    for row in table.iter().rev() {
        println!("  |{}|", row.iter().collect::<String>());
    }

    if let Some(elite) = elites
        .iter()
        .min_by(|a, b| a.disconnected.total_cmp(&b.disconnected))
    {
        println!("\nBest connected: ?{}", generator.to_query(&elite.settings));
    }
}
