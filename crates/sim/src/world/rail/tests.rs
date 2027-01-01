//! A town that grows from the station alone, and roads over the track (ADR 0118).

use super::timetable::{SPEED, STANDS_S};
use super::*;
use crate::Config;
use crate::agents::AgentState;
use crate::geometry::dist;
use crate::land::MapKind;
use crate::rail::Station;
use crate::road::RoadClass;
use crate::world::Command;
use crate::zone::{Pick, Zone};

const CELL: f32 = 80.0;
/// Seconds between the state's trains, from either end in turn.
const APART_S: f32 = 300.0;

struct Town {
    w: World,
    /// The middle of the front street, along the line and away from it.
    o: Point,
    u: Point,
    v: Point,
}

impl Town {
    fn bare(seed: u64) -> Self {
        let cfg = Config {
            seed,
            ..Config::default()
        };
        let mut w = World::on_map(MapKind::Flat, cfg, 60, 60).with_outside_road();
        w.apply(Command::UnlockAll);
        let b = w
            .land
            .rail
            .buildings()
            .next()
            .expect("a flat map has a railway");
        let out = b.half + 14.0;
        let v = b.front;
        Self {
            w,
            o: (b.centre.0 + v.0 * out, b.centre.1 + v.1 * out),
            // So that `v` is to its left.
            u: (v.1, -v.0),
            v,
        }
    }

    /// Streets by the station that no road joins to the one from outside.
    fn at_station(seed: u64) -> Self {
        let mut t = Self::bare(seed);
        let (ox, oy) = t.at(-2.0 * CELL, 0.0);
        assert!(t.w.apply(Command::BuildGrid {
            ox,
            oy,
            ux: t.u.0,
            uy: t.u.1,
            cell: CELL,
            cols: 4,
            rows: 3,
            class: RoadClass::Street,
            bend: false,
        }));
        for (row, zone) in [
            (0, Zone::CommercialLow),
            (1, Zone::ResidentialLow),
            (2, Zone::ResidentialLow),
        ] {
            let y = (row as f32 + 0.5) * CELL;
            let path = (0..4).map(|c| t.at((c as f32 - 1.5) * CELL, y)).collect();
            let pick = Pick::Block;
            assert!(t.w.apply(Command::ZoneSweep { pick, path, zone }));
        }
        t
    }

    fn at(&self, a: f32, b: f32) -> Point {
        (
            self.o.0 + self.u.0 * a + self.v.0 * b,
            self.o.1 + self.u.1 * a + self.v.1 * b,
        )
    }

    fn road(&mut self, a: Point, b: Point) -> bool {
        self.w.apply(Command::BuildRoad {
            ax: a.0,
            ay: a.1,
            bx: b.0,
            by: b.1,
            class: RoadClass::Street,
        })
    }

    fn run(&mut self, seconds: u32) {
        for _ in 0..(seconds as f32 / self.w.cfg.dt) as u32 {
            self.w.tick();
        }
    }
}

#[test]
fn trains_stop_at_the_station_and_go_on() {
    let mut t = Town::bare(1);
    t.w.railway.thins_out = Some(0);
    let station = t.w.land.rail.station().expect("a station").at;
    let (mut stood, mut moved, mut last) = (0, 0.0f32, Vec::<Train>::new());
    for _ in 0..(2.0 * APART_S / t.w.cfg.dt) as u32 {
        t.w.tick();
        let now = t.w.trains(0.0);
        for a in &now {
            if let Some(b) = last.iter().find(|b| b.number == a.number) {
                let step = (a.at - b.at) * if a.on { 1.0 } else { -1.0 };
                assert!((0.0..=SPEED * t.w.cfg.dt * 1.05).contains(&step), "{step}");
                moved = moved.max(step);
            }
        }
        if t.w.standing(0).next().is_some() {
            stood += 1;
            assert!(now.iter().any(|t| (t.at - station).abs() < 0.01));
        }
        last = now;
    }
    assert!(moved > 0.9 * SPEED * t.w.cfg.dt);
    assert!((stood as f32 * t.w.cfg.dt - 2.0 * STANDS_S).abs() < 1.0);
    let next = t.w.next_train(0);
    while t.w.totals.tick < next {
        t.w.tick();
    }
    assert!(t.w.standing(0).next().is_some());
}

