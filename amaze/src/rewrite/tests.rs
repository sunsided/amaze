//! Tests of the rewrite engine.

use super::{ParseError, Program, examples};
use crate::collections::{HashSet, VecDeque};

/// Returns how many 4-connected groups the cells holding one of `open` form.
fn groups(rows: &[String], open: &[char]) -> usize {
    let grid: Vec<Vec<char>> = rows.iter().map(|r| r.chars().collect()).collect();
    let (width, height) = (grid[0].len(), grid.len());
    let mut seen = HashSet::new();
    let mut count = 0;
    for y in 0..height {
        for x in 0..width {
            if !open.contains(&grid[y][x]) || !seen.insert((x, y)) {
                continue;
            }

            count += 1;
            let mut queue = VecDeque::from([(x, y)]);
            while let Some((cx, cy)) = queue.pop_front() {
                for (nx, ny) in [
                    (cx.wrapping_sub(1), cy),
                    (cx + 1, cy),
                    (cx, cy.wrapping_sub(1)),
                    (cx, cy + 1),
                ] {
                    if nx < width
                        && ny < height
                        && open.contains(&grid[ny][nx])
                        && seen.insert((nx, ny))
                    {
                        queue.push_back((nx, ny));
                    }
                }
            }
        }
    }

    count
}

/// Returns whether some 2 × 2 square holds only `open` cells.
fn has_open_square(rows: &[String], open: &[char]) -> bool {
    let grid: Vec<Vec<char>> = rows.iter().map(|r| r.chars().collect()).collect();
    (0..grid.len() - 1).any(|y| {
        (0..grid[0].len() - 1).any(|x| {
            [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)]
                .iter()
                .all(|&(a, b)| open.contains(&grid[b][a]))
        })
    })
}

#[test]
fn backtracker_programs_carve_perfect_looking_mazes() {
    let program = Program::parse(examples::MAZE_BACKTRACKER).unwrap();
    for seed in 0..4 {
        let rows = program.run(21, 15, seed);
        let open = ['W', 'R'];
        let cells = rows
            .iter()
            .flat_map(|r| r.chars())
            .filter(|c| open.contains(c))
            .count();

        assert!(rows.iter().all(|r| !r.contains('G')), "seed {seed}");
        assert_eq!(groups(&rows, &open), 1, "seed {seed}");
        assert!(!has_open_square(&rows, &open), "seed {seed}");
        // The origin (10, 7) fixes an 11 × 7 lattice of cells two apart; a spanning tree
        // over it has 77 cells and 76 two-tile links.
        assert_eq!(cells, 2 * 77 - 1, "seed {seed}");
    }
}

#[test]
fn growth_mazes_span_the_lattice() {
    let rows = Program::parse(examples::MAZE_GROWTH)
        .unwrap()
        .run(21, 15, 2);

    // `A` marks the dug link between two white cells; both are passage.
    assert_eq!(groups(&rows, &['W', 'A']), 1);
    assert!(!has_open_square(&rows, &['W', 'A']));
    assert!(rows.iter().any(|r| r.contains('A')));
}

#[test]
fn prl_with_steps_and_chance_scatters_once() {
    let rows = Program::parse(r#"<prl values="BW" in="B" out="W" p="0.5" steps="1"/>"#)
        .unwrap()
        .run(40, 40, 1);
    let white = rows
        .iter()
        .flat_map(|r| r.chars())
        .filter(|&c| c == 'W')
        .count();

    assert!((600..1000).contains(&white), "{white}");
}

#[test]
fn symmetry_lists_each_distinct_orientation() {
    let program = Program::parse(r#"<one values="BRG" in="RBB" out="GGR"/>"#).unwrap();
    let fixed = Program::parse(r#"<one values="BRG" in="RBB" out="GGR" symmetry="()"/>"#).unwrap();

    assert_eq!(program.root.rules.len(), 4);
    assert_eq!(fixed.root.rules.len(), 1);
    let corner = Program::parse(r#"<one values="BW" in="WB/BB" out="WW/BB"/>"#).unwrap();
    assert_eq!(corner.root.rules.len(), 8);
}

#[test]
fn growth_stops_after_its_steps_in_one_blob() {
    let rows = Program::parse(examples::GROWTH).unwrap().run(40, 30, 1);
    let white = rows
        .iter()
        .flat_map(|r| r.chars())
        .filter(|&c| c == 'W')
        .count();

    assert_eq!(white, 301);
    assert_eq!(groups(&rows, &['W']), 1);
}

#[test]
fn bad_programs_are_rejected() {
    assert_eq!(
        Program::parse("<one in='B' out='W'/>"),
        Err(ParseError::MissingAttribute("values"))
    );
    assert_eq!(
        Program::parse("<blob values='BW'/>"),
        Err(ParseError::UnknownTag("blob".into()))
    );
    assert_eq!(
        Program::parse("<one values='BW' in='BX' out='WW'/>"),
        Err(ParseError::UnknownValue('X'))
    );
    assert_eq!(
        Program::parse("<one values='BW' in='BB' out='W'/>"),
        Err(ParseError::RuleShape)
    );
    assert!(matches!(
        Program::parse("<sequence values='BW'><one in='B' out='W'/>"),
        Err(ParseError::Syntax(_))
    ));
}

#[test]
fn deep_nesting_is_refused_instead_of_overflowing_the_stack() {
    let deep = 200_000;
    let text = format!(
        "<sequence values='BW'>{}{}</sequence>",
        "<sequence>".repeat(deep),
        "</sequence>".repeat(deep)
    );
    assert!(matches!(Program::parse(&text), Err(ParseError::Syntax(_))));
}

#[test]
fn same_seed_gives_same_grid() {
    let program = Program::parse(examples::GROWTH).unwrap();

    assert_eq!(program.run(30, 20, 3), program.run(30, 20, 3));
    assert_ne!(program.run(30, 20, 3), program.run(30, 20, 4));
}
