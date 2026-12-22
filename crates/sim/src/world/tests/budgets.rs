//! Service budgets (ADR 0056): trucks and classes.
use super::*;
use crate::world::budget::{MAX_UNITS, MIN_UNITS};
use crate::world::fire::{TRUCK_UPKEEP, Task};
use crate::world::{SchoolKind, StationInfo};

const STATION: (f32, f32) = (-20.0, 60.0);

/// Houses, shops and industry, a station west of them and a primary school north.
fn town() -> World {
    let mut w = World::new(
        Config {
            ignore_demand: true,
            ..Config::default()
        },
        RoadNetwork::generate_lattice(5, 3, 120.0),
        Rng::new(1),
    );
    w.treasury.balance = 1_000_000;
    // Only the fires a test starts.
    assert!(w.apply(Command::SetFires { on: false }));
    for (x, zone) in [
        (50.0, Zone::ResidentialLow),
        (170.0, Zone::CommercialLow),
        (290.0, Zone::IndustrialLow),
        (410.0, Zone::ResidentialHigh),
    ] {
        assert!(w.apply(Command::FillBlock { x, y: 50.0, zone }));
    }
    assert!(w.apply(Command::PlaceStation {
        x: STATION.0,
        y: STATION.1
    }));
    assert!(w.apply(Command::PlaceSchool {
        kind: SchoolKind::Primary,
        x: 60.0,
        y: 135.0
    }));
    w
}

fn run(w: &mut World, ticks: u32) {
    for _ in 0..ticks {
        w.tick();
    }
}

fn set(w: &mut World, (x, y): (f32, f32), units: u32) -> bool {
    w.apply(Command::SetUnits { x, y, units })
}

fn info(w: &World) -> StationInfo {
    let at = w.fire.footprint(0).centre;
    w.station_info(at.0, at.1).unwrap()
}

#[test]
fn trucks_are_added_and_let_go_and_upkeep_follows() {
    let mut w = town();
    let at = w.fire.footprint(0).centre;
    let upkeep = w.money().upkeep;
    assert_eq!((info(&w).home, info(&w).budget.units), (2, 2));
    assert!(set(&mut w, at, 5));
    assert_eq!((info(&w).home, w.fire_stats().trucks), (5, 5));
    assert_eq!(w.money().upkeep, upkeep + 3 * TRUCK_UPKEEP);
    for refused in [5, MIN_UNITS - 1, MAX_UNITS + 1] {
        assert!(!set(&mut w, at, refused));
    }
    assert!(!set(&mut w, (300.0, 60.0), 3), "nothing there");
    let agents = w.agents.len();
    for units in [1, 5, 1, 5] {
        assert!(set(&mut w, at, units));
    }
    assert_eq!(w.agents.len(), agents, "let-go trucks come back");
}

#[test]
fn a_truck_on_a_call_finishes_it_before_it_goes() {
    let mut w = town();
    run(&mut w, 6_000);
    let at = w.fire.footprint(0).centre;
    let far = w
        .buildings
        .active_buildings()
        .max_by(|&a, &b| w.building_centre(a).0.total_cmp(&w.building_centre(b).0))
        .unwrap();
    w.start_fire(far, w.totals.tick + 100_000);
    run(&mut w, 30);
    assert_eq!((info(&w).home, info(&w).out), (1, 1));
    assert!(set(&mut w, at, 1));
    assert_eq!((info(&w).home, info(&w).out), (0, 1), "the idle one goes");
    assert!(set(&mut w, at, 2) && set(&mut w, at, 1));
    let copy = World::load(&w.save().unwrap()).unwrap();
    assert_eq!(copy.state_hash(), w.state_hash());
    run(&mut w, 6_000);
    assert_eq!(w.fire_stats().saved, 1);
    assert_eq!((info(&w).home, info(&w).out), (1, 0));

    // Cut to one while both are out: whichever is home first goes.
    assert!(set(&mut w, at, 2));
    let targets: Vec<_> = w.buildings.active_buildings().collect();
    for b in [targets[targets.len() - 1], targets[targets.len() - 2]] {
        w.start_fire(b, w.totals.tick + 100_000);
    }
    run(&mut w, 30);
    if info(&w).out == 2 {
        assert!(set(&mut w, at, 1));
        assert_eq!(info(&w).out, 2);
        run(&mut w, 6_000);
        assert_eq!((info(&w).home, info(&w).out), (1, 0));
    }
    let retired = w.fire.truck_task.iter().filter(|&&t| t == Task::Retired);
    assert!(retired.count() >= 1);
}

