use super::outlook::CARRIES;
use super::*;
use crate::era::Era;
use crate::power::PlantKind;
use crate::road::RoadClass;
use crate::{Command, Config};

/// Three blocks of homes beside one of stores and two of factories, far more work than homes.
pub(super) fn town(seed: u64, homes: Zone) -> World {
    let mut w = World::empty(
        Config {
            seed,
            ..Config::default()
        },
        20,
        20,
    );
    w.apply(Command::UnlockAll);
    w.apply(Command::SetFires { on: false });
    let at = |k: usize| 600.0 + k as f32 * 110.0;
    let mut road = |ax, ay, bx, by| {
        w.apply(Command::BuildRoad {
            ax,
            ay,
            bx,
            by,
            class: RoadClass::Street,
        });
    };
    for c in 0..6 {
        for r in 0..2 {
            road(at(c), at(r), at(c + 1), at(r));
        }
    }
    for c in 0..7 {
        road(at(c), at(0), at(c), at(1));
    }
    for (c, zone) in [
        homes,
        homes,
        homes,
        Zone::CommercialLow,
        Zone::IndustrialLow,
        Zone::IndustrialLow,
    ]
    .into_iter()
    .enumerate()
    {
        let (x, y) = (at(c) + 55.0, at(0) + 55.0);
        w.apply(Command::FillBlock { x, y, zone });
    }
    w.apply(Command::PlacePlant {
        kind: PlantKind::Gas,
        x: at(6) + 25.0,
        y: at(0) + 50.0,
    });
    w
}

pub(super) fn run(w: &mut World, secs: u32) {
    for _ in 0..secs * 10 {
        w.tick();
    }
}

pub(super) fn count(w: &World, zone: Zone) -> usize {
    (w.buildings.active_buildings())
        .filter(|&b| w.buildings.zone[b as usize] == zone)
        .count()
}

fn denser(w: &World) -> usize {
    [
        Zone::Plex,
        Zone::Townhouse,
        Zone::WalkUp,
        Zone::ResidentialHigh,
    ]
    .into_iter()
    .map(|z| count(w, z))
    .sum()
}

/// As if the town had lacked homes for long and every place were in the middle of it.
fn press(w: &mut World) {
    w.density.shortage = 10_000.0;
    w.density.access.fill(50_000.0);
    w.cfg.ignore_demand = true;
}

fn settle(w: &mut World) {
    run(w, 1_200);
    assert!(count(w, Zone::ResidentialLow) > 20);
}

fn press_on(w: &mut World, secs: u32) {
    for _ in 0..secs / 10 {
        press(w);
        run(w, 10);
    }
}

#[test]
fn a_place_under_pressure_grows_denser_and_land_for_houses_does_not() {
    let (mut free, mut kept) = (town(3, Zone::Homes), town(3, Zone::ResidentialLow));
    for w in [&mut free, &mut kept] {
        settle(w);
        press_on(w, 3_000);
    }
    assert!(denser(&free) > 10, "{}", denser(&free));
    assert_eq!(denser(&kept), 0);
    for b in free.buildings.active_buildings() {
        let lot = free.buildings.lot[b as usize];
        if free.buildings.zone[b as usize] == Zone::Townhouse {
            assert!(free.lots.frontage[lot as usize] < 11.9, "a lot each");
        }
    }
}

#[test]
fn a_village_has_no_apartments_or_rows() {
    let mut w = town(3, Zone::Homes);
    w.era = Era::Village;
    settle(&mut w);
    w.cfg.ignore_demand = true;
    for _ in 0..200 {
        w.era = Era::Village;
        press(&mut w);
        run(&mut w, 10);
    }
    assert!(count(&w, Zone::Plex) > 0);
    assert_eq!(denser(&w), count(&w, Zone::Plex));
}

#[test]
fn what_families_want_is_not_answered_by_anything_denser() {
    let mut w = town(3, Zone::Homes);
    settle(&mut w);
    w.density.shortage = 10_000.0;
    let wanted = w.demand().residential;
    assert!(wanted > 20);
    w.density.families = wanted;
    assert!(!w.short_of(1));
    w.density.families = 0;
    assert!(w.short_of(1));
}

#[test]
fn zoning_a_street_for_houses_calls_off_what_was_to_come() {
    let mut w = town(3, Zone::Homes);
    settle(&mut w);
    while w.density.replacing.is_empty() {
        press(&mut w);
        run(&mut w, 1);
    }
    for c in 0..3 {
        let (x, y) = (655.0 + c as f32 * 110.0, 655.0);
        w.apply(Command::FillBlock {
            x,
            y,
            zone: Zone::ResidentialLow,
        });
    }
    assert!(w.density.replacing.is_empty());
    assert!(
        (w.buildings.active_buildings())
            .filter(|&b| w.buildings.zone[b as usize].is_home())
            .all(|b| !w.building_closing(b))
    );
    let before = denser(&w);
    press_on(&mut w, 500);
    assert_eq!(denser(&w), before, "what stood stays, and nothing joins it");
}

