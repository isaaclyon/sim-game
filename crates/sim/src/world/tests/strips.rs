//! Bike lanes inside the road and sidewalks with a width of their own (ADR 0089).
use super::crossings::run_over;
use super::*;
use crate::agents::AgentState;
use crate::junction::Along;
use crate::road::Layout;
use std::f32::consts::FRAC_PI_2;

const CAR: u8 = 0;
const BIKE: u8 = 2;
const MEDIAN: u8 = 4;
const WALK: u8 = 6;

/// `cycling::town` with every road built to these `[kind, back, decimetres]`.
fn town(main: bool, strips: &[[u8; 3]]) -> World {
    let layout = Layout::from_flat(main, strips.as_flattened()).unwrap();
    assert_eq!(layout.check(), Ok(()));
    cycling::town_of(3, |w| {
        assert!(w.apply(Command::DefineRoad { layout }));
        w.class_of(crate::road::CUSTOM_CODE).unwrap()
    })
}

const BY_MEDIAN: &[[u8; 3]] = &[
    [CAR, 1, 30],
    [BIKE, 1, 14],
    [MEDIAN, 0, 10],
    [BIKE, 0, 14],
    [CAR, 0, 30],
];
const BETWEEN: &[[u8; 3]] = &[[CAR, 1, 28], [CAR, 0, 28], [BIKE, 0, 14], [CAR, 0, 28]];
const KERBED: &[[u8; 3]] = &[[BIKE, 1, 14], [CAR, 1, 30], [CAR, 0, 30], [BIKE, 0, 14]];

/// The same blocks with every road between two junctions turning out and back halfway.
fn bent() -> RoadNetwork {
    let mut net = RoadNetwork::default();
    for k in 0..32 {
        net.add_node((k % 8) as f32 * 120.0, (k / 8) as f32 * 120.0);
    }
    for id in 0..32 {
        let (x, y) = (net.node_x[id as usize], net.node_y[id as usize]);
        for (there, end, across) in [(id % 8 < 7, id + 1, true), (id < 24, id + 8, false)] {
            if !there {
                continue;
            }
            let mut last = id;
            for (on, out) in [(30.0, 0.0), (60.0, 30.0), (90.0, 0.0)] {
                let (dx, dy) = if across { (on, out) } else { (out, on) };
                let next = net.add_node(x + dx, y + dy);
                assert!(net.add_road(last, next, RoadClass::Street));
                last = next;
            }
            assert!(net.add_road(last, end, RoadClass::Street));
        }
    }
    net.rebuild_adjacency();
    net
}

fn define(w: &mut World, main: bool, strips: &[[u8; 3]]) -> RoadClass {
    let layout = Layout::from_flat(main, strips.as_flattened()).unwrap();
    w.apply(Command::DefineRoad {
        layout: layout.clone(),
    });
    let at = w.designs().position(|(l, _)| *l == layout).unwrap();
    w.class_of(crate::road::CUSTOM_CODE + 2 * at as u32)
        .unwrap()
}

/// Gives the roads these classes in turn.
fn mix(w: &mut World, classes: &[RoadClass]) {
    for road in 0..w.roads.road_count() as u32 {
        let class = classes[road as usize % classes.len()];
        let mid = w.roads.lane_len[2 * road as usize] / 2.0;
        let (x, y) = w.roads.lane_point(2 * road, mid, 0.0);
        if w.roads.road_class(road) != class {
            assert!(w.apply(Command::SetRoadClass { x, y, class }));
        }
        assert_eq!(w.roads.road_class(road), class);
    }
}

