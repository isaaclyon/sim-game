//! Towns with only one of the two ways in (ADR 0123).

use crate::agents::AgentState;
use crate::geometry::dist;
use crate::land::MapKind;
use crate::power::PlantKind;
use crate::road::RoadClass;
use crate::world::outside::{By, Connections, Errand};
use crate::world::{Command, World};
use crate::zone::{Pick, Zone};
use crate::{CommandLog, Config};

const CELL: f32 = 80.0;

fn start(kind: MapKind, seed: u64, connections: Connections) -> World {
    let cfg = Config {
        seed,
        ..Config::default()
    };
    World::on_map(kind, cfg, 60, 60).with_connections(None, connections)
}

fn line(w: &World) -> Vec<f32> {
    let mut out = Vec::new();
    w.write_rail_line(&mut out);
    out
}

fn first_street(w: &World) -> [f32; 4] {
    let mut out = Vec::new();
    w.write_first_street(&mut out);
    out.try_into().expect("a street to suggest")
}

/// A railway town with streets from its station outwards, `rows` blocks of them, homes on the last two
/// and `work` on the first.
fn station_town(seed: u64, rows: i32, work: Zone) -> World {
    let mut w = start(MapKind::Flat, seed, Connections::Railway);
    w.apply(Command::UnlockAll);
    let [ax, ay, bx, by] = first_street(&w);
    let m = dist((ax, ay), (bx, by));
    // `v` is away from the station and to the left of `u`.
    let v = ((bx - ax) / m, (by - ay) / m);
    let u = (v.1, -v.0);
    let at = |a: f32, b: f32| (ax + u.0 * a + v.0 * b, ay + u.1 * a + v.1 * b);
    let (ox, oy) = at(-2.0 * CELL, 0.0);
    assert!(w.apply(Command::BuildGrid {
        ox,
        oy,
        ux: u.0,
        uy: u.1,
        cell: CELL,
        cols: 4,
        rows,
        class: RoadClass::Street,
        bend: false,
    }));
    for (row, zone) in [
        (0, work),
        (rows - 2, Zone::ResidentialLow),
        (rows - 1, Zone::ResidentialLow),
    ] {
        let y = (row as f32 + 0.5) * CELL;
        let path = (0..4).map(|c| at((c as f32 - 1.5) * CELL, y)).collect();
        let pick = Pick::Block;
        assert!(w.apply(Command::ZoneSweep { pick, path, zone }));
    }
    let (x, y) = at(2.0 * CELL + 40.0, 1.5 * CELL);
    let kind = PlantKind::Coal;
    assert!(w.apply(Command::PlacePlant { x, y, kind }));
    w
}

fn run(w: &mut World, seconds: u32) {
    for _ in 0..(seconds as f32 / w.cfg.dt) as u32 {
        w.tick();
    }
}

#[test]
fn a_map_has_the_ways_in_that_were_asked_for() {
    for seed in 1..5 {
        let [both, highway, railway] = Connections::ALL.map(|c| start(MapKind::Flat, seed, c));
        assert!(both.has_outside_road() && !line(&both).is_empty());
        assert!(highway.has_outside_road() && line(&highway).is_empty());
        assert!(!railway.has_outside_road());
        assert_eq!(railway.roads.active_roads().count(), 0);
        assert_eq!(line(&railway), line(&both), "the line stays where it is");
        assert_eq!(first_street(&highway), first_street(&both));
    }
}

#[test]
fn every_map_has_a_way_in_whatever_was_asked_for() {
    for kind in [
        MapKind::Delta,
        MapKind::Hills,
        MapKind::Peninsula,
        MapKind::HillyCoast,
    ] {
        for seed in 1..5 {
            let w = start(kind, seed, Connections::Railway);
            assert_eq!(w.has_outside_road(), line(&w).is_empty(), "{kind:?} {seed}");
            first_street(&w);
        }
    }
}

#[test]
fn a_street_from_the_suggested_place_opens_the_station() {
    for seed in 1..8 {
        let mut w = start(MapKind::Flat, seed, Connections::Railway);
        let [ax, ay, bx, by] = first_street(&w);
        let class = RoadClass::Street;
        assert!(w.apply(Command::BuildRoad {
            ax,
            ay,
            bx,
            by,
            class
        }));
        assert!(w.station_door(0).is_some(), "{seed}");
    }
}

