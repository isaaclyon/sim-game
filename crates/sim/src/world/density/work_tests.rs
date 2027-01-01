//! Shops, offices and industry of any size, and how fast a town may build (ADR 0110).
use super::outlook::Hold;
use super::tests::{count, run, town};
use super::*;
use crate::Command;
use crate::era::Era;

/// The town of homes, with the land for work zoned `shops` and `industry`, as if it lacked all of them.
fn works(shops: Zone, industry: Zone) -> World {
    let mut w = town(3, Zone::ResidentialLow);
    for (k, zone) in [(3.0, shops), (4.0, industry), (5.0, industry)] {
        w.apply(Command::FillBlock {
            x: 655.0 + k * 110.0,
            y: 655.0,
            zone,
        });
    }
    w.cfg.ignore_demand = true;
    run(&mut w, 1_200);
    w
}

/// Runs as if every place had `jobs` in reach.
fn run_at(w: &mut World, jobs: f32, secs: u32) {
    for _ in 0..secs / 10 {
        w.density.access.fill(jobs);
        w.density.find_peak();
        run(w, 10);
    }
}

fn floors(w: &World) -> f32 {
    let of = |b: &BuildingId| w.buildings.zone[*b as usize] == Zone::Office;
    let all: Vec<f32> = (w.buildings.active_buildings().filter(of))
        .map(|b| w.buildings.height[b as usize] / 4.0)
        .collect();
    assert!(!all.is_empty());
    all.iter().sum::<f32>() / all.len() as f32
}

#[test]
fn small_shops_give_way_to_stores_in_the_middle_of_town_only() {
    let mut w = works(Zone::Shops, Zone::Industry);
    let mut kept = works(Zone::CommercialLow, Zone::IndustrialLow);
    assert!(count(&w, Zone::CommercialLow) > 5);
    run_at(&mut w, 0.0, 4_800);
    assert_eq!(count(&w, Zone::CommercialHigh), 0, "out of the way");
    for w in [&mut w, &mut kept] {
        run_at(w, 50_000.0, 6_000);
    }
    assert!(count(&w, Zone::CommercialHigh) > 2);
    assert_eq!(count(&kept, Zone::CommercialHigh), 0);
    assert!(w.supply_holds());
}

#[test]
fn factories_want_large_lots_out_of_the_middle() {
    let mut w = works(Zone::Shops, Zone::Industry);
    // The least central place there is still has room for some; a prime one has not.
    run_at(&mut w, 0.0, 6_000);
    assert!(count(&w, Zone::IndustrialHigh) > 0);
    for b in w.buildings.active_buildings() {
        if w.buildings.zone[b as usize] == Zone::IndustrialHigh {
            let lot = w.buildings.lot[b as usize];
            let area = crate::world::residents::ring_area(w.lots.outline(lot));
            assert!(area >= 1_100.0, "{area}");
        }
    }
    let works = (w.buildings.active_buildings())
        .find(|&b| w.buildings.zone[b as usize] == Zone::IndustrialLow)
        .unwrap();
    w.density.access.fill(1e9);
    w.density.peak = 0.0;
    let hold = w.outlook(works).unwrap().hold;
    assert!(matches!(hold, Some(Hold::Place | Hold::Lot)), "{hold:?}");
    assert!(w.supply_holds());
}

#[test]
fn offices_grow_taller_as_the_town_comes_to_them() {
    let mut w = works(Zone::Office, Zone::IndustrialLow);
    let low = floors(&w);
    assert!(low < 4.0, "{low}");
    run_at(&mut w, 50_000.0, 7_000);
    assert!(floors(&w) > low + 0.9, "{low} to {}", floors(&w));
    assert!(w.supply_holds());
}

#[test]
fn a_village_keeps_to_small_shops_and_workshops() {
    let mut w = works(Zone::ResidentialLow, Zone::ResidentialLow);
    w.era = Era::Village;
    for (k, zone) in [(3.0, Zone::Shops), (4.0, Zone::Industry)] {
        assert!(w.apply(Command::FillBlock {
            x: 655.0 + k * 110.0,
            y: 655.0,
            zone,
        }));
    }
    for _ in 0..300 {
        w.era = Era::Village;
        run(&mut w, 10);
    }
    assert!(count(&w, Zone::CommercialLow) > 0);
    let larger = count(&w, Zone::CommercialHigh) + count(&w, Zone::IndustrialHigh);
    assert_eq!(larger, 0);
}

#[test]
fn builders_take_days_over_what_is_wanted_at_once() {
    let mut w = town(3, Zone::Homes);
    run(&mut w, 1_200);
    w.cfg.ignore_demand = false;
    assert!(w.builders_free(Zone::WalkUp) && w.builders_free(Zone::CommercialHigh));
    // A day's worth and a half is the most that is owed, however large the building.
    w.take_builders(Zone::WalkUp, 100_000);
    assert!(!w.builders_free(Zone::WalkUp));
    assert!(
        w.builders_free(Zone::CommercialHigh),
        "work has builders of its own"
    );
    let home = (w.buildings.active_buildings())
        .find(|&b| w.buildings.zone[b as usize] == Zone::ResidentialLow)
        .unwrap();
    w.density.since.clear();
    w.density.access.fill(50_000.0);
    w.density.find_peak();
    w.density.shortage = 10_000.0;
    let waits = w.outlook(home).unwrap().hold;
    assert!(
        matches!(waits, Some(Hold::Builders | Hold::Demand)),
        "{waits:?}"
    );
    run(&mut w, 3_600);
    assert!(!w.builders_free(Zone::WalkUp), "not within a day");
    run(&mut w, 4_800);
    assert!(w.builders_free(Zone::WalkUp));
}

#[test]
fn a_town_keeps_an_edge_as_its_middle_grows() {
    let mut w = town(3, Zone::Homes);
    run(&mut w, 1_200);
    let lot = w.lots.active_lots().next().unwrap();
    let mut at = |here: f32, peak: f32| {
        w.density.access.fill(here);
        w.density.peak = peak;
        w.lot_pressure(lot)
    };
    assert!(at(5_000.0, 50_000.0) < at(5_000.0, 5_000.0) - 0.1);
    assert!(at(50_000.0, 50_000.0) > at(5_000.0, 5_000.0) + 0.05);
}

#[test]
fn work_zoned_before_opens_up_and_goes_on_the_same_after_a_save() {
    let mut w = works(Zone::CommercialHigh, Zone::IndustrialHigh);
    let large = |w: &World| {
        (
            count(w, Zone::CommercialHigh),
            count(w, Zone::IndustrialHigh),
        )
    };
    let before = large(&w);
    assert!(before.0 > 0 && before.1 > 0);
    w.open_up_land();
    let old = [Zone::CommercialHigh as u8, Zone::IndustrialHigh as u8];
    assert!(!w.zones.cells.iter().any(|c| old.contains(c)));
    w.cfg.ignore_demand = false;
    run(&mut w, 300);
    assert_eq!(large(&w), before, "what stands stays");
    let mut again = World::load(&w.save().unwrap()).unwrap();
    assert_eq!(again.state_hash(), w.state_hash());
    run(&mut w, 1_200);
    run(&mut again, 1_200);
    assert_eq!(again.state_hash(), w.state_hash());
}
