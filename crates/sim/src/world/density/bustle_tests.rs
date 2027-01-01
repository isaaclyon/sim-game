//! Who passes where, and the shops that follow them (ADR 0112).
use super::outlook::Hold;
use super::tests::{count, run, town};
use super::*;
use crate::Command;
use crate::road::RoadClass;

/// A lot of block `k` in the row of the test town, in the middle of its south side or at its west end.
fn lot_at(w: &World, k: f32, corner: bool) -> LotId {
    let at = if corner { 12.0 } else { 55.0 };
    let (x, y) = (600.0 + k * 110.0 + at, 612.0);
    (w.zones.index_at((x, y)))
        .and_then(|c| w.lots.owner(c))
        .expect("a lot")
}

/// As if many lived nearby and `people` passed on foot every day along the street south of the blocks, and
/// nobody elsewhere.
fn send_along_the_south(w: &mut World, people: f32, secs: u32) {
    for _ in 0..secs / 2 {
        w.bustle.homes.fill(600.0);
        for road in 0..w.bustle.passing.len() {
            let lane = road * 2;
            let (a, b) = (w.roads.lane_from[lane], w.roads.lane_to[lane]);
            let south = [a, b].iter().all(|&n| w.roads.node_y[n as usize] < 610.0);
            w.bustle.passing[road] = [if south { people } else { 0.0 }, 0.0];
        }
        run(w, 2);
    }
}

/// Shops standing on land for homes, and how many of them are on the south street.
fn among_homes(w: &World) -> (usize, usize) {
    let shops: Vec<LotId> = (w.buildings.active_buildings())
        .filter(|&b| w.buildings.zone[b as usize] == Zone::CommercialLow)
        .map(|b| w.buildings.lot[b as usize])
        .filter(|&l| w.lots.zone(l, &w.zones) == Zone::Homes)
        .collect();
    let south = (shops.iter()).filter(|&&l| w.lots.front(l).1 < 625.0);
    (shops.len(), south.count())
}

#[test]
fn corners_passers_by_stops_and_homes_make_a_place_busy() {
    let mut w = town(3, Zone::Homes);
    run(&mut w, 1_200);
    send_along_the_south(&mut w, 400.0, 4);
    let (corner, middle) = (lot_at(&w, 2.0, true), lot_at(&w, 2.0, false));
    let score = |w: &World, lot| w.footfall(lot).score;
    assert!(w.footfall(corner).corner && !w.footfall(middle).corner);
    assert!(score(&w, corner) > score(&w, middle) + 0.1);
    assert_eq!(w.footfall(middle).on_foot, 400);

    let was = score(&w, middle);
    w.bustle.passing.fill([0.0; 2]);
    assert!(score(&w, middle) < was - 0.2, "nobody passes");
    let quiet = score(&w, middle);
    w.bustle.homes.fill(0.0);
    assert!(score(&w, middle) < quiet, "nobody lives there");

    let alone = score(&w, middle);
    let front = w.lots.front(middle);
    assert!(w.apply(Command::StartLoop {
        line: 0,
        x: front.0,
        y: front.1,
    }));
    assert!(score(&w, middle) > alone + 0.05);
    assert!(w.footfall(middle).stop);
}

#[test]
fn people_who_pass_are_counted_and_forgotten() {
    let mut w = town(3, Zone::Homes);
    run(&mut w, 2_400);
    let all =
        |w: &World| (w.bustle.passing.iter()).fold([0.0; 2], |s, p| [s[0] + p[0], s[1] + p[1]]);
    let [foot, wheels] = all(&w);
    assert!(
        foot > 20.0 && wheels > 20.0,
        "{foot} on foot, {wheels} driving"
    );
    let b = (w.buildings.active_buildings())
        .find(|&b| w.buildings.zone[b as usize] == Zone::CommercialLow)
        .unwrap();
    assert!(w.shop_footfall(b).is_some());
    // No land left for anything to follow them.
    w.apply(Command::PaintZone {
        ax: 0.0,
        ay: 0.0,
        bx: 3_000.0,
        by: 3_000.0,
        zone: Zone::ResidentialLow,
    });
    run(&mut w, 4);
    assert!(w.bustle.passing.is_empty());
}

