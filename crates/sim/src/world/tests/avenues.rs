//! Roads wider than a main road, up to four lanes each way, and their junctions (ADR 0091).
use super::*;
use crate::agents::AgentState;
use crate::road::{CUSTOM_CODE, Layout, SETBACK};

const CAR: u8 = 0;
const MEDIAN: u8 = 4;
const WALK: u8 = 6;

/// The spec's six-lane avenue, 27.2 m between its outer edges.
pub(super) const AVENUE: &[[u8; 3]] = &[
    [WALK, 0, 30],
    [CAR, 1, 32],
    [CAR, 1, 32],
    [CAR, 1, 32],
    [MEDIAN, 0, 20],
    [CAR, 0, 32],
    [CAR, 0, 32],
    [CAR, 0, 32],
    [WALK, 0, 30],
];
/// The main road, drawn as a design.
const MAIN: &[[u8; 3]] = &[[CAR, 1, 30], [CAR, 1, 30], [CAR, 0, 30], [CAR, 0, 30]];
pub(super) const IN_E: LaneId = 1;
pub(super) const IN_N: LaneId = 3;
pub(super) const IN_W: LaneId = 5;
pub(super) const IN_S: LaneId = 7;
pub(super) const OUT_E: LaneId = 0;
pub(super) const OUT_N: LaneId = 2;
pub(super) const OUT_W: LaneId = 4;
pub(super) const OUT_S: LaneId = 6;

pub(super) fn define(w: &mut World, strips: &[[u8; 3]]) -> RoadClass {
    let layout = Layout::from_flat(true, strips.as_flattened()).unwrap();
    assert_eq!(layout.check(), Ok(()));
    w.apply(Command::UnlockAll);
    w.apply(Command::DefineRoad {
        layout: layout.clone(),
    });
    let at = w.design_number(&layout).unwrap();
    w.class_of(CUSTOM_CODE + 2 * u32::from(at)).unwrap()
}

/// Four 300 m arms from the origin, east and west of one class, the others of another, the
/// second pair turned `angle` degrees from the first. Cars that finish a trip stay parked.
pub(super) fn cross(ew: &[[u8; 3]], ns: Option<&[[u8; 3]]>, angle: f32) -> World {
    let mut net = RoadNetwork::default();
    let centre = net.add_node(0.0, 0.0);
    for k in 0..4 {
        let turn = if k % 2 == 0 { 0.0 } else { angle };
        let a = (turn + (k / 2) as f32 * 180.0).to_radians();
        let arm = net.add_node(300.0 * a.cos(), 300.0 * a.sin());
        net.add_road(centre, arm, RoadClass::Street);
    }
    let mut w = World::new(Config::default(), net, Rng::new(1));
    (w.cfg.dwell_min_s, w.cfg.dwell_max_s) = (1e6, 1e6);
    let ew = define(&mut w, ew);
    let ns = ns.map(|strips| define(&mut w, strips));
    for k in 0..4 {
        if let Some(class) = if k % 2 == 0 { Some(ew) } else { ns } {
            set(&mut w, k, class);
        }
    }
    w
}

pub(super) fn set(w: &mut World, road: u32, class: RoadClass) {
    let (x, y) = w.roads.lane_point(2 * road, 150.0, 0.0);
    assert!(w.apply(Command::SetRoadClass { x, y, class }));
    if w.roads.road_class(road) != class {
        assert!(w.apply(Command::SetRoadClass { x, y, class }));
    }
}

pub(super) fn send(w: &mut World, from: LaneId, to: LaneId, count: u32) -> Vec<AgentId> {
    (0..count)
        .map(|_| {
            let agent = w.agents.push(w.roads.lane_from[from as usize]);
            let a = agent as usize;
            w.agents.dest[a] = w.roads.lane_to[to as usize];
            w.agents.path[a] = vec![from, to];
            w.agents.state[a] = AgentState::Entering;
            w.entering.push(agent);
            agent
        })
        .collect()
}

pub(super) fn run(w: &mut World, seconds: f32) {
    for _ in 0..(seconds / w.cfg.dt) as u32 {
        w.tick();
    }
}

