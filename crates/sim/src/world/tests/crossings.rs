//! People crossing at lights, and main roads that keep moving past side streets.
use super::*;
use crate::agents::AgentState;
use crate::junction::{Control, Turn};

/// Everyone out on a crossing at a light, each with a lane whose cars drive beside them: the
/// one they came along, or the one they turn onto once they are past the corner of a left turn.
fn crossing(w: &World) -> Vec<(usize, LaneId)> {
    let mut out = Vec::new();
    for &agent in &w.walking {
        let a = agent as usize;
        let (lane, pos) = (w.agents.lane[a], w.agents.pos[a]);
        let (path, idx) = (&w.agents.path[a], w.agents.path_idx[a] as usize);
        let end = w.agents.way[a].end.min(w.roads.lane_len[lane as usize]);
        let stop = w.junctions.kerb(&w.roads, lane);
        let (from, to, half) = if let Some(&next) = path.get(idx + 1)
            && pos > stop
            && pos < end
        {
            (lane, next, 0)
        } else if idx > 0 && pos < w.junctions.clear_of(&w.roads, lane) {
            (path[idx - 1], lane, 1)
        } else {
            continue;
        };
        let node = w.roads.lane_to[from as usize];
        if w.junctions.control_at(node) != Control::Signal || to == from ^ 1 {
            continue;
        }
        match w.junctions.turn(from, to) {
            Turn::Right => {}
            Turn::Left if half == 1 => out.push((a, to ^ 1)),
            _ => out.push((a, from)),
        }
    }
    out
}

#[test]
fn nobody_is_on_a_crossing_while_the_cars_across_it_have_green() {
    let towns = [
        cycling::town(RoadClass::Main, 3),
        cycling::town_of(3, |w| avenues::define(w, avenues::AVENUE)),
    ];
    for (town, mut w) in towns.into_iter().enumerate() {
        let (mut seen, mut lefts) = (0u32, 0u32);
        for tick in 0..40_000 {
            w.tick();
            for (a, beside) in crossing(&w) {
                assert!(
                    w.junctions.has_green(&w.roads, beside),
                    "town {town}, tick {tick}: agent {a}, lane {} at {}",
                    w.agents.lane[a],
                    w.agents.pos[a]
                );
                seen += 1;
                lefts += u32::from(beside == w.agents.lane[a] ^ 1);
            }
        }
        assert!(seen > 1_000 && lefts > 50, "town {town}: {seen} {lefts}");
    }
}

#[test]
fn a_city_saved_with_people_on_a_crossing_carries_on_the_same() {
    let mut w = cycling::town(RoadClass::Main, 3);
    let mut saved = 0;
    for _ in 0..40_000 {
        w.tick();
        if saved < 5 && w.totals.tick.is_multiple_of(400) && !crossing(&w).is_empty() {
            let mut copy = World::load(&w.save().unwrap()).unwrap();
            for _ in 0..300 {
                w.tick();
                copy.tick();
            }
            assert_eq!(copy.state_hash(), w.state_hash());
            saved += 1;
        }
    }
    assert_eq!(saved, 5);
}

/// A long main road with four side streets and far more through traffic than turns: how many cars
/// on it stop for them, and how many pass.
fn stops_for_side_streets(seed: u64) -> (u32, u32) {
    let mut net = RoadNetwork::default();
    let at = |i: usize| i as f32 * 150.0;
    let main: Vec<_> = (0..25).map(|i| net.add_node(at(i), 0.0)).collect();
    for p in main.windows(2) {
        assert!(net.add_road(p[0], p[1], RoadClass::Main));
    }
    for (i, &corner) in main.iter().enumerate().take(14).skip(10) {
        let out = if i % 2 == 0 { 120.0 } else { -120.0 };
        let near = net.add_node(at(i), out);
        let far = net.add_node(at(i), 2.0 * out);
        assert!(net.add_road(corner, near, RoadClass::Street));
        assert!(net.add_road(near, far, RoadClass::Street));
    }
    let mut w = World::new(Config::default(), net, Rng::new(seed));
    w.spawn_agents(450);
    let mut last = vec![(LaneId::MAX, 0.0); w.agents.len()];
    let (mut passed, mut stopped) = (0u32, 0u32);
    for tick in 0..24_000 {
        w.tick();
        for (a, last) in last.iter_mut().enumerate() {
            if w.agents.state[a] != AgentState::Driving {
                continue;
            }
            let (lane, speed) = (w.agents.lane[a], w.agents.speed[a]);
            let on_main = |l: LaneId| w.roads.lane_class(l) == RoadClass::Main;
            let node = w.roads.lane_to[lane as usize];
            if tick > 6_000
                && on_main(lane)
                && w.junctions.control_at(node) == Control::Priority
                && w.agents.next_lanes(a as AgentId)[0].is_some_and(on_main)
            {
                passed += u32::from(last.0 != lane);
                stopped += u32::from(last.0 == lane && last.1 >= 0.5 && speed < 0.5);
            }
            *last = (lane, speed);
        }
    }
    assert_eq!(w.stats().despawned_stuck, 0, "side streets still empty");
    (stopped, passed)
}