/// Whichever road a bike lane inside the road meets, at a junction, on a bend or half way along.
#[test]
fn cars_do_not_drive_over_riders_where_roads_differ() {
    let street = |_: &mut World| RoadClass::Street;
    let own = |main, strips| move |w: &mut World| define(w, main, strips);
    type Pick<'a> = &'a dyn Fn(&mut World) -> RoadClass;
    let [by_median, between] = [own(false, BY_MEDIAN), own(true, BETWEEN)];
    let mixes: [(&str, bool, [Pick; 2]); 3] = [
        ("with streets", false, [&by_median, &street]),
        ("bends with streets", true, [&by_median, &street]),
        (
            "bends with a kerb lane",
            true,
            [&between, &own(false, KERBED)],
        ),
    ];
    let mut bad = Vec::new();
    for (name, bends, picks) in mixes {
        let net = if bends {
            bent()
        } else {
            RoadNetwork::generate_lattice(8, 4, 120.0)
        };
        let mut w = cycling::town_on(net, 3, |_| RoadClass::Street);
        let classes = picks.map(|p| p(&mut w));
        mix(&mut w, &classes);
        let (hits, crossed, stuck, trips) = run_over(w);
        // Hundreds when riders took the wrong side of cars or nobody gave way at bends. Those left
        // are cars grazing a rider beside them.
        if hits > 10 || stuck > 0 || trips < 7_000 || crossed < 30_000 {
            bad.push((name, hits, crossed, stuck, trips));
        }
    }
    assert!(bad.is_empty(), "{bad:?}");
}

/// A long road with a node every 120 m, and riders on it all the time: a bike lane between the
/// lanes for cars costs drivers no more time than one at the kerb.
#[test]
fn a_bike_lane_between_car_lanes_does_not_slow_cars_at_joints() {
    const AT_KERB: &[[u8; 3]] = &[[CAR, 1, 28], [CAR, 0, 28], [CAR, 0, 28], [BIKE, 0, 14]];
    let speeds = |strips| {
        let mut net = RoadNetwork::default();
        let nodes: Vec<_> = (0..13)
            .map(|k| net.add_node(k as f32 * 120.0, 0.0))
            .collect();
        for p in nodes.windows(2) {
            assert!(net.add_road(p[0], p[1], RoadClass::Street));
        }
        net.rebuild_adjacency();
        let mut w = World::new(Config::default(), net, Rng::new(4));
        w.treasury.balance = 10_000_000;
        w.sync_roads();
        let class = define(&mut w, true, strips);
        mix(&mut w, &[class]);
        w.spawn_agents(250);
        let (mut sum, mut cars) = ([0.0; 2], [0.0; 2]);
        for tick in 0..6_000 {
            if tick % 100 == 0 {
                crossings::send(&mut w, (0..12).map(|r| 2 * r).collect(), 5.0, true);
            }
            w.tick();
            for a in 0..w.agents.len() {
                if tick > 1_000 && w.agents.state[a] == AgentState::Driving {
                    let way = (w.agents.lane[a] % 2) as usize;
                    sum[way] += w.agents.speed[a];
                    cars[way] += 1.0;
                }
            }
        }
        [sum[0] / cars[0], sum[1] / cars[1]]
    };
    let (kerb, between) = (speeds(AT_KERB), speeds(BETWEEN));
    for way in 0..2 {
        // 14 and 23% slower while cars that end a trip where two roads meet stopped there first.
        assert!(
            between[way] > 0.95 * kerb[way],
            "{between:?} m/s, {kerb:?} with the lane at the kerb"
        );
    }
}

/// Where cars may change track over the riders' lane at every bend, many at once.
#[test]
fn a_busy_town_with_bike_lanes_between_car_lanes_does_not_jam_at_its_bends() {
    let mut w = cycling::town_on(bent(), 3, |_| RoadClass::Street);
    let class = define(&mut w, true, BETWEEN);
    mix(&mut w, &[class]);
    w.spawn_agents(1_000);
    for _ in 0..20_000 {
        w.tick();
    }
    // About 5,800, and 4,300 at most with a junction's right of way between cars (six towns).
    let trips = w.stats().trips_completed;
    assert!(trips > 5_000, "{trips}");
}