pub(super) fn finished(w: &World, cars: &[AgentId]) -> usize {
    let parked = |&&a: &&AgentId| w.agents.state[a as usize] == AgentState::Parked;
    cars.iter().filter(parked).count()
}

/// Cars through a junction in ten minutes with every arm full: `[main, side]`.
fn throughput(mut w: World) -> [usize; 2] {
    let mut main = Vec::new();
    for (from, on, left, right) in [(IN_E, OUT_W, OUT_S, OUT_N), (IN_W, OUT_E, OUT_N, OUT_S)] {
        for _ in 0..80 {
            for (to, n) in [(on, 8), (left, 1), (right, 1)] {
                main.extend(send(&mut w, from, to, n));
            }
        }
    }
    let mut side = Vec::new();
    for (from, to) in [(IN_N, OUT_S), (IN_S, OUT_N)] {
        side.extend(send(&mut w, from, to, 200));
    }
    run(&mut w, 600.0);
    [finished(&w, &main), finished(&w, &side)]
}

#[test]
fn an_avenue_carries_far_more_than_a_main_road() {
    let [two, side_two] = throughput(cross(MAIN, None, 90.0));
    let [three, side_three] = throughput(cross(AVENUE, None, 90.0));
    // Not at the cost of the street that crosses it.
    assert!(side_three >= side_two, "{side_three} against {side_two}");
    assert!(three as f32 >= 1.3 * two as f32, "{three} against {two}");
}

#[test]
fn every_lane_of_an_avenue_carries_cars() {
    let mut w = cross(AVENUE, Some(AVENUE), 90.0);
    for (from, to) in [(IN_E, OUT_W), (IN_W, OUT_E), (IN_N, OUT_S), (IN_S, OUT_N)] {
        send(&mut w, from, to, 60);
    }
    let mut seen = BTreeSet::new();
    for _ in 0..90 {
        run(&mut w, 1.0);
        for lane in 0..8 {
            for t in Track::of(&w.roads, lane) {
                if !w.traffic.queue(t).is_empty() {
                    seen.insert((t.lane, t.index));
                }
            }
        }
        let copy = World::load(&w.save().unwrap()).unwrap();
        assert_eq!(copy.state_hash(), w.state_hash());
    }
    assert_eq!(seen.len(), 24, "{seen:?}");
    run(&mut w, 300.0);
    assert_eq!(w.stats().despawned_stuck, 0);
}

/// The ground each road takes up to its stop lines, as `[near, far]` corners left and right.
fn arm(w: &World, lane: LaneId) -> [(f32, f32); 4] {
    let net = &w.roads;
    let half = net.road_class(lane / 2).kerb();
    // Where people start to cross, half their crossing nearer.
    let near = net.lane_len[lane as usize] - net.mouth(lane);
    [(near, -half), (near, half), (0.0, half), (0.0, -half)]
        .map(|(s, side)| net.lane_point(lane, s, side))
}

#[test]
fn arms_of_a_wide_junction_do_not_overlap() {
    for ns in [None, Some(MAIN), Some(AVENUE)] {
        for angle in [45.0, 60.0, 90.0, 135.0] {
            let w = cross(AVENUE, ns, angle);
            for a in [IN_E, IN_N, IN_W, IN_S] {
                assert!((w.roads.setback(a) - SETBACK).abs() < 1e-3);
                for b in [IN_E, IN_N, IN_W, IN_S] {
                    if a < b {
                        let rings = [a, b].map(|l| crate::poly::ring(arm(&w, l)));
                        let both = crate::poly::intersect(&rings[..1], &rings[1..]);
                        let area: f32 = both.iter().flatten().map(|r| crate::poly::area(r)).sum();
                        assert!(area < 0.5, "{angle}: {a} and {b} share {area} m²");
                    }
                }
            }
        }
    }
}

