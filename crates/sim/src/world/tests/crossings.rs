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
        let stop = w.junctions.stop[lane as usize];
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
    let mut w = cycling::town(RoadClass::Main, 3);
    let (mut seen, mut lefts) = (0u32, 0u32);
    for tick in 0..40_000 {
        w.tick();
        for (a, beside) in crossing(&w) {
            assert!(
                w.junctions.has_green(&w.roads, beside),
                "tick {tick}: agent {a}, lane {} at {}",
                w.agents.lane[a],
                w.agents.pos[a]
            );
            seen += 1;
            lefts += u32::from(beside == w.agents.lane[a] ^ 1);
        }
    }
    assert!(seen > 1_000 && lefts > 50, "{seen} {lefts}");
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

/// A long main road with four side streets and far more through traffic than turns.
#[test]
fn a_main_road_seldom_stops_for_its_side_streets() {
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
    let mut w = World::new(Config::default(), net, Rng::new(2));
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
    // With side streets let in after 20 seconds it was 23%.
    assert!(stopped * 5 < passed, "{stopped} stops, {passed} cars");
    assert_eq!(w.stats().despawned_stuck, 0, "side streets still empty");
}
