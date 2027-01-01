//! Offices (ADR 0075): work that sells nothing, wanted by the adults who finished high school.
use super::*;
use crate::citizen::{Activity, Education};
use crate::water::WaterKind;
use crate::zone::Zone;

/// Homes in the first block and `works` in the next ones, with water, grown for `ticks`.
pub(super) fn town(works: &[Zone], ticks: u32) -> World {
    let mut w = World::new(
        Config {
            ignore_demand: true,
            ..Config::default()
        },
        RoadNetwork::generate_lattice(5, 3, 120.0),
        Rng::new(1),
    );
    w.treasury.balance = 1_000_000;
    fill(&mut w, 60.0, Zone::ResidentialHigh);
    for (i, &zone) in works.iter().enumerate() {
        fill(&mut w, 180.0 + 120.0 * i as f32, zone);
    }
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

pub(super) fn fill(w: &mut World, x: f32, zone: Zone) {
    assert!(w.apply(Command::FillBlock { x, y: 60.0, zone }));
}

pub(super) fn of(w: &World, zone: Zone) -> Vec<u32> {
    w.buildings
        .active_buildings()
        .filter(|&b| w.buildings.zone[b as usize] == zone)
        .collect()
}

#[test]
fn offices_give_work_but_no_shops() {
    let mut w = town(&[Zone::Office, Zone::Office], 8_000);
    let offices = of(&w, Zone::Office);
    assert!(offices.len() > 5);
    let staff: u32 = (offices.iter())
        .map(|&b| w.building_info(b).unwrap().workers)
        .sum();
    assert!(staff > 100, "{staff} work there");
    assert!(w.supply_holds() && w.supply.office_jobs > 1_000);
    assert!(
        w.stats().water.demand > w.supply.office_jobs,
        "they need piped water"
    );
    // Next door to them, homes still have no shop: no dearer land, and the sign asks for one.
    assert!(w.shop_access().iter().all(|&a| a == 0.0));
    let home = of(&w, Zone::ResidentialHigh)[0];
    let (_, site) = w.building_info(home).unwrap().land.unwrap();
    assert_eq!(site & SITE_SHOPS, 0);
    assert!((w.advice().iter()).any(|a| a.need == Need::Shops));
    for _ in 0..12_000 {
        w.tick();
        assert!(
            (w.citizens.activity.iter().zip(&w.citizens.active))
                .all(|(&a, &here)| !here || a != Activity::Shop),
            "nobody shops at an office"
        );
    }
}

#[test]
fn offices_follow_the_adults_who_finished_high_school() {
    let mut w = town(&[Zone::CommercialLow], 8_000);
    let adults: Vec<usize> = (0..w.citizens.active.len())
        .filter(|&c| w.citizens.active[c] && !w.citizens.child[c])
        .collect();
    for &c in &adults {
        w.citizens.education[c] = Education::Primary;
    }
    w.recount_offices();
    assert_eq!(w.demand().offices, 0);
    for &c in &adults[..100] {
        w.citizens.education[c] = Education::HighSchool;
    }
    w.recount_offices();
    assert_eq!(w.demand().offices, 75);
    w.era = Era::Village;
    assert_eq!(w.demand().offices, 0, "a village has no offices to want");
}

/// Half of the office jobs come out of what shops should offer and half out of industry, so the
/// town as a whole wants the same amount of work; past 40% of residents they take no more.
#[test]
fn office_jobs_stand_in_for_shop_and_industry_jobs() {
    let mut w = town(&[Zone::CommercialLow], 8_000);
    let population = w.residents.population as i32;
    let before = w.demand();
    assert_eq!(w.supply.office_jobs, 0);
    w.supply.office_jobs = 100;
    let after = w.demand();
    assert_eq!(after.commercial, before.commercial - 50);
    assert_eq!(after.industrial, before.industrial - 50);
    assert_eq!(after.offices, before.offices - 100);
    assert_eq!(after.residential, before.residential + 100);
    w.supply.office_jobs = 100_000;
    let after = w.demand();
    assert_eq!(
        after.commercial,
        before.commercial - population * 40 / 100 / 2
    );
}

#[test]
fn a_loaded_city_remembers_what_it_wants_of_offices() {
    let w = town(&[Zone::Office, Zone::CommercialHigh], 8_000);
    assert!(w.residents.schooled > 0);
    let copy = World::load(&w.save().unwrap()).unwrap();
    assert!(copy.supply_holds());
    assert_eq!(copy.demand(), w.demand());
    assert_eq!(copy.state_hash(), w.state_hash());
}

/// Stores were towers until ADR 0075. Painted as offices they become offices with their staff,
/// while today's stores close as any repainted building does.
#[test]
fn old_store_towers_painted_as_offices_change_at_once() {
    let mut w = town(&[Zone::CommercialHigh], 8_000);
    let stores = of(&w, Zone::CommercialHigh);
    let staffed = |w: &World, b: u32| w.residents.workers[b as usize];
    let tower = *stores.iter().find(|&&b| staffed(&w, b) > 0).unwrap();
    w.buildings.height[tower as usize] = 20.0;
    let (staff, version) = (staffed(&w, tower), w.buildings.version);
    fill(&mut w, 180.0, Zone::Office);
    assert_eq!(w.buildings.zone[tower as usize], Zone::Office);
    assert!(!w.building_closing(tower));
    assert_eq!(staffed(&w, tower), staff);
    assert_ne!(w.buildings.version, version, "the page draws it again");
    assert!(w.supply_holds());
    assert!(
        (stores.iter())
            .filter(|&&b| b != tower)
            .all(|&b| w.building_closing(b))
    );
}