#[test]
fn merges_into_fewer_lanes_starve_no_lane() {
    let two: &[[u8; 3]] = &[[CAR, 1, 32], [CAR, 1, 32], [CAR, 0, 32], [CAR, 0, 32]];
    let one: &[[u8; 3]] = &[[CAR, 1, 32], [CAR, 0, 32]];
    for (name, narrow) in [("two", two), ("one", one)] {
        let mut net = RoadNetwork::default();
        let nodes = [0.0, 300.0, 600.0].map(|x| net.add_node(x, 0.0));
        net.add_road(nodes[0], nodes[1], RoadClass::Street);
        net.add_road(nodes[1], nodes[2], RoadClass::Main);
        let mut w = World::new(Config::default(), net, Rng::new(1));
        (w.cfg.dwell_min_s, w.cfg.dwell_max_s) = (1e6, 1e6);
        for (road, strips) in [(0, AVENUE), (1, narrow)] {
            let class = define(&mut w, strips);
            let (x, y) = w.roads.lane_point(2 * road, 150.0, 0.0);
            assert!(w.apply(Command::SetRoadClass { x, y, class }));
        }
        assert_eq!((w.roads.tracks(0), w.roads.tracks(2) < 3), (3, true));
        let day = crate::clock::SECONDS_PER_DAY as f32
            / crate::clock::CLOCK_SECONDS_PER_SIM_SECOND as f32;
        let cars = send(&mut w, 0, 2, 5_000);
        let mut out = [0; 3];
        let mut last: Vec<Option<u8>> = vec![None; w.agents.len()];
        for _ in 0..(day / w.cfg.dt) as u32 {
            w.tick();
            for &a in &cars {
                let i = a as usize;
                let on = w.agents.state[i] == AgentState::Driving;
                if on && w.agents.lane[i] == 0 {
                    last[i] = Some(w.agents.on_track[i]);
                } else if on && let Some(track) = last[i].take() {
                    out[track as usize] += 1;
                }
            }
        }
        let (least, most) = (out.iter().min().unwrap(), out.iter().max().unwrap());
        assert!(least * 3 >= *most && *least > 20, "into {name}: {out:?}");
        // The queue lasted the day.
        assert!(
            out.iter().sum::<usize>() < cars.len(),
            "into {name}: {out:?}"
        );
        assert_eq!(w.stats().despawned_stuck, 0);
    }
}

#[test]
fn a_block_too_short_for_two_avenues_is_refused_and_shown() {
    let mut w = World::empty(Config::default(), 12, 12);
    let class = define(&mut w, AVENUE);
    let road = |x: f32, class| Command::BuildRoad {
        ax: x,
        ay: -200.0,
        bx: x,
        by: 200.0,
        class,
    };
    assert!(w.apply(Command::BuildRoad {
        ax: -300.0,
        ay: 0.0,
        bx: 300.0,
        by: 0.0,
        class,
    }));
    assert!(w.apply(road(0.0, class)));
    let hash = w.state_hash();
    let mut out = Vec::new();
    w.write_clearance(&[35.0, -200.0, 0.0, 35.0, 200.0, 0.0], class, &mut out);
    assert_eq!(out[..2], [-6.0, 4.0], "{out:?}");
    assert!(out[2..].as_chunks::<2>().0.iter().any(|p| p[0].abs() < 1.0));
    assert!(!w.apply(road(35.0, class)));
    assert_eq!(w.state_hash(), hash);
    assert!(w.apply(road(60.0, class)));
    // Widening a street beside it is held to the same.
    assert!(w.apply(road(-40.0, RoadClass::Street)));
    let widen = Command::SetRoadClass {
        x: -40.0,
        y: 100.0,
        class,
    };
    assert!(!w.apply(widen));
    w.write_clearance(&[-40.0, 100.0], class, &mut out);
    assert_eq!(out[0], -6.0);
}

/// From the kerb lane of an avenue the lane straight ahead may be one for buses.
#[test]
fn cars_from_an_avenue_keep_off_the_bus_lanes_ahead() {
    let mut w = cross(AVENUE, None, 90.0);
    let layout = Layout::ready()[1].1.clone();
    w.apply(Command::DefineRoad {
        layout: layout.clone(),
    });
    let at = w.design_number(&layout).unwrap();
    let buses = w.class_of(CUSTOM_CODE + 2 * u32::from(at)).unwrap();
    set(&mut w, 2, buses);
    assert!(w.roads.keeps_kerb(OUT_W) && w.roads.tracks(OUT_W) == 3);
    let cars = send(&mut w, IN_E, OUT_W, 150);
    let mut inside = BTreeSet::new();
    for _ in 0..600 {
        run(&mut w, 0.5);
        assert!(w.traffic.queue(Track::kerb(OUT_W)).is_empty());
        for index in 1..3 {
            if !w.traffic.queue(Track::new(OUT_W, index)).is_empty() {
                inside.insert(index);
            }
        }
    }
    assert_eq!((inside.len(), finished(&w, &cars)), (2, 150));
}