#[test]
fn a_town_grows_from_the_station_without_any_road_to_it() {
    let mut t = Town::at_station(1);
    let mut on_foot = 0;
    for _ in 0..40 {
        t.run(30);
        on_foot += (0..t.w.agents.len() as u32)
            .filter(|&a| {
                t.w.outside.on_foot(a) && t.w.agents.state[a as usize] == AgentState::Walking
            })
            .count();
    }
    assert!(on_foot > 0, "nobody walked from the station");
    assert!(
        t.w.residents.population > 20,
        "{}",
        t.w.residents.population
    );
    assert!(t.w.homes_without_way_in().is_empty());
}

#[test]
fn a_save_keeps_the_railway_and_whoever_is_walking_from_it() {
    let mut t = Town::at_station(1);
    let walks = |w: &World| {
        (0..w.agents.len() as u32)
            .any(|a| w.outside.on_foot(a) && w.agents.state[a as usize] == AgentState::Walking)
    };
    while !walks(&t.w) {
        t.w.tick();
        assert!(t.w.totals.tick < 20_000);
    }
    let mut back = World::load(&t.w.save().expect("it saves")).expect("it opens");
    assert_eq!(back.state_hash(), t.w.state_hash());
    for _ in 0..3000 {
        t.w.tick();
        back.tick();
    }
    assert_eq!(back.state_hash(), t.w.state_hash());
}

#[test]
fn barriers_hold_cars_while_a_train_goes_by_and_let_them_go_after() {
    let mut t = Town::bare(1);
    t.w.railway.thins_out = Some(0);
    // A road over the track some way from the station, with a car on its way over it.
    let on = t.w.land.rail.station().expect("a station").at + 250.0;
    let (p, u) = t.w.land.rail.point(on);
    let across = |m: f32| (p.0 - u.1 * m, p.1 + u.0 * m);
    let (a, b) = (across(-150.0), across(150.0));
    assert!(t.road(a, b), "a level crossing");
    assert!(
        !t.road(across(10.0), t.at(-900.0, 300.0)),
        "a junction at it"
    );
    assert_eq!(t.w.railway.crossings.len(), 1);
    assert!(t.w.apply(Command::SpawnAgents { count: 150 }));
    let (mut closed, mut over, mut waited) = (0, 0, 0);
    for _ in 0..(8.0 * APART_S / t.w.cfg.dt) as u32 {
        t.w.tick();
        let c = &t.w.railway.crossings[0];
        let (shut, at, road) = (c.closed, c.at, c.road);
        closed += u32::from(shut);
        let train = t.w.trains(0.0);
        let train = train.iter().any(|t| (t.at - on).abs() < TRAIN_HALF);
        for lane in [2 * road, 2 * road + 1] {
            for agent in t.w.traffic.cars(lane) {
                let m = t.w.along(lane, t.w.agents.pos[agent as usize]);
                let near = (m - at).abs();
                if near < 4.0 {
                    over += 1;
                    assert!(!train, "a car on the track before a train");
                }
                waited += u32::from(shut && near < 20.0 && t.w.agents.speed[agent as usize] == 0.0);
            }
        }
    }
    let share = closed as f32 * t.w.cfg.dt / (8.0 * APART_S);
    assert!((0.05..0.3).contains(&share), "closed {share}");
    assert!(over > 0 && waited > 0, "{over} {waited}");
    // And nothing may be built on the line, nor a crosswalk beside it.
    assert!(!t.road(t.at(-300.0, -30.0), t.at(300.0, -30.0)));
    let (x, y) = across(18.0);
    assert!(!t.w.apply(Command::PlaceCrosswalk { x, y }));
}

