//! Tests of mission elites.

use super::{MissionExplorer, MissionMeasure, measure};
use crate::collections::HashSet;
use crate::dungeon::Mission;

/// Returns whether the goal can be reached when the keys are picked up as rooms open.
fn completable(mission: &Mission) -> bool {
    let mut open: HashSet<usize> = HashSet::from([mission.start]);
    let mut held: HashSet<usize> = HashSet::new();
    loop {
        held.extend((0..mission.keys.len()).filter(|&k| open.contains(&mission.keys[k])));
        let before = open.len();
        for link in &mission.links {
            let unlocked = link.lock.is_none_or(|lock| held.contains(&lock));
            if unlocked && open.contains(&link.a) {
                open.insert(link.b);
            }
        }

        if open.len() == before {
            return open.contains(&mission.goal);
        }
    }
}

#[test]
#[expect(
    clippy::cast_precision_loss,
    reason = "53 random bits fit the f64 mantissa exactly"
)]
fn every_decoded_mission_can_be_completed() {
    let count = Mission::gene_count(5, 4);
    let mut state = 1_u64;
    for _ in 0..300 {
        let genes: Vec<f64> = (0..count)
            .map(|_| {
                state = state
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1);
                (state >> 11) as f64 / (1_u64 << 53) as f64
            })
            .collect();
        let mission = Mission::from_genes(5, 4, &genes);

        assert!(completable(&mission));
        assert_eq!(
            mission.links.len() + 1,
            mission.occupied.iter().filter(|&&o| o).count()
        );
        for m in [
            MissionMeasure::Rooms,
            MissionMeasure::Locks,
            MissionMeasure::Linearity,
        ] {
            assert!((0.0..=1.0).contains(&measure(&mission, m)));
        }
    }
}

#[test]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "measures lie in 0..=1, so the bin is 0..=7"
)]
fn the_archive_spreads_and_lays_out_dungeons() {
    let elites = MissionExplorer::new(5, 4, [MissionMeasure::Locks, MissionMeasure::Linearity])
        .with_target_rooms(10)
        .with_evaluations(400)
        .run(2);
    let cells: HashSet<[usize; 2]> = elites
        .iter()
        .map(|e| e.measures.map(|m| (m * 7.999) as usize))
        .collect();

    assert!(cells.len() > 8, "{} cells", cells.len());
    assert!(elites.iter().any(|e| e.cost == 0.0));
    for elite in &elites {
        assert_eq!(elite.layout.doors.len(), elite.layout.keys.len());
        assert!(elite.layout.grid.floor_count() > 0);
    }
}

#[test]
fn a_single_room_mission_has_no_lock_share() {
    let mission = Mission::from_genes(2, 2, &vec![0.0; Mission::gene_count(2, 2)]);

    assert_eq!(measure(&mission, MissionMeasure::Locks), 0.0);
    assert_eq!(measure(&mission, MissionMeasure::Linearity), 1.0);
}