#[test]
fn a_save_half_way_goes_on_the_same() {
    let mut w = town(3, Zone::Homes);
    settle(&mut w);
    press_on(&mut w, 300);
    w.cfg.ignore_demand = false;
    // What was worked out while nothing counted is worked out again.
    run(&mut w, 60);
    assert!(!w.density.plans.is_empty() || !w.density.since.is_empty());
    let mut again = World::load(&w.save().unwrap()).unwrap();
    assert_eq!(again.state_hash(), w.state_hash());
    run(&mut w, 600);
    run(&mut again, 600);
    assert_eq!(again.state_hash(), w.state_hash());
}

#[test]
fn land_zoned_before_opens_up_and_what_stands_stays() {
    let mut w = town(3, Zone::ResidentialHigh);
    w.cfg.ignore_demand = true;
    run(&mut w, 1_200);
    let flats = count(&w, Zone::ResidentialHigh);
    assert!(flats > 3);
    w.open_up_land();
    assert!(!w.zones.cells.contains(&(Zone::ResidentialHigh as u8)));
    run(&mut w, 300);
    assert!(count(&w, Zone::ResidentialHigh) >= flats);
}

#[test]
fn the_card_says_what_a_home_waits_for() {
    let mut w = town(3, Zone::Homes);
    settle(&mut w);
    let b = (w.buildings.active_buildings())
        .find(|&b| w.buildings.zone[b as usize] == Zone::ResidentialLow)
        .unwrap();
    w.density.since.clear();
    w.density.access.fill(0.0);
    assert!(w.lot_pressure(w.buildings.lot[b as usize]) < CARRIES[1]);
    w.density.access.fill(50_000.0);
    w.density.shortage = 0.0;
    assert_eq!(w.outlook(b).unwrap().hold, Some(Hold::Demand));
    w.density.since.insert(b, u64::MAX);
    assert_eq!(w.outlook(b).unwrap().hold, Some(Hold::New));
}

#[test]
fn a_lot_under_a_line_keeps_its_house_and_holds_nobody_up() {
    let mut w = town(3, Zone::Homes);
    settle(&mut w);
    assert!(w.apply(Command::BuildLine {
        ax: 612.0,
        ay: 650.0,
        bx: 925.0,
        by: 650.0,
    }));
    let under: Vec<u32> = (w.buildings.active_buildings())
        .filter(|&b| w.buildings.zone[b as usize].is_home())
        .filter(|&b| w.blocks_lot(w.buildings.lot[b as usize]))
        .collect();
    assert!(under.len() > 3, "{}", under.len());
    press_on(&mut w, 4_000);
    assert!(under.iter().all(|&b| w.buildings.active[b as usize]));
    assert!(denser(&w) > 3, "{}", denser(&w));
}

#[test]
fn a_plan_for_land_nothing_can_stand_on_is_given_up() {
    let mut w = town(3, Zone::Homes);
    w.apply(Command::BuildLine {
        ax: 612.0,
        ay: 650.0,
        bx: 925.0,
        by: 650.0,
    });
    let lots: Vec<LotId> = w.lots.active_lots().filter(|&l| w.blocks_lot(l)).collect();
    for &l in &lots {
        if w.lots.zone(l, &w.zones) == Zone::Homes {
            w.plan_homes(l, Zone::Plex);
        }
    }
    assert!(!w.density.plans.is_empty());
    run(&mut w, 1_200);
    assert!(lots.iter().all(|l| !w.density.plans.contains_key(l)));
}

#[test]
fn people_move_at_once_when_there_is_a_home_for_each() {
    let mut w = town(3, Zone::Homes);
    settle(&mut w);
    let houses: Vec<u32> = (w.buildings.active_buildings())
        .filter(|&b| w.buildings.zone[b as usize].is_home())
        .filter(|&b| w.next_household(b).is_some())
        .collect();
    let (going, other) = (houses[0], houses[1]);
    let size = |w: &World, b| {
        let hh = w.next_household(b).unwrap();
        w.households.members[hh as usize].len()
    };
    let n = size(&w, going);
    let hh = w.next_household(other).unwrap();
    w.household_leaves_city(hh);
    w.residents
        .vacant
        .retain(|&h| w.homes.building[h as usize] == other);
    let room =
        usize::from(w.homes.capacity[w.residents.vacant.iter().next().copied().unwrap() as usize]);
    assert!(w.homes_for(going, &[room]));
    assert!(!w.homes_for(going, &[room + 1]), "too large a family");
    assert!(!w.homes_for(going, &[1, 1]), "one home is not two");
    assert!(!w.homes_for(other, &[1]), "its own homes do not count");
    if n <= room {
        let before = w.households.active.iter().filter(|&&a| a).count();
        w.close_for_denser(going);
        let after = w.households.active.iter().filter(|&&a| a).count();
        assert_eq!((before, w.next_household(going)), (after, None));
    }
}

#[test]
fn redo_after_an_old_save_does_not_bring_back_what_cannot_be_painted() {
    let mut w = town(3, Zone::ResidentialLow);
    settle(&mut w);
    let path = vec![(655.0, 655.0)];
    assert!(w.apply(Command::ZoneSweep {
        pick: crate::zone::Pick::Block,
        zone: Zone::ResidentialHigh,
        path,
    }));
    w.open_up_land();
    assert!(w.apply(Command::Undo));
    assert!(w.apply(Command::Redo));
    assert!(!w.zones.cells.contains(&(Zone::ResidentialHigh as u8)));
    assert!((w.buildings.active_buildings()).all(|b| !w.building_closing(b)));
}
