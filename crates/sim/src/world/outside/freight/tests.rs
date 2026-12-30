//! Goods come and go, and nothing about them is lost or stuck.

use super::{Leg, Partner, Trade};
use crate::building::BuildingId;
use crate::power::PlantKind;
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

/// Three rows of homes, and workplaces all round behind them: shops and makers back to back on many junctions.
fn working_town(days: u32) -> Town {
    let mut t = Town::new(1, 8, Zone::IndustrialLow);
    for row in [0, 1, 2] {
        t.paint(row, 8, Zone::ResidentialLow);
    }
    t.w.apply(Command::SetFires { on: false });
    for (u, v) in [(-60.0, 100.0), (-60.0, 300.0)] {
        let (x, y) = t.at(u, v);
        let kind = PlantKind::Coal;
        t.w.apply(Command::PlacePlant { kind, x, y });
    }
    for _ in 0..10 * days * DAY {
        t.w.tick();
    }
    t
}

fn made(t: &Town, trade: Trade) -> Vec<BuildingId> {
    let of = |(b, g): (BuildingId, super::Goods)| (g.trade == trade).then_some(b);
    traders(t).into_iter().filter_map(of).collect()
}

#[test]
fn neighbours_on_one_junction_trade_with_others() {
    let mut t = working_town(3);
    let (shops, makers) = (made(&t, Trade::Sells), made(&t, Trade::Makes));
    let next_door: Vec<_> = (shops.iter())
        .filter(|&&s| {
            let at = t.w.building_node(s);
            makers.iter().any(|&m| t.w.building_node(m) == at)
        })
        .copied()
        .collect();
    assert!(next_door.len() > 2, "{next_door:?} of {shops:?}");
    // Every maker has a load ready, the neighbour too.
    for &m in &makers {
        t.w.outside.freight.due[m as usize] = 1;
    }
    for &s in &next_door {
        let from =
            t.w.supplier(s)
                .expect("somebody has goods")
                .expect("in town");
        assert_ne!(t.w.building_node(from), t.w.building_node(s));
    }
    for day in 0..12 {
        for _ in 0..10 * DAY {
            t.w.tick();
        }
        assert_eq!(short(&t), 0, "day {day}: {:?}", traders(&t));
    }
}

#[test]
fn a_shop_asks_another_after_a_truck_that_never_came() {
    let mut t = working_town(3);
    let makers = made(&t, Trade::Makes);
    let shop = made(&t, Trade::Sells)[0];
    // Nothing on the road and every load ready: whom it asks is up to the shop alone.
    while trucks(&t) > 0 {
        t.w.outside.freight.next = u64::MAX;
        t.w.tick();
    }
    let now = t.w.totals.tick;
    for &m in &makers {
        t.w.outside.freight.due[m as usize] = now - 50;
    }
    let mut asked = Vec::new();
    for _ in 0..makers.len() + 1 {
        t.w.outside.freight.due[shop as usize] = now;
        t.w.outside.freight.next = 0;
        t.w.look_at_goods(shop);
        let haul = |h: &&super::Haul| h.to == Some(shop);
        let hauls = &t.w.outside.freight.hauls;
        let haul = *hauls.iter().flatten().find(haul).expect("a truck");
        asked.push(haul.from);
        // As a jam it is taken out of does, once it has tried again often enough.
        let agent = haul.agent();
        while trucks(&t) > 0 {
            t.w.outsider_lost(agent);
        }
        let due = |m: &BuildingId| t.w.outside.freight.due[*m as usize];
        assert!(makers.iter().all(|m| due(m) == now - 50), "a load is lost");
    }
    assert!(asked[0].is_some() && asked[1].is_none(), "{asked:?}");
    let mut all = asked.clone();
    all.sort_unstable();
    all.dedup();
    assert!(
        all.len() > 2 && asked.windows(2).all(|w| w[0] != w[1]),
        "{asked:?}"
    );
}
