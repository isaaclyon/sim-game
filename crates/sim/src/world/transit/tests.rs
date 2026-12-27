//! Bus lines (ADR 0069).
mod fares;
mod lanes;
mod loops;
mod modes;
mod platforms;
mod rush;
mod spacing;
mod via;

use super::*;
use crate::geometry::{Point, dist};
use crate::rng::Rng;
use crate::road::{RoadClass, RoadNetwork};
use crate::world::World;
use crate::zone::Zone;
use crate::{Command, Config};

/// Homes at the west end of a town 960 m long and one block deep, work and shops at the east.
fn town() -> World {
    let mut w = World::new(
        Config {
            ignore_demand: true,
            ..Config::default()
        },
        RoadNetwork::generate_lattice(9, 3, 120.0),
        Rng::new(3),
    );
    w.treasury.balance = 10_000_000;
    for (x, zone) in [
        (60.0, Zone::ResidentialLow),
        (180.0, Zone::ResidentialLow),
        (780.0, Zone::CommercialLow),
        (900.0, Zone::IndustrialLow),
    ] {
        for y in [60.0, 180.0] {
            assert!(w.apply(Command::FillBlock { x, y, zone }));
        }
    }
    w
}

fn stop(w: &mut World, line: LineId, x: f32, y: f32) -> bool {
    w.apply(Command::PlaceStop { line, x, y })
}

/// A line along the middle street from the homes to the work and back.
fn crosstown(w: &mut World) {
    for x in [60.0, 180.0, 780.0, 900.0] {
        assert!(stop(w, 0, x, 115.0));
    }
}

fn run(w: &mut World, ticks: u32) {
    for _ in 0..ticks {
        w.tick();
    }
}

fn count(w: &World, state: AgentState) -> usize {
    w.agents.state.iter().filter(|&&s| s == state).count()
}

/// Bus `b` stands on the lane its line calls at its stop on.
fn assert_at_its_stop(w: &World, b: usize) {
    let bus = &w.transit.buses[b];
    let trip = w.transit.loops[bus.line as usize].as_ref().unwrap();
    let visit = trip.visits[trip.find(bus.stop, bus.back).unwrap()];
    assert_eq!(w.agents.lane[bus.agent as usize], visit.lane);
}

/// Saving checks every invariant on the way back in, and nothing derived may matter.
fn assert_saves(w: &World) -> World {
    let mut loaded = World::load(&w.save().unwrap()).unwrap();
    assert_eq!(loaded.state_hash(), w.state_hash());
    loaded.ensure_transit();
    assert_eq!(
        loaded.transit.headed, w.transit.headed,
        "counted right as they came and went"
    );
    loaded
}

#[test]
fn a_line_runs_from_its_second_stop_and_buses_call_at_every_stop() {
    let mut w = town();
    let funds = w.treasury.balance;
    let upkeep = w.money().upkeep;
    assert!(stop(&mut w, 0, 60.0, 115.0));
    assert_eq!(w.treasury.balance, funds - STOP_COST);
    run(&mut w, 100);
    assert!(!w.line_info(0).unwrap().runs);
    assert_eq!((w.transit.buses.len(), w.money().upkeep), (0, upkeep));

    assert!(stop(&mut w, 0, 420.0, 115.0));
    assert!(stop(&mut w, 0, 900.0, 125.0));
    assert_eq!(w.money().upkeep, upkeep + 2 * BUS_UPKEEP);
    let info = w.line_info(0).unwrap();
    assert!(info.runs && info.stops == 3 && info.every < info.round);
    let mut calls = [0; 3];
    let mut was = Task::Depot;
    for _ in 0..12_000 {
        w.tick();
        let b = &w.transit.buses[0];
        if b.task == Task::Stopped && was != Task::Stopped {
            calls[b.stop as usize] += 1;
            assert_at_its_stop(&w, 0);
        }
        was = b.task;
    }
    assert!(calls.iter().all(|&n| n >= 2), "{calls:?}");
    assert!(
        calls[1] >= calls[0].max(calls[2]),
        "the middle one is called at both ways: {calls:?}"
    );
    assert_eq!(w.stats().despawned_stuck, 0);
}

