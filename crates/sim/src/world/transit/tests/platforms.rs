//! Stops on platforms inside the road (ADR 0094).

use super::*;
use crate::agents::AgentId;
use crate::road::{LaneId, Layout};
use crate::world::tests::crossings;

const WALK: u8 = 6;

/// Sidewalk, two car lanes, a platform and a bus lane, both ways: 29.6 m.
fn busway(w: &mut World) -> RoadClass {
    let strips: [[u8; 3]; 10] = [
        [WALK, 0, 26],
        [0, 1, 30],
        [0, 1, 30],
        [7, 0, 30],
        [1, 1, 32],
        [1, 0, 32],
        [7, 0, 30],
        [0, 0, 30],
        [0, 0, 30],
        [WALK, 0, 26],
    ];
    let layout = Layout::from_flat(true, strips.as_flattened()).unwrap();
    assert_eq!(layout.check(), Ok(()));
    assert!(w.apply(Command::DefineRoad { layout }));
    w.class_of(crate::road::CUSTOM_CODE).unwrap()
}

/// The town with a busway for a middle street.
fn busway_town() -> World {
    let mut w = town();
    let class = busway(&mut w);
    for x in (60..960).step_by(120) {
        let (x, y) = (x as f32, 120.0);
        assert!(w.apply(Command::SetRoadClass { x, y, class }));
    }
    w
}

#[test]
fn a_stop_goes_on_the_platform_or_at_the_kerb_by_where_it_is_asked_for() {
    let mut w = busway_town();
    assert!(stop(&mut w, 0, 60.0, 116.0));
    assert!(stop(&mut w, 0, 180.0, 109.0));
    assert!(stop(&mut w, 0, 780.0, 124.0));
    let berths = [0, 1, 2].map(|s| w.transit.berth(s));
    assert_eq!(berths, [Berth::Platform, Berth::Kerb, Berth::Platform]);
    let (lane, m) = w.transit.island(&w.roads, 0).unwrap();
    assert!((m - 4.7).abs() < 0.01 && w.roads.has_inner_buses(lane));
    assert_ne!(w.transit.island(&w.roads, 2).unwrap().0 % 2, lane % 2);
    // Undone and done again it is where it was.
    let hash = w.transit.point(2);
    assert!(w.apply(Command::Undo) && w.apply(Command::Redo));
    assert_eq!(
        (w.transit.berth(2), w.transit.point(2)),
        (Berth::Platform, hash)
    );
    assert_saves(&w);
}

#[test]
fn a_platform_far_from_any_crossing_gets_no_stop() {
    let mut net = RoadNetwork::default();
    net.add_node(0.0, 0.0);
    net.add_node(400.0, 0.0);
    net.add_road(0, 1, RoadClass::Main);
    let mut w = World::new(Config::default(), net, Rng::new(3));
    w.treasury.balance = 1_000_000;
    let class = busway(&mut w);
    assert!(w.apply(Command::SetRoadClass {
        x: 200.0,
        y: 0.0,
        class
    }));
    let mut out = Vec::new();
    w.write_stop_preview(0, 200.0, -4.0, false, &mut out);
    assert_eq!(out[2], 2.0, "it says why");
    assert!(!stop(&mut w, 0, 200.0, -4.0));
    assert!(w.apply(Command::PlaceCrosswalk { x: 260.0, y: 0.0 }));
    assert_eq!(w.crosswalk_snapshot().len(), 3 * 6, "one light per stage");
    assert!(stop(&mut w, 0, 200.0, -4.0));
}

/// Everyone waiting stands on the platform, and nobody walks through a car or over a lane without
/// a crossing.
#[test]
fn people_ride_from_platforms_and_back_by_the_crossings() {
    let mut w = busway_town();
    crosstown(&mut w);
    let (mut waited, mut hits, mut crossed, mut astray) = (0, 0, 0, 0);
    let mut rode = 0;
    for t in 0..60_000 {
        w.citizens.owns_car.fill(t % 2 == 0 && t < 200);
        w.tick();
        let (now, people) = crossings::overlaps(&w);
        hits += now;
        crossed += people;
        for a in 0..w.agents.len() as AgentId {
            let [x, y, _] = w.pose(a);
            match w.agents.state[a as usize] {
                AgentState::AtStop => {
                    let [_, y, _] = w.waiting_pose(w.agents.citizen[a as usize].unwrap());
                    let off = (y - 120.0).abs();
                    assert!((3.0..6.4).contains(&off), "waits {off} m from the middle");
                    waited += 1;
                }
                AgentState::Walking if (y - 120.0).abs() < 12.2 && !w.on_the_road(a) => {
                    let c = w.agents.citizen[a as usize].unwrap() as usize;
                    if w.citizens.bike_out[c] {
                        continue;
                    }
                    let mid = (x / 120.0 - (x / 120.0).round()).abs() * 120.0;
                    let off = (y - 120.0).abs();
                    // On the platform, or by a junction.
                    let wrong = mid > 25.0 && !(2.9..6.5).contains(&off);
                    astray += u32::from(wrong);
                }
                _ => {}
            }
        }
        rode = rode.max(count(&w, AgentState::Riding));
    }
    let info = w.line_info(0).unwrap();
    assert!(info.today + info.yesterday > 10, "{info:?}");
    assert!(waited > 1_000 && crossed > 1_000 && rode > 2);
    assert_eq!((astray, w.stats().despawned_stuck), (0, 0));
    assert!(hits <= 5, "{hits}");
    assert_saves(&w);
}