#[test]
fn a_cut_school_keeps_its_pupils_takes_no_more_and_lets_teachers_go() {
    let mut w = town();
    w.citizens.walk_limit.fill(1e6);
    run(&mut w, 12_000);
    w.citizens.walk_limit.fill(1e6);
    let at = w.schools.footprint(0).centre;
    let b = w.schools.building[0] as usize;
    assert!(set(&mut w, at, 6));
    run(&mut w, 6_000);
    let (pupils, staff) = (w.schools.pupils[0], w.residents.workers[b]);
    assert_eq!(w.residents.jobs[b], 24);
    assert!(staff > 4, "{staff} teachers");
    let upkeep = w.money().upkeep;
    assert!(set(&mut w, at, 1));
    assert_eq!(w.money().upkeep, upkeep - 5 * 60);
    assert_eq!((w.residents.jobs[b], w.residents.workers[b]), (4, 4));
    assert_eq!(w.schools.pupils[0], pupils, "nobody loses a seat");
    let copy = World::load(&w.save().unwrap()).unwrap();
    assert_eq!(copy.state_hash(), w.state_hash());

    // A save from before budgets gives the station the standard two.
    assert!(set(&mut w, STATION, 3));
    w.restore_budgets(None).unwrap();
    assert_eq!(w.fire.station_trucks, [2]);
    assert!(w.restore_budgets(Some(vec![MAX_UNITS + 1])).is_err());
    assert!(w.restore_budgets(Some(vec![])).is_err());
    w.restore_budgets(Some(vec![3])).unwrap();

    // Bulldozed and put back, it keeps its budget, and so does the station.
    assert!(set(&mut w, STATION, 4));
    for (x, y) in [at, w.fire.footprint(0).centre] {
        assert!(w.apply(Command::DeleteRoad { x, y }));
        assert!(w.apply(Command::Undo));
    }
    assert_eq!(w.schools.blocks[1], 1);
    assert_eq!(w.fire.station_trucks[1], 4);
    assert_eq!(w.fire_stats().trucks, 4);
}

#[test]
fn a_city_saved_with_smaller_schools_hires_teachers_and_seats_waiting_children() {
    let mut w = town();
    w.citizens.walk_limit.fill(1e6);
    run(&mut w, 12_000);
    w.citizens.walk_limit.fill(1e6);
    let b = w.schools.building[0] as usize;
    // As an older build left it: few teacher jobs, and children nobody had room for.
    let (jobs, at) = (w.residents.jobs[b], w.schools.footprint(0).centre);
    let units = w.schools.blocks[0];
    assert!(set(&mut w, at, 1));
    w.schools.blocks[0] = units;
    assert!(w.residents.jobs[b] < jobs);
    let kids: Vec<_> = (0..w.citizens.active.len() as u32)
        .filter(|&c| w.schools.school_of(c).is_some())
        .collect();
    kids.iter().for_each(|&c| w.leave_school(c));
    w.tick();
    kids.iter().for_each(|&c| w.leave_school(c));
    let mut old = World::load(&w.save().unwrap()).unwrap();
    assert_eq!(old.residents.jobs[b], jobs);
    // The job totals follow, or its next save would not open.
    World::load(&old.save().unwrap()).unwrap();
    old.tick();
    assert!(
        old.schools.pupils[0] > 0,
        "seated without another school or road"
    );
    assert!(set(&mut old, at, 1));
    World::load(&old.save().unwrap()).unwrap();
}