#[test]
fn stops_are_refused_off_roads_too_close_when_broke_and_in_a_village() {
    let mut w = town();
    let hash = w.state_hash();
    assert!(!stop(&mut w, 0, -300.0, -300.0), "no road");
    assert!(!stop(&mut w, 1, 60.0, 115.0), "line 0 comes first");
    assert!(!stop(&mut w, 0, f32::NAN, 0.0));
    assert_eq!(w.state_hash(), hash);
    assert!(stop(&mut w, 0, 60.0, 115.0));
    assert!(!stop(&mut w, 0, 80.0, 115.0), "too near its line's last");
    assert!(stop(&mut w, 1, 80.0, 115.0), "another line may stop there");
    w.treasury.balance = STOP_COST - 1;
    assert!(!stop(&mut w, 0, 420.0, 115.0), "broke");
    let mut w = town().with_era(crate::Era::Village);
    assert!(!stop(&mut w, 0, 60.0, 115.0), "buses come with the town");
    assert!(w.apply(Command::SetRoadClass {
        x: 60.0,
        y: 120.0,
        class: RoadClass::TreeLined
    }));
}

#[test]
fn people_without_cars_ride_to_work_they_could_not_reach_and_home_again() {
    let mut w = town();
    crosstown(&mut w);
    // Nobody owns a car or walks far, so only the bus joins homes and work.
    let strand = |w: &mut World| {
        w.citizens.owns_car.fill(false);
        w.citizens.walk_limit.fill(300.0);
    };
    let (mut rode, mut home) = (0, 0);
    let mut aboard = Vec::new();
    for t in 0..60_000 {
        strand(&mut w);
        w.tick();
        if t % 64 == 0 {
            for &c in w.transit.buses.iter().flat_map(|b| &b.aboard) {
                if !aboard.contains(&c) {
                    aboard.push(c);
                    rode += 1;
                }
                home +=
                    u32::from(w.citizens.activity[c as usize] == crate::citizen::Activity::Home);
            }
        }
    }
    assert!(rode > 10 && home > 0, "{rode} rode, {home} seen going home");
    let there = (0..w.citizens.active.len())
        .filter(|&c| w.citizens.job[c].is_some() && w.citizens.commute[c] > 0)
        .count();
    assert!(there > 10, "{there} got to work");
    let info = w.line_info(0).unwrap();
    assert!(info.today + info.yesterday > 10, "{info:?}");
    assert_eq!(w.stats().despawned_stuck, 0);

    // Without the line nobody new finds work across town.
    let mut other = town();
    for _ in 0..60_000 {
        strand(&mut other);
        other.tick();
    }
    assert!(other.stats().unemployed > w.stats().unemployed);
}

/// Runs until people are on buses and waiting for them.
fn busy() -> World {
    let mut w = town();
    crosstown(&mut w);
    for _ in 0..80_000 {
        w.citizens.owns_car.fill(false);
        w.tick();
        if count(&w, AgentState::Riding) > 2 && count(&w, AgentState::AtStop) > 0 {
            return w;
        }
    }
    panic!("nobody rides");
}

#[test]
fn a_saved_city_goes_on_the_same_with_people_on_its_buses() {
    let mut w = busy();
    let mut loaded = assert_saves(&w);
    for _ in 0..4_000 {
        w.tick();
        loaded.tick();
    }
    assert_eq!(loaded.state_hash(), w.state_hash());
}