/// Cars that drive all along the middle street and start again, more than get through.
struct Jam {
    ways: [Vec<LaneId>; 2],
    cars: Vec<AgentId>,
}

impl Jam {
    fn new(w: &mut World, count: usize) -> Self {
        let east: Vec<LaneId> = (0..w.roads.lane_count() as LaneId)
            .filter(|&l| {
                let (x, y) = w.roads.lane_point(l, 60.0, 0.0);
                (y - 120.0).abs() < 1.0 && w.roads.lane_point(l, 70.0, 0.0).0 > x
            })
            .collect();
        assert_eq!(east.len(), 8);
        let west = east.iter().rev().map(|&l| l ^ 1).collect();
        let cars: Vec<_> = (0..count).map(|_| w.agents.push(0)).collect();
        Self {
            ways: [east, west],
            cars,
        }
    }

    fn send(&mut self, w: &mut World) {
        for (k, car) in self.cars.iter_mut().enumerate() {
            if w.agents.state[*car as usize] != AgentState::Parked {
                continue;
            }
            // Those who arrived would set out for somewhere else.
            w.agents.state[*car as usize] = AgentState::Dormant;
            *car = w.agents.push(0);
            let (car, a) = (*car, *car as usize);
            let way = &self.ways[k % 2];
            w.agents.dest[a] = w.roads.lane_to[way[7] as usize];
            w.agents.path[a] = way.clone();
            w.agents.path_idx[a] = 0;
            w.agents.look_ahead(car);
            w.agents.state[a] = AgentState::Entering;
            w.entering.push(car);
        }
    }
}

/// How many calls the buses of a line make at its stops along a street full of cars.
fn calls_in_a_jam(inside: bool) -> u32 {
    let mut w = busway_town();
    let off = if inside { 4.0 } else { 11.0 };
    let there = [60.0, 300.0, 660.0, 900.0].map(|x| (x, 120.0 - off));
    let back = [780.0, 540.0, 420.0, 180.0].map(|x| (x, 120.0 + off));
    for (k, (x, y)) in there.into_iter().chain(back).enumerate() {
        assert!(w.apply(match k {
            0 => Command::StartLoop { line: 0, x, y },
            _ => Command::PlaceStop { line: 0, x, y },
        }));
    }
    let mut jam = Jam::new(&mut w, 200);
    let mut calls = 0;
    let mut was = vec![Task::Depot; 8];
    for _ in 0..24_000 {
        jam.send(&mut w);
        w.tick();
        for (b, was) in w.transit.buses.iter().zip(&mut was) {
            calls += u32::from(b.task == Task::Stopped && *was != Task::Stopped);
            *was = b.task;
        }
    }
    calls
}

#[test]
fn a_busway_takes_buses_past_a_jam_that_holds_up_those_at_the_kerb() {
    let (inside, kerb) = (calls_in_a_jam(true), calls_in_a_jam(false));
    // Both wait at the ends, where they turn round over the streets beside.
    assert!(
        4 * inside > 5 * kerb && kerb > 0,
        "{inside} calls against {kerb}"
    );
}

/// Whether someone walking along a road is on neither its sidewalks nor a platform.
fn walks_on_a_lane(w: &World, agent: AgentId) -> bool {
    let a = agent as usize;
    let (lane, [x, y, _]) = (w.agents.lane[a], w.pose(agent));
    let on = w.roads.lane_point(lane, w.agents.pos[a], 0.0);
    let off = (x - on.0).hypot(y - on.1);
    let platform = [lane, lane ^ 1].iter().any(|&l| {
        let edges = w.roads.side(l).platform();
        edges.is_some_and(|[inner, outer]| (inner..=outer).contains(&off))
    });
    off < w.roads.road_class(lane / 2).half_m() - 0.1 && !platform
}

#[test]
fn nobody_walks_along_a_car_lane_once_the_platforms_are_gone() {
    let mut w = busway_town();
    let avenue = Layout::from_flat(
        true,
        [
            [WALK, 0, 30],
            [0, 1, 32],
            [0, 1, 32],
            [0, 1, 32],
            [4, 0, 20],
            [0, 0, 32],
            [0, 0, 32],
            [0, 0, 32],
            [WALK, 0, 30],
        ]
        .as_flattened(),
    );
    let layout = avenue.unwrap();
    assert!(w.apply(Command::DefineRoad { layout }));
    let class = w.class_of(crate::road::CUSTOM_CODE + 2).unwrap();
    for x in [60.0, 420.0, 780.0] {
        for y in [116.0, 124.0] {
            stop(&mut w, 0, x, y);
        }
    }
    let on_platforms = |w: &World| {
        let along = w.strolling_along().into_iter();
        along
            .filter(|&a| {
                let [_, y, _] = w.pose(a);
                (y - 120.0).abs() < 8.0
            })
            .count()
    };
    let mut seen = 0;
    for _ in 0..40_000 {
        w.citizens.owns_car.fill(false);
        w.tick();
        seen = on_platforms(&w);
        if seen > 2 {
            break;
        }
    }
    assert!(seen > 2, "{seen} on platforms at once");
    for x in (60..960).step_by(120) {
        let (x, y) = (x as f32, 120.0);
        assert!(w.apply(Command::SetRoadClass { x, y, class }));
    }
    for _ in 0..1_200 {
        for agent in w.strolling_along() {
            assert!(!walks_on_a_lane(&w, agent), "{:?}", w.pose(agent));
        }
        w.tick();
    }
}