/// Two arms that leave side by side and part later clear each other where they part.
#[test]
fn arms_that_bend_towards_each_other_do_not_overlap() {
    let mut net = RoadNetwork::default();
    let [centre, east, south] =
        [(0., 0.), (300., 0.), (0., -300.)].map(|(x, y)| net.add_node(x, y));
    net.add_road(centre, east, RoadClass::Street);
    net.add_road(centre, south, RoadClass::Street);
    let mut w = World::new(Config::default(), net, Rng::new(1));
    let class = define(&mut w, AVENUE);
    set(&mut w, 0, class);
    assert!(w.apply(Command::BuildCurve {
        ax: 0.,
        ay: 0.,
        cx: 0.,
        cy: 60.,
        bx: 200.,
        by: 110.,
        class,
        chain: false,
    }));
    let net = &w.roads;
    let curve = net.road_count() as LaneId * 2 - 1;
    let near = net.lane_len[curve as usize] - net.mouth(curve);
    for (side, s) in [-13.6, 13.6]
        .into_iter()
        .flat_map(|k| [0., 5., 10.].map(|s| (k, s)))
    {
        let (x, y) = net.lane_point(curve, near - s, side);
        assert!(
            y > 13.5 || x < net.mouth_before(0),
            "{side} {s}: ({x}, {y})"
        );
    }
}

/// Roads change under the cars on them, and every state in between can be saved.
#[test]
fn avenues_come_and_go_under_full_traffic() {
    let mut w = cross(MAIN, Some(MAIN), 90.0);
    let [main, avenue] = [MAIN, AVENUE].map(|s| define(&mut w, s));
    let mut cars = Vec::new();
    for (from, to) in [(IN_E, OUT_W), (IN_W, OUT_N), (IN_N, OUT_S), (IN_S, OUT_W)] {
        cars.extend(send(&mut w, from, to, 100));
    }
    for k in 0..12 {
        run(&mut w, 15.0);
        let class = if k / 4 % 2 == 0 { avenue } else { main };
        set(&mut w, k % 4, class);
        let copy = World::load(&w.save().unwrap()).unwrap();
        assert_eq!(copy.state_hash(), w.state_hash(), "after change {k}");
    }
    run(&mut w, 1_200.0);
    assert_eq!((finished(&w, &cars), w.totals.despawned_stuck), (400, 0));
}

/// Everything that stands beside a road also finds room beside an avenue, and is served from it.
#[test]
fn placed_pieces_stand_beside_an_avenue() {
    let six = Layout::ready()[0].1.clone();
    let mut net = RoadNetwork::default();
    net.add_node(0.0, 0.0);
    net.add_node(900.0, 0.0);
    net.add_road(0, 1, RoadClass::Main);
    let mut w = World::new(Config::default(), net, Rng::new(3));
    w.apply(Command::UnlockAll);
    w.apply(Command::DefineRoad { layout: six });
    let class = w.class_of(CUSTOM_CODE).unwrap();
    assert!(w.apply(Command::SetRoadClass {
        x: 450.0,
        y: 0.0,
        class
    }));
    let y = -40.0;
    let kinds = (ParkKind::Pocket, SchoolKind::Primary);
    assert!(w.apply(Command::PlacePark {
        kind: kinds.0,
        x: 100.0,
        y
    }));
    assert!(w.apply(Command::PlaceSchool {
        kind: kinds.1,
        x: 220.0,
        y
    }));
    assert!(w.apply(Command::PlaceStation { x: 340.0, y }));
    let gas = crate::power::PlantKind::Gas;
    assert!(w.apply(Command::PlacePlant {
        kind: gas,
        x: 480.0,
        y
    }));
    let pump = crate::water::WaterKind::Pump;
    assert!(w.apply(Command::PlaceWater {
        kind: pump,
        x: 640.0,
        y
    }));
}