#[test]
fn everyone_gets_off_when_a_line_or_its_street_goes() {
    // Its stops go one by one.
    let mut w = busy();
    for x in [60.0, 180.0, 780.0] {
        assert!(w.apply(Command::DeleteRoad { x, y: 120.0 }));
        assert_saves(&w);
    }
    assert_eq!(count(&w, AgentState::Riding), 0, "one stop is no line");
    assert!(w.transit.buses.iter().all(|b| b.task == Task::Retired));
    run(&mut w, 2_000);
    assert_eq!(count(&w, AgentState::AtStop), 0);
    assert_saves(&w);

    // Its street closes to cars under it: the stop goes with it, and undo brings both back.
    let mut w = busy();
    let close = Command::SetRoadClass {
        x: 180.0,
        y: 120.0,
        class: RoadClass::Pedestrian,
    };
    assert!(w.apply(close));
    assert_eq!(w.transit.lines[0].len(), 3);
    assert_saves(&w);
    run(&mut w, 500);
    assert!(w.apply(Command::Undo));
    let xs: Vec<f32> = (w.transit.lines[0].iter())
        .map(|&s| w.transit.point(s).0)
        .collect();
    assert_eq!(xs, [60.0, 180.0, 780.0, 900.0], "back in its place");
    assert_saves(&w);
    run(&mut w, 2_000);
    assert_saves(&w);
    assert!(w.apply(Command::Redo));
    assert_eq!(w.transit.lines[0].len(), 3);
}

#[test]
fn the_budget_adds_buses_at_once_and_takes_them_off_at_a_stop() {
    let mut w = town();
    crosstown(&mut w);
    let units = |w: &mut World, units| {
        w.apply(Command::SetUnits {
            x: 60.0,
            y: 120.0,
            units,
        })
    };
    let running = |w: &World| w.transit.buses_of(0).count();
    let upkeep = w.money().upkeep;
    assert_eq!(running(&w), 2);
    assert!(units(&mut w, 5) && !units(&mut w, 5) && !units(&mut w, 7));
    assert_eq!(running(&w), 5);
    assert_eq!(w.money().upkeep, upkeep + 3 * BUS_UPKEEP);
    run(&mut w, 1_000);
    assert!(units(&mut w, 1));
    assert_eq!(running(&w), 5, "they finish their leg");
    run(&mut w, 3_000);
    assert_eq!(running(&w), 1);
    assert!(units(&mut w, 3));
    assert_eq!(w.transit.buses.len(), 5, "retired ones come back first");
    assert_saves(&w);
}

#[test]
fn stops_undo_and_redo_in_their_place() {
    let mut w = town();
    crosstown(&mut w);
    let (order, funds) = (w.transit.lines[0].clone(), w.treasury.balance);
    assert!(w.apply(Command::Undo));
    assert_eq!(w.transit.lines[0], order[..3]);
    assert_eq!(w.treasury.balance, funds + STOP_COST);
    assert!(w.apply(Command::Redo));
    assert_eq!((w.transit.lines[0].len(), w.treasury.balance), (4, funds));
    // Bulldozing the second and taking that back puts it second again.
    assert!(w.apply(Command::DeleteRoad { x: 180.0, y: 120.0 }));
    assert!(w.apply(Command::Undo));
    let second = w.transit.lines[0][1];
    assert_eq!(w.transit.point(second).0, 180.0);
}

#[test]
fn a_line_on_one_way_streets_goes_round_the_block() {
    let mut w = town();
    for (x, y) in [(180.0, 120.0), (300.0, 120.0)] {
        assert!(w.apply(Command::SetRoadClass {
            x,
            y,
            class: RoadClass::OneWay
        }));
    }
    assert!(stop(&mut w, 0, 60.0, 115.0));
    assert!(stop(&mut w, 0, 300.0, 115.0));
    let trip = w.transit.loops[0].clone().unwrap();
    for leg in &trip.legs {
        for pair in leg.windows(2) {
            assert_eq!(
                w.roads.lane_to[pair[0] as usize],
                w.roads.lane_from[pair[1] as usize]
            );
            assert_ne!(pair[1], pair[0] ^ 1, "no turning round in the street");
        }
        assert!(leg.iter().all(|&l| w.roads.drives(l)));
    }
    run(&mut w, 6_000);
    assert_eq!(w.stats().despawned_stuck, 0);
}