#[test]
fn a_main_road_seldom_stops_for_its_side_streets() {
    let towns = (1..=4).map(stops_for_side_streets);
    let (stopped, passed) = towns.fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
    // With side streets let in after 20 seconds it was 23%.
    assert!(stopped * 5 < passed, "{stopped} stops, {passed} cars");
}

/// Someone on foot or on a bike who walks along `path` and never arrives, from `pos` along its
/// first lane. Riders whose agent ID is 5 more than a multiple of 6 wait farthest from the line.
pub(super) fn send(w: &mut World, path: Vec<LaneId>, pos: f32, bike: bool) -> usize {
    while w.agents.len() % 6 != 5 {
        w.agents.push(0);
    }
    let c = w.citizens.push(0, 0, 0, false, &mut Rng::new(3));
    // No household: only the walk itself runs.
    w.citizens.active[c as usize] = false;
    w.citizens.bike_out[c as usize] = bike;
    let agent = w.agents.push(w.roads.lane_from[path[0] as usize]);
    let a = agent as usize;
    w.agents.citizen[a] = Some(c);
    w.citizens.agent[c as usize] = Some(agent);
    w.agents.lane[a] = path[0];
    w.agents.walk_end[a] = f32::INFINITY;
    w.agents.path[a] = path;
    w.agents.pos[a] = pos;
    w.agents.state[a] = AgentState::Walking;
    w.walking.push(agent);
    w.settle_turn(agent);
    a
}

/// Both lights are wanted all the time, as in heavy traffic.
fn call_everyone(w: &mut World) {
    for n in 0..w.roads.node_count() as NodeId {
        if w.junctions.control_at(n) == Control::Signal {
            w.junctions.call_walk(n, Some(0));
            w.junctions.call_walk(n, Some(1));
        }
    }
}

#[test]
fn riders_between_two_close_lights_do_not_lock_them() {
    for start in 0..12 {
        for other in 0..12 {
            let mut net = RoadNetwork::default();
            let [far_w, west, east, far_e] =
                [-100.0, 0.0, 18.0, 118.0].map(|x| net.add_node(x, 0.0));
            for (a, b) in [(far_w, west), (west, east), (east, far_e)] {
                assert!(net.add_road(a, b, RoadClass::Main));
            }
            for (n, x) in [(west, 0.0), (east, 18.0)] {
                for y in [100.0, -100.0] {
                    let end = net.add_node(x, y);
                    assert!(net.add_road(n, end, RoadClass::Main));
                }
            }
            let mut w = World::new(Config::default(), net, Rng::new(1));
            let there = send(&mut w, vec![0, 2, 4], 5.0 * start as f32, true);
            let back = send(&mut w, vec![5, 3, 1], 5.0 * other as f32, true);
            for _ in 0..4_000 {
                call_everyone(&mut w);
                w.tick();
            }
            for a in [there, back] {
                assert_eq!(w.agents.path_idx[a], 2, "{start} {other}: {a}");
            }
        }
    }
}

