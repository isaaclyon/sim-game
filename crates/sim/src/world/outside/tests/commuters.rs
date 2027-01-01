//! People from outside who work in town (ADR 0106).

use super::{SEEDS, Town};
use crate::power::PlantKind;
use crate::world::Command;
use crate::world::outside::Errand;
use crate::zone::Zone;

/// Shops in the middle rows, homes in the first, industry behind: more jobs than people.
pub fn works(seed: u64) -> Town {
    let mut t = Town::new(seed, 5, Zone::IndustrialLow);
    t.paint(0, 5, Zone::ResidentialLow);
    t.w.apply(Command::SetFires { on: false });
    let (x, y) = t.at(-60.0, 100.0);
    let kind = PlantKind::Coal;
    assert!(t.w.apply(Command::PlacePlant { kind, x, y }));
    t
}

fn on_the_way(t: &Town) -> usize {
    (t.w.outside.cars.iter())
        .filter(|c| matches!(c.errand, Errand::ToWork(_)))
        .count()
}

/// Runs until `n` are on their way to work.
fn until_on_the_way(t: &mut Town, n: usize) {
    for _ in 0..1000 {
        t.run(10);
        if on_the_way(t) >= n {
            return;
        }
    }
    panic!("nobody comes to work");
}

#[test]
fn they_fill_jobs_left_open_and_go_home() {
    for seed in SEEDS {
        let mut t = works(seed);
        until_on_the_way(&mut t, 3);
        t.run(4800);
        let n = t.w.commuters();
        assert!(n > 4, "{n}");
        // At four in the morning nearly all are gone, and so are their cars.
        while !(14_000..15_000).contains(&t.w.second_of_day()) {
            t.run(10);
        }
        let parked = (0..200).filter(|&s| t.w.parking.has_outsider(s)).count();
        // Of those who work here by now: more came since the count above.
        let n = t.w.commuters();
        assert!(parked * 4 <= n as usize, "{parked} of {n} still parked");
        let s = t.w.stats();
        assert!(s.despawned_stuck < 10, "{} stuck", s.despawned_stuck);
        assert_eq!(s.commuters, t.w.commuters());
    }
}

#[test]
fn a_cut_road_keeps_them_away_and_loses_nobody() {
    for seed in [SEEDS[1]] {
        let mut t = works(seed);
        until_on_the_way(&mut t, 3);
        for wait in [0, 4, 15, 40] {
            assert!(t.cut());
            t.run(wait);
            assert!(t.w.apply(Command::Undo));
            t.run(wait + 5);
            assert!(t.w.apply(Command::Redo));
            t.run(wait);
            assert!(t.link());
            t.run(20);
        }
        // Those whose cars were taken off the road come again.
        until_on_the_way(&mut t, 1);
        assert!(t.cut());
        t.run(4 * 4800);
        assert_eq!((t.w.commuters(), on_the_way(&t)), (0, 0));
        assert!(t.link());
        until_on_the_way(&mut t, 2);
    }
}

#[test]
fn workplaces_rezoned_while_they_are_about() {
    let mut t = works(SEEDS[0]);
    until_on_the_way(&mut t, 3);
    for zone in [Zone::None, Zone::ResidentialLow, Zone::IndustrialLow] {
        for row in 1..5 {
            let z = if zone == Zone::IndustrialLow && row == 1 {
                Zone::CommercialLow
            } else {
                zone
            };
            t.paint(row, 5, z);
            t.run(25);
        }
        t.run(600);
    }
    until_on_the_way(&mut t, 2);
}

#[test]
fn residents_take_their_jobs() {
    let mut t = works(SEEDS[0]);
    until_on_the_way(&mut t, 3);
    t.run(2400);
    let before = t.w.commuters();
    assert!(before > 4);
    for row in 2..5 {
        t.paint(row, 5, Zone::ResidentialLow);
    }
    t.run(3 * 4800);
    assert!(t.w.commuters() < before);
    // No outsider holds a job a resident without one could have had for long.
    let s = t.w.stats();
    assert!(
        s.commuters == 0 || s.unemployed * 10 <= s.population,
        "{s:?}"
    );
}