/// Through a junction, onto a road that bears left by anything from a slight bend to a turn.
#[test]
fn riders_bear_left_at_a_junction_without_crossing_cars_unseen() {
    for (main, strips) in [(false, BY_MEDIAN), (true, BETWEEN), (false, KERBED)] {
        for degrees in (20..=60).step_by(5) {
            let mut net = RoadNetwork::default();
            let centre = net.add_node(0.0, 0.0);
            let ahead = (degrees as f32).to_radians();
            let west = net.add_node(-120.0, 0.0);
            assert!(net.add_road(west, centre, RoadClass::Street));
            for angle in [ahead, -FRAC_PI_2] {
                let end = net.add_node(120.0 * angle.cos(), 120.0 * angle.sin());
                assert!(net.add_road(centre, end, RoadClass::Street));
            }
            net.rebuild_adjacency();
            let mut w = World::new(Config::default(), net, Rng::new(4));
            w.treasury.balance = 10_000_000;
            w.sync_roads();
            let class = define(&mut w, main, strips);
            mix(&mut w, &[class]);
            w.spawn_agents(80);
            let (mut hits, mut near) = (0, 0);
            for tick in 0..8_000 {
                if tick % 40 == 0 {
                    crossings::send(&mut w, vec![0, 2], 60.0, true);
                }
                w.tick();
                let (now, people) = crossings::overlaps(&w);
                hits += now;
                near += people;
            }
            assert!(near > 1_000, "{degrees} degrees: {near} near");
            assert!(hits <= 4, "{degrees} degrees, {strips:?}: {hits} hits");
        }
    }
}

/// Along right-angled bends, both ways, cars and riders side by side.
#[test]
fn riders_keep_their_lane_round_a_bend() {
    let mut net = RoadNetwork::default();
    let nodes: Vec<_> = (0..13)
        .map(|k| net.add_node((k / 2 + k % 2) as f32 * 80.0, (k / 2) as f32 * 80.0))
        .collect();
    for pair in nodes.windows(2) {
        assert!(net.add_road(pair[0], pair[1], RoadClass::Street));
    }
    net.rebuild_adjacency();
    for (main, strips, open) in [(false, BY_MEDIAN, true), (true, BETWEEN, false)] {
        let mut w = World::new(Config::default(), net.clone(), Rng::new(4));
        w.treasury.balance = 10_000_000;
        w.sync_roads();
        let class = define(&mut w, main, strips);
        mix(&mut w, &[class]);
        let none = crate::junction::Control::None;
        assert!(
            (1..12).all(|n| (w.junctions.control_at(n) == none) == open),
            "{strips:?}"
        );
        w.spawn_agents(60);
        let (mut hits, mut near) = (0, 0);
        for tick in 0..12_000 {
            if tick % 100 == 0 {
                let (there, back) = ((0..12).map(|r| 2 * r), (0..12).rev().map(|r| 2 * r + 1));
                crossings::send(&mut w, there.collect(), 5.0, true);
                crossings::send(&mut w, back.collect(), 5.0, true);
            }
            w.tick();
            let (now, people) = crossings::overlaps(&w);
            hits += now;
            near += people;
        }
        assert!(hits <= 5 && near > 10_000, "{strips:?}: {hits} of {near}");
    }
}

#[test]
fn cars_do_not_drive_over_riders_on_bike_lanes_inside_the_road() {
    for (main, strips) in [(true, BY_MEDIAN), (false, BY_MEDIAN), (true, BETWEEN)] {
        let (hits, crossed, stuck, trips) = run_over(town(main, strips));
        // Going by the roads crossed alone, as from the kerb, it was 57 to 79.
        assert!(hits <= 5, "{main} {strips:?}: {hits}");
        assert_eq!(stuck, 0, "{main} {strips:?}");
        assert!(
            // Fewer are out on it at a time where a median keeps people to their side (ADR 0094).
            trips > 10_000 && crossed > 20_000,
            "{main} {strips:?}: {trips} {crossed}"
        );
    }
}

#[test]
fn people_spread_over_a_wide_sidewalk_and_not_a_usual_one() {
    let w = town(
        false,
        &[[WALK, 0, 20], [CAR, 1, 28], [CAR, 0, 28], [WALK, 0, 50]],
    );
    let sides = |lane| {
        (0..7)
            .map(|who| Along::walking(&w.roads, lane, who).side)
            .collect::<Vec<_>>()
    };
    // A metre clear of either edge.
    let wide = sides(0);
    assert!(
        (wide[0] - 3.8).abs() < 1e-4 && (wide[6] - 6.8).abs() < 1e-4,
        "{wide:?}"
    );
    assert!(sides(1).iter().all(|&s| (s - 3.8).abs() < 1e-4));
}