#[test]
fn a_shallow_left_off_a_short_main_road_is_not_a_trap() {
    let mut net = RoadNetwork::default();
    let centre = net.add_node(0.0, 0.0);
    let turn = 48.0_f32.to_radians();
    let west = net.add_node(-14.0, 0.0);
    assert!(net.add_road(west, centre, RoadClass::Main));
    for (x, y, class) in [
        (
            100.0 * turn.cos(),
            100.0 * turn.sin(),
            RoadClass::Pedestrian,
        ),
        (100.0, -40.0, RoadClass::Main),
        (0.0, -100.0, RoadClass::Main),
    ] {
        let end = net.add_node(x, y);
        assert!(net.add_road(centre, end, class));
    }
    let mut w = World::new(Config::default(), net, Rng::new(1));
    assert_eq!(w.junctions.turn(0, 2), Turn::Left);
    // How far out they walk on a pedestrian street goes by their agent ID: these are all seven.
    let walkers: Vec<_> = (0..7)
        .map(|_| send(&mut w, vec![0, 2], 1.0, false))
        .collect();
    for _ in 0..4_000 {
        call_everyone(&mut w);
        w.tick();
    }
    for a in walkers {
        assert_eq!(w.agents.path_idx[a], 1, "{a}");
    }
}

#[test]
fn a_city_saved_after_an_edit_took_someone_off_a_crossing_carries_on_the_same() {
    let mut w = cycling::town(RoadClass::Main, 3);
    let mut tried = 0;
    while tried < 300 {
        w.tick();
        // The light only waits for this one person.
        let on = crossing(&w);
        let node = |lane: LaneId| w.roads.lane_to[lane as usize];
        let last = |&&(_, beside): &&(usize, LaneId)| {
            let there = on.iter().filter(|c| node(c.1) == node(beside));
            w.junctions.is_closing(node(beside)) && there.count() == 1
        };
        let Some(&(a, _)) = on.iter().find(last) else {
            continue;
        };
        tried += 1;
        let bytes = w.save().unwrap();
        let mut edited = World::load(&bytes).unwrap();
        let road = edited.agents.path[a].last().unwrap() / 2;
        let (x, y) = edited.roads.lane_point(2 * road, 60.0, 0.0);
        assert!(edited.apply(Command::DeleteRoad { x, y }));
        let mut copy = World::load(&edited.save().unwrap()).unwrap();
        for _ in 0..200 {
            edited.tick();
            copy.tick();
        }
        assert_eq!(copy.state_hash(), edited.state_hash(), "try {tried}");
    }
}

/// Moving cars on top of someone crossing a road, by where both are drawn, and how many cross.
pub(in crate::world) fn overlaps(w: &World) -> (u32, u32) {
    let people: Vec<_> = (w.walking.iter())
        .filter(|&&a| w.agents.speed[a as usize] > 0.0 && w.on_the_road(a))
        .map(|&a| w.pose(a))
        .collect();
    let mut hits = 0;
    if people.is_empty() {
        return (0, 0);
    }
    for a in 0..w.agents.len() {
        if w.agents.state[a] != AgentState::Driving || w.agents.speed[a] < 1.0 {
            continue;
        }
        let [x, y, heading] = w.pose(a as AgentId);
        let (sin, cos) = heading.sin_cos();
        hits += people
            .iter()
            .filter(|p| {
                let (dx, dy) = (p[0] - x, p[1] - y);
                (dx * cos + dy * sin).abs() < 2.2 && (dy * cos - dx * sin).abs() < 0.9
            })
            .count() as u32;
    }
    (hits, people.len() as u32)
}

/// Times a moving car runs over someone crossing a road, by where both are drawn.
pub(super) fn run_over(mut w: World) -> (u32, u32, u64, u64) {
    w.spawn_agents(500);
    let (mut hits, mut crossed) = (0, 0);
    for _ in 0..40_000 {
        w.tick();
        let (now, people) = overlaps(&w);
        hits += now;
        crossed += people;
    }
    (
        hits,
        crossed,
        w.stats().despawned_stuck,
        w.stats().trips_completed,
    )
}

#[test]
fn cars_do_not_drive_over_people_crossing() {
    for class in [RoadClass::Main, RoadClass::Street] {
        let (hits, crossed, stuck, trips) = run_over(cycling::town(class, 3));
        // Without either giving way it was 143 with main roads and 236 with streets.
        assert!(hits <= 5, "{class:?}: {hits}");
        assert_eq!(stuck, 0, "{class:?}");
        assert!(trips > 10_000, "{class:?}: {trips}");
        assert!(crossed > 1_000, "{class:?}: {crossed}");
    }
}