#[test]
fn a_railway_town_fills_without_a_highway() {
    let mut w = station_town(1, 3, Zone::CommercialLow);
    for _ in 0..40 {
        run(&mut w, 30);
        assert!(w.homes_without_way_in().is_empty());
        assert!((w.outside.cars.iter()).all(|c| c.errand == Errand::None || c.by == By::Foot));
    }
    assert!(w.residents.vacant.is_empty(), "every home fills");
    assert!(w.residents.population > 60, "{}", w.residents.population);
}

#[test]
fn commuters_come_by_train_alone() {
    let mut w = station_town(1, 3, Zone::IndustrialLow);
    // They leave the first day's jobs to the first families, who have them all by then.
    run(&mut w, 4800);
    for jobs in w.residents.jobs.iter_mut().filter(|jobs| **jobs > 0) {
        *jobs += 20;
    }
    let mut most = 0;
    for _ in 0..40 {
        run(&mut w, 120);
        most = most.max(w.commuters());
        assert!((w.outside.cars.iter()).all(|c| c.errand == Errand::None || c.by == By::Foot));
    }
    assert!(most > 0);
}

#[test]
fn homes_too_far_to_walk_to_fill_by_car_from_the_station() {
    // The homes begin 720 m from it.
    let mut w = station_town(2, 11, Zone::CommercialLow);
    let mut drove = false;
    for _ in 0..40 {
        run(&mut w, 30);
        drove |= (w.outside.cars.iter()).any(|c| {
            matches!(c.errand, Errand::MovingIn(_))
                && c.by == By::Car
                && w.agents.state[c.agent as usize] == AgentState::Driving
        });
        assert!(w.homes_without_way_in().is_empty());
    }
    assert!(drove);
    assert!(w.residents.population > 60, "{}", w.residents.population);
}

#[test]
fn homes_no_street_joins_to_the_station_stay_empty_and_say_so() {
    let mut w = station_town(1, 3, Zone::CommercialLow);
    let [ax, ay, bx, by] = first_street(&w);
    let m = dist((ax, ay), (bx, by));
    let v = ((bx - ax) / m, (by - ay) / m);
    let at = |a: f32, b: f32| (ax + v.1 * a + v.0 * b, ay - v.0 * a + v.1 * b);
    let (o, mid) = (at(-CELL, 700.0), at(-CELL / 2.0, 700.0 + CELL / 2.0));
    assert!(w.apply(Command::BuildGrid {
        ox: o.0,
        oy: o.1,
        ux: v.1,
        uy: -v.0,
        cell: CELL,
        cols: 2,
        rows: 1,
        class: RoadClass::Street,
        bend: false,
    }));
    let (pick, zone) = (Pick::Block, Zone::ResidentialLow);
    let path = vec![mid];
    assert!(w.apply(Command::ZoneSweep { pick, path, zone }));
    run(&mut w, 600);
    let alone = w.homes_without_way_in();
    assert!(!alone.is_empty());
    for b in alone {
        let far = dist(w.building_centre(b), o);
        assert!(far < 300.0, "{far}");
    }
}

#[test]
fn a_saved_railway_town_goes_on_as_it_was() {
    let mut w = station_town(2, 11, Zone::CommercialLow);
    while w.outside.expected() == 0 {
        w.tick();
        assert!(w.totals.tick < 20_000, "nobody is on the way");
    }
    let mut again = World::load(&w.save().unwrap()).unwrap();
    assert!(!again.has_outside_road());
    assert_eq!(w.state_hash(), again.state_hash());
    run(&mut w, 200);
    run(&mut again, 200);
    assert_eq!(w.state_hash(), again.state_hash());
}

#[test]
fn a_log_keeps_the_ways_in() {
    for connections in Connections::ALL {
        for agriculture in [None, Some(40)] {
            let mut log = CommandLog::on_map(MapKind::Flat, 3, 60, 60).with_outside_road();
            log.connections = connections;
            log.agriculture = agriculture;
            assert_eq!(CommandLog::parse(&log.to_string()).unwrap(), log);
        }
    }
}