#[test]
fn a_line_to_a_dead_end_turns_round_there() {
    let mut w = World::new(Config::default(), RoadNetwork::default(), Rng::new(1));
    assert!(w.apply(Command::BuildRoad {
        ax: 0.0,
        ay: 0.0,
        bx: 400.0,
        by: 0.0,
        class: RoadClass::Street
    }));
    assert!(stop(&mut w, 0, 50.0, 4.0));
    assert!(stop(&mut w, 0, 350.0, 4.0));
    let mut calls = [0; 2];
    let mut was = Task::Depot;
    for _ in 0..8_000 {
        w.tick();
        let b = &w.transit.buses[0];
        if b.task == Task::Stopped && was != Task::Stopped {
            calls[b.stop as usize] += 1;
            assert_at_its_stop(&w, 0);
        }
        was = b.task;
    }
    assert!(calls.iter().all(|&n| n >= 2), "{calls:?}");
    assert_eq!(w.stats().despawned_stuck, 0);
}

#[test]
fn a_bus_going_round_a_jam_still_comes_to_its_own_stop() {
    let mut w = town();
    crosstown(&mut w);
    let mut detoured = 0;
    for _ in 0..20_000 {
        w.tick();
        for b in 0..w.transit.buses.len() {
            let a = w.transit.buses[b].agent as usize;
            if w.transit.buses[b].task == Task::Stopped {
                assert_at_its_stop(&w, b);
                continue;
            }
            let i = w.agents.path_idx[a] as usize;
            if w.agents.state[a] != AgentState::Driving || i + 1 >= w.agents.path[a].len() {
                continue;
            }
            // As if the lane ahead were jammed, and had been for a while.
            let (lane, next) = (w.agents.path[a][i], w.agents.path[a][i + 1]);
            if !w.agents.cleared[a] && w.totals.tick.is_multiple_of(100) {
                let before = w.totals.detours;
                let waited = std::mem::replace(&mut w.agents.stuck_ticks[a], 300);
                w.try_detour(a as u32, lane, next);
                w.agents.stuck_ticks[a] = waited;
                detoured += w.totals.detours - before;
            }
        }
    }
    assert!(detoured > 5, "{detoured}");
}

#[test]
fn a_new_junction_at_a_stop_moves_it_along_and_undo_puts_it_back() {
    let mut w = World::new(Config::default(), RoadNetwork::default(), Rng::new(1));
    let road = |bx, by, ax| Command::BuildRoad {
        ax,
        ay: 0.0,
        bx,
        by,
        class: RoadClass::Street,
    };
    assert!(w.apply(road(400.0, 0.0, 0.0)));
    for x in [40.0, 100.0, 300.0] {
        assert!(stop(&mut w, 0, x, 5.0));
    }
    let places = |w: &World| -> Vec<Point> {
        (w.transit.lines[0].iter())
            .map(|&s| w.transit.point(s))
            .collect()
    };
    assert!(w.apply(road(100.0, 150.0, 100.0)));
    let moved = places(&w);
    assert!(
        (dist(moved[1], (100.0, 0.0)) - 12.0).abs() < 0.1,
        "{moved:?}"
    );
    assert_eq!((moved[0], moved[2]), ((40.0, 0.0), (300.0, 0.0)));
    let kerb = w.transit.kerb(&w.roads, w.transit.lines[0][1]);
    assert!(kerb.1 > 3.0, "on the side it was on: {kerb:?}");
    assert_saves(&w);
    assert!(w.apply(Command::Undo));
    assert_eq!(places(&w)[1], (100.0, 0.0));
    assert!(w.apply(Command::Redo));
    assert_eq!(places(&w), moved);
}

#[test]
fn a_stop_pushed_along_a_bend_faces_the_road_where_it_stands() {
    let mut w = World::new(Config::default(), RoadNetwork::default(), Rng::new(1));
    assert!(w.apply(Command::BuildCurve {
        ax: 0.0,
        ay: 0.0,
        cx: 40.0,
        cy: 0.0,
        bx: 40.0,
        by: 40.0,
        class: RoadClass::Street,
        chain: false,
    }));
    let f = w.stop_spot(0, 0.0, 5.0).unwrap();
    let heading = w.roads.lane_heading(f.road * 2, 12.0);
    let along = f.front.0 * heading.cos() + f.front.1 * heading.sin();
    assert!(along.abs() < 0.01 && f.front.1 < 0.0, "{f:?}");
}