#[test]
fn lots_leave_the_line_free() {
    let t = Town::at_station(3);
    for lot in t.w.lots.active_lots() {
        let ring = t.w.lots.outline(lot);
        assert!(!t.w.land.rail.touches(ring), "lot {lot}");
    }
    assert!(dist(t.o, t.at(0.0, 10.0)) > 9.0);
}

#[test]
fn nobody_tills_the_ground_the_railway_runs_over() {
    for seed in 1..5 {
        let mut w = World::on_map(
            MapKind::Flat,
            Config {
                seed,
                ..Config::default()
            },
            76,
            76,
        )
        .with_countryside(Some(100));
        w.apply(Command::UnlockAll);
        let fields = w.fields();
        assert!(!fields.is_empty());
        for f in fields.chunks(16) {
            let middle = (0..4).fold((0.0, 0.0), |m, k| {
                (m.0 + f[8 + 2 * k] / 4.0, m.1 + f[9 + 2 * k] / 4.0)
            });
            assert!(
                w.land.rail.gap(middle).is_none_or(|gap| gap > 0.0),
                "{middle:?}"
            );
        }
        // Nor can new ones be laid out there.
        let (on_track, _) = w.land.rail.point(w.land.rail.length() / 2.0);
        let path = vec![on_track];
        w.apply(Command::Farm { action: 1, path });
        assert_eq!(w.fields().len(), fields.len());
    }
}

#[test]
fn trains_come_often_until_a_street_leads_to_the_station_and_none_vanishes() {
    let mut t = Town::bare(1);
    let soon = (APART_S / t.w.cfg.dt) as u64;
    t.run(500);
    assert_eq!(t.w.railway.thins_out, None);
    assert!(t.w.next_train(0) - t.w.totals.tick <= soon);
    assert!(t.road(t.at(-60.0, 0.0), t.at(60.0, 0.0)));
    assert!(t.w.railway.doors[0].is_some() && t.w.railway.thins_out.is_some());
    let length = t.w.land.rail.length();
    let mut last = t.w.trains(0.0);
    for _ in 0..(600.0 / t.w.cfg.dt) as u32 {
        t.w.tick();
        let now = t.w.trains(0.0);
        for a in last
            .iter()
            .filter(|a| !now.iter().any(|b| b.number == a.number))
        {
            let left = if a.on { length - a.at } else { a.at };
            assert!(left < 0.0, "a train vanished {left} m from the end");
        }
        for b in now
            .iter()
            .filter(|b| !last.iter().any(|a| a.number == b.number))
        {
            let gone = if b.on { b.at } else { length - b.at };
            assert!(gone < 0.0, "a train appeared {gone} m along");
        }
        last = now;
    }
    assert!(last.iter().all(|t| World::place(t.number) == 0));
}

/// A town by the state's station and streets by one of its own up the line.
fn two_ends() -> Town {
    let mut t = Town::at_station(1);
    let here = t.w.land.rail.station().expect("a station");
    let rail = &t.w.land.rail;
    let mut at = here.at + 1400.0;
    let refusal = |at: f32| t.w.rail_station_refusal(Station { at, ..here });
    while at < rail.length() && refusal(at) != 0 {
        at += 20.0;
    }
    assert_eq!(refusal(at), 0, "no place for a second station");
    let b = rail.building_of(Station { at, ..here });
    let (x, y) = b.centre;
    assert!(t.w.apply(Command::PlaceRailStation { x, y }));
    let (u, v) = ((b.front.1, -b.front.0), b.front);
    let out = b.half + 14.0;
    let (ox, oy) = (
        x + v.0 * out - u.0 * 2.0 * CELL,
        y + v.1 * out - u.1 * 2.0 * CELL,
    );
    assert!(t.w.apply(Command::BuildGrid {
        ox,
        oy,
        ux: u.0,
        uy: u.1,
        cell: CELL,
        cols: 4,
        rows: 2,
        class: RoadClass::Street,
        bend: false,
    }));
    for (row, zone) in [(0.5, Zone::ResidentialLow), (1.5, Zone::CommercialLow)] {
        let path = (0..4)
            .map(|c| {
                let (a, b) = ((c as f32 + 0.5) * CELL, row * CELL);
                (ox + u.0 * a + v.0 * b, oy + u.1 * a + v.1 * b)
            })
            .collect();
        let pick = Pick::Block;
        assert!(t.w.apply(Command::ZoneSweep { pick, path, zone }));
    }
    assert!(t.w.railway.doors.iter().all(Option::is_some));
    t
}

