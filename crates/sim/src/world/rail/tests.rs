//! A town that grows from the station alone, and roads over the track (ADR 0118).

use super::*;
use crate::Config;
use crate::agents::AgentState;
use crate::geometry::dist;
use crate::land::MapKind;
use crate::road::RoadClass;
use crate::world::Command;
use crate::zone::{Pick, Zone};

const CELL: f32 = 80.0;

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
        let b = w.land.rail.building().expect("a flat map has a railway");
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
        if t.w.train_stands() {
            stood += 1;
            assert!(now.iter().any(|t| (t.at - station).abs() < 0.01));
        }
        last = now;
    }
    assert!(moved > 0.9 * SPEED * t.w.cfg.dt);
    assert!((stood as f32 * t.w.cfg.dt - 2.0 * STANDS_S).abs() < 1.0);
    let next = t.w.next_train();
    while t.w.totals.tick < next {
        t.w.tick();
    }
    assert!(t.w.train_stands());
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
    let soon = (APART_S / AT_FIRST as f32 / t.w.cfg.dt) as u64;
    t.run(500);
    assert_eq!(t.w.railway.thins_out, None);
    assert!(t.w.next_train() - t.w.totals.tick <= soon);
    assert!(t.road(t.at(-60.0, 0.0), t.at(60.0, 0.0)));
    assert!(t.w.railway.door.is_some() && t.w.railway.thins_out.is_some());
    assert!(t.w.next_train() - t.w.totals.tick <= soon);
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
    let (next, apart) = (t.w.next_train(), (APART_S / t.w.cfg.dt) as u64);
    assert_eq!(next % apart, 0);
}
