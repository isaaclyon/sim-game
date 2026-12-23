//! Flats over shops (ADR 0067): one building people live, work and shop in.
use super::*;
use crate::power::PlantKind;
use crate::water::WaterKind;
use crate::zone::Zone;

/// Two mixed blocks and one of workshops, with power and water, grown for `ticks`.
fn town(ticks: u32) -> World {
    let mut w = World::new(
        Config {
            ignore_demand: true,
            ..Config::default()
        },
        RoadNetwork::generate_lattice(5, 3, 120.0),
        Rng::new(1),
    );
    w.treasury.balance = 1_000_000;
    for (x, zone) in [
        (60.0, Zone::Mixed),
        (180.0, Zone::Mixed),
        (300.0, Zone::IndustrialLow),
    ] {
        assert!(w.apply(Command::FillBlock { x, y: 60.0, zone }));
    }
    assert!(w.apply(Command::PlacePlant {
        kind: PlantKind::Coal,
        x: 511.0,
        y: 60.0
    }));
    assert!(w.apply(Command::PlaceWater {
        kind: WaterKind::Pump,
        x: 300.0,
        y: 260.0
    }));
    for _ in 0..ticks {
        w.tick();
    }
    w
}

fn mixed(w: &World) -> Vec<u32> {
    w.buildings
        .active_buildings()
        .filter(|&b| w.buildings.zone[b as usize] == Zone::Mixed)
        .collect()
}

#[test]
fn people_live_work_and_shop_in_the_same_buildings() {
    let mut w = town(6_000);
    let ids = mixed(&w);
    assert!(ids.len() > 5, "{} buildings", ids.len());
    for &b in &ids {
        let info = w.building_info(b).unwrap();
        assert!(info.capacity > info.jobs, "mostly homes: {info:?}");
        assert!(info.jobs >= 2 && info.land.is_some());
        assert!(info.jobs < info.capacity / 2 + 2, "{info:?}");
    }
    let sum = |f: fn(&BuildingInfo) -> u32| -> u32 {
        ids.iter().map(|&b| f(&w.building_info(b).unwrap())).sum()
    };
    let (people, workers) = (sum(|i| i.occupied), sum(|i| i.workers));
    assert!(
        people > 50 && workers > 10,
        "{people} people, {workers} workers"
    );
    // Both kinds of tax add up over the city, however a building is counted.
    let by_building: i64 = w
        .buildings
        .active_buildings()
        .map(|b| i64::from(w.building_info(b).unwrap().tax_cents))
        .sum();
    let (homes, jobs) = w.tax_totals();
    assert_eq!(homes + jobs, by_building);
    assert!(homes > 0 && jobs > 0);

    // Somebody shops downstairs or next door: there are no other shops.
    let shopped = (0..12_000).any(|_| {
        w.tick();
        (0..w.citizens.active.len()).any(|c| {
            w.citizens.active[c]
                && w.citizens.activity[c] == crate::citizen::Activity::Shop
                && w.citizens.destination[c].is_none()
        })
    });
    assert!(shopped);
    let copy = World::load(&w.save().unwrap()).unwrap();
    assert_eq!(copy.state_hash(), w.state_hash());
}

#[test]
fn someone_who_lives_over_their_shop_goes_to_work_without_a_trip_outside() {
    let mut w = town(6_000);
    let c = (0..w.citizens.active.len() as u32)
        .find(|&c| {
            let i = c as usize;
            w.citizens.active[i]
                && w.citizens.destination[i].is_none()
                && w.citizens.activity[i] == crate::citizen::Activity::Home
                && w.citizens.job[i].is_some()
        })
        .unwrap();
    let home = w.home_building(c);
    let old = w.citizens.job[c as usize].unwrap();
    w.residents.workers[old as usize] -= 1;
    w.residents.workers[home as usize] += 1;
    w.residents.jobs[home as usize] =
        w.residents.jobs[home as usize].max(w.residents.workers[home as usize]);
    w.citizens.job[c as usize] = Some(home);
    let day = (24.0 * 3600.0 / crate::clock::CLOCK_SECONDS_PER_SIM_SECOND as f32 * 10.0) as u32;
    let mut worked = false;
    for _ in 0..day {
        w.tick();
        let i = c as usize;
        let at_work = w.citizens.activity[i] == crate::citizen::Activity::Work;
        // Out for lunch is another matter.
        if at_work && !w.on_break(c) {
            worked = true;
            assert_eq!(w.citizens.location[i], home);
            assert!(w.citizens.destination[i].is_none(), "nowhere to go");
        }
    }
    assert!(worked);
}

#[test]
fn a_village_refuses_it_and_repainting_empties_shops_then_flats() {
    let mut w = World::empty(Config::default(), 10, 10);
    let paint = Command::PaintZone {
        ax: 0.0,
        ay: 0.0,
        bx: 40.0,
        by: 40.0,
        zone: Zone::Mixed,
    };
    assert!(!w.apply(paint));

    let mut w = town(6_000);
    let b = mixed(&w)
        .into_iter()
        .find(|&b| w.building_centre(b).0 < 120.0 && w.building_info(b).unwrap().workers > 0)
        .unwrap();
    assert!(w.building_info(b).unwrap().occupied > 0);
    assert!(w.apply(Command::FillBlock {
        x: 60.0,
        y: 60.0,
        zone: Zone::ResidentialHigh
    }));
    assert_eq!(w.building_info(b).unwrap().workers, 0, "shops shut at once");
    for _ in 0..20_000 {
        w.tick();
    }
    assert!(!w.buildings.active[b as usize]);
    assert!(w.supply_holds());
}