#[test]
fn residents_ride_between_stations_and_a_save_keeps_them_aboard() {
    let mut t = two_ends();
    let aboard = |w: &World| {
        let rides = w.railway.service.rides.keys();
        rides
            .filter(|&&c| w.train_trip(c) == Some(crate::world::BusLeg::Aboard))
            .count()
    };
    while aboard(&t.w) == 0 {
        t.w.tick();
        assert!(t.w.totals.tick < 80_000, "nobody took the train");
    }
    let mut back = World::load(&t.w.save().expect("it saves")).expect("it opens");
    assert_eq!(back.state_hash(), t.w.state_hash());
    for _ in 0..4000 {
        t.w.tick();
        back.tick();
    }
    assert_eq!(back.state_hash(), t.w.state_hash());
    t.w.check_service().expect("sound");
    assert!(t.w.railway.service.boarded.iter().any(|b| b[0] + b[1] > 0));
    // Without the station everybody finds another way, or stays where they are.
    let (x, y) = t.w.station_ground(1).expect("it stands").centre;
    assert!(t.w.apply(Command::DeleteRoad { x, y }));
    t.run(1200);
    assert!(t.w.railway.service.rides.is_empty());
}

#[test]
fn the_town_pays_for_its_trains_and_level_crossings_still_open() {
    let mut t = two_ends();
    let (x, y) = t.w.station_ground(1).expect("it stands").centre;
    let before = t.w.rail_upkeep();
    assert!(!t.w.apply(Command::SetUnits { x, y, units: 4 }));
    assert!(t.w.apply(Command::SetUnits { x, y, units: 3 }));
    assert!(t.w.rail_upkeep() > before);
    // By day, once the timetable has filled.
    let on = t.w.land.rail.station().expect("a station").at + 700.0;
    let (p, u) = t.w.land.rail.point(on);
    let across = |m: f32| (p.0 - u.1 * m, p.1 + u.0 * m);
    assert!(t.road(across(-60.0), across(60.0)));
    t.run(900);
    let (mut closed, mut town) = (0, 0);
    let ticks = (1200.0 / t.w.cfg.dt) as u32;
    for _ in 0..ticks {
        t.w.tick();
        closed += u32::from(t.w.railway.crossings[0].closed);
        let trains = t.w.trains(0.0);
        town += u32::from(trains.iter().any(|t| World::place(t.number) != 0));
        for (i, a) in trains.iter().enumerate() {
            for b in &trains[i + 1..] {
                let apart = (a.at - b.at).abs();
                assert!(a.on != b.on || apart > 2.5 * TRAIN_HALF, "{apart} m apart");
            }
        }
    }
    let share = closed as f32 / ticks as f32;
    assert!((0.1..0.5).contains(&share), "closed {share}");
    assert!(town > 0);
}

#[test]
fn a_station_goes_and_comes_back_with_undo() {
    let mut t = two_ends();
    let b = t.w.station_ground(1).expect("it stands");
    let (x, y) = b.centre;
    assert!(!t.w.apply(Command::PlaceRailStation { x, y }), "two in one");
    assert!(t.w.apply(Command::DeleteRoad { x, y }));
    assert!(t.w.station_ground(1).is_none());
    assert!(t.w.apply(Command::Undo));
    let again = t.w.station_ground(2).expect("a new one in its place");
    assert!(dist(again.centre, b.centre) < 0.1);
    assert!(t.w.apply(Command::Redo));
    assert!(t.w.railway.service.open().next().is_none());
    // The state's own stays.
    let (x, y) = t.w.station_ground(0).expect("it stands").centre;
    t.w.apply(Command::DeleteRoad { x, y });
    assert!(t.w.station_ground(0).is_some());
}