#[test]
fn shops_open_where_people_pass_among_homes_but_not_among_houses() {
    let (mut free, mut kept) = (town(3, Zone::Homes), town(3, Zone::ResidentialLow));
    for w in [&mut free, &mut kept] {
        run(w, 1_200);
        assert_eq!(among_homes(w).0, 0);
        w.cfg.ignore_demand = true;
        send_along_the_south(w, 2_000.0, 3_600);
        assert!(w.supply_holds());
    }
    let (all, south) = among_homes(&free);
    assert!(south > 2, "{south} of {all}");
    assert!(all - south <= 1, "{south} of {all}");
    for zone in 0..3 {
        // Painted land is as it was: nothing but homes on the blocks for houses.
        let lot = lot_at(&kept, zone as f32, true);
        let b = kept.buildings.on_lot(lot);
        assert!(b.is_none_or(|b| kept.buildings.zone[b as usize].is_home()));
    }
}

#[test]
fn a_shop_nobody_passes_any_more_makes_way_for_a_home() {
    let mut w = town(3, Zone::Homes);
    run(&mut w, 1_200);
    w.cfg.ignore_demand = true;
    send_along_the_south(&mut w, 2_000.0, 3_600);
    let (had, _) = among_homes(&w);
    assert!(had > 2);
    w.cfg.ignore_demand = false;
    w.density.since.clear();
    w.supply.commercial_jobs += 1_000; // More shops than the town could want.
    let mut told = false;
    for _ in 0..600 {
        w.bustle.passing.fill([0.0; 2]);
        w.bustle.homes.fill(0.0);
        w.density.since.clear();
        run(&mut w, 10);
        told |= (w.buildings.active_buildings()).any(|b| {
            w.buildings.zone[b as usize] == Zone::CommercialLow
                && w.outlook(b)
                    .is_some_and(|o| o.next == Zone::ResidentialLow && o.hold == Some(Hold::Under))
        });
    }
    w.supply.commercial_jobs -= 1_000;
    assert!(told, "its card says so");
    assert!(among_homes(&w).0 < had, "{} of {had}", among_homes(&w).0);
    assert!(w.supply_holds());
}

#[test]
fn shops_hold_out_for_the_busiest_free_lot() {
    let mut w = town(3, Zone::ResidentialLow);
    run(&mut w, 1_200);
    send_along_the_south(&mut w, 400.0, 4);
    let (corner, middle) = (lot_at(&w, 3.0, true), lot_at(&w, 3.0, false));
    w.bustle.best = 0.0;
    assert_eq!(w.holds_out(middle), 0, "nowhere better is free");
    w.bustle.best = w.footfall(corner).score;
    assert_eq!(w.holds_out(corner), 0);
    let wait = w.holds_out(middle);
    assert!(wait > 2, "{wait}");
    assert!(
        wait <= w.residents.population as i32 / 8 + 10,
        "not forever"
    );
    let threshold = |w: &World, zone| w.land_threshold(middle, zone);
    let with = threshold(&w, Zone::CommercialLow);
    w.bustle.best = 0.0;
    assert_eq!(with - threshold(&w, Zone::CommercialLow), wait);
}

#[test]
fn a_busy_street_split_in_two_stays_busy() {
    let mut w = town(3, Zone::Homes);
    run(&mut w, 600);
    send_along_the_south(&mut w, 400.0, 4);
    let roads = w.bustle.passing.len();
    assert!(w.apply(Command::BuildRoad {
        ax: 655.0,
        ay: 600.0,
        bx: 655.0,
        by: 500.0,
        class: RoadClass::Street,
    }));
    run(&mut w, 2);
    assert!(w.bustle.passing.len() > roads + 1);
    let new = &w.bustle.passing[roads..];
    assert_eq!(new.iter().filter(|p| p[0] > 300.0).count(), 1, "{new:?}");
}

#[test]
fn a_town_goes_on_the_same_after_a_save() {
    let mut w = town(3, Zone::Homes);
    run(&mut w, 1_800);
    // Between two steps of the work here.
    w.tick();
    let mut again = World::load(&w.save().unwrap()).unwrap();
    assert_eq!(again.state_hash(), w.state_hash());
    run(&mut w, 1_200);
    run(&mut again, 1_200);
    assert_eq!(again.state_hash(), w.state_hash());
    assert!(count(&w, Zone::CommercialLow) > 0);
}
