//! Goods come and go, and nothing about them is lost or stuck.

use super::{Leg, Partner, Trade};
use crate::building::BuildingId;
use crate::world::outside::tests::{Town, works};
use crate::world::{Command, Need};
use crate::zone::Zone;

const DAY: u32 = 4800;

fn traders(t: &Town) -> Vec<(BuildingId, super::Goods)> {
    (t.w.buildings.active_buildings())
        .filter_map(|b| Some((b, t.w.goods_at(b)?)))
        .collect()
}

fn short(t: &Town) -> usize {
    traders(t).iter().filter(|(_, g)| g.short).count()
}

fn trucks(t: &Town) -> usize {
    t.w.outside.freight.under_way()
}

fn until_trucks(t: &mut Town, n: usize) {
    for _ in 0..1000 {
        t.run(10);
        if trucks(t) >= n {
            return;
        }
    }
    panic!("no trucks");
}

#[test]
fn goods_come_from_town_and_from_outside_and_go_both_ways() {
    let mut t = works(1);
    let (mut most, mut stood) = (0, 0);
    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..4 * DAY / 10 {
        t.run(10);
        most = most.max(trucks(&t));
        let at_doors = t.w.standing_trucks().len();
        stood = stood.max(at_doors);
        for (_, g) in traders(&t) {
            seen.insert((g.trade == Trade::Sells, g.partner as u8));
        }
    }
    assert!((1..30).contains(&most), "{most} trucks at once");
    assert!(stood > 0, "none stands at a door");
    for want in [(true, Partner::Town), (false, Partner::Town)] {
        assert!(
            seen.contains(&(want.0, want.1 as u8)),
            "{want:?} in {seen:?}"
        );
    }
    assert!(
        seen.iter().any(|s| s.1 == Partner::Outside as u8),
        "{seen:?}"
    );
    assert_eq!(short(&t), 0, "{:?}", traders(&t));
    assert!(t.w.stats().despawned_stuck < 10);
}

#[test]
fn a_town_cut_off_earns_less_and_recovers_with_the_road() {
    let mut t = works(1);
    t.run(3 * DAY);
    let jobs = |t: &Town| t.w.tax_totals().1;
    assert!(jobs(&t) > 0 && short(&t) == 0);
    assert!(t.cut());
    t.run(DAY);
    assert_eq!(short(&t), 0, "not at once");
    let before = jobs(&t);
    t.run(DAY);
    // What the town makes still gets to its shops.
    until_trucks(&mut t, 1);
    // Without anybody there to make any, they run out.
    for row in [2, 3] {
        t.paint(row, 5, Zone::None);
    }
    t.run(4 * DAY);
    assert!(short(&t) > 0);
    assert!(jobs(&t) < before, "{} of {before}", jobs(&t));
    assert!(
        t.w.advice()
            .iter()
            .any(|a| a.need == Need::Goods && a.at.is_some())
    );
    for (b, _) in traders(&t).iter().filter(|(_, g)| g.short) {
        assert!(t.w.buildings.active[*b as usize]);
        assert_eq!(t.w.building_tax(*b).0, 0);
    }
    assert!(t.link());
    t.run(2 * DAY);
    assert_eq!(short(&t), 0);
    assert!(!t.w.advice().iter().any(|a| a.need == Need::Goods));
}

#[test]
fn edits_under_trucks_lose_no_load() {
    for seed in [1, 3] {
        let mut t = works(seed);
        until_trucks(&mut t, 2);
        for wait in [0, 6, 17, 45, 3] {
            assert!(t.cut());
            t.run(wait);
            assert!(t.w.apply(Command::Undo));
            t.run(wait + 9);
            assert!(t.w.apply(Command::Redo));
            t.run(wait);
            assert!(t.link());
            t.run(30);
        }
        until_trucks(&mut t, 2);
        // The buildings they stand at or are bound for are gone.
        for row in 1..5 {
            t.paint(row, 5, Zone::None);
            t.run(20);
        }
        t.run(900);
        let still = (t.w.outside.freight.hauls.iter().flatten())
            .filter(|h| h.leg != Leg::Leaving)
            .count();
        assert_eq!(still, trucks(&t));
        for row in 1..5 {
            t.paint(row, 5, Zone::CommercialLow);
        }
        until_trucks(&mut t, 1);
    }
}
