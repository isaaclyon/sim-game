//! Cars and walkers move the way things move (ADR 0065).
use super::*;
use crate::agents::AgentState;
use crate::traffic::BRAKE;
use std::f32::consts::{PI, TAU};

fn moving(world: &World, a: usize) -> bool {
    matches!(
        world.agents.state[a],
        AgentState::Driving | AgentState::Walking
    )
}

/// Runs a busy town and returns, over every agent and tick, the farthest one moved beyond what
/// its speed allows (metres), the most a car turned (radians), and the share of ticks a car
/// braked harder than drivers choose to.
fn watch(world: &mut World, ticks: usize) -> (f32, f32, f32) {
    let dt = world.cfg.dt;
    let (mut jump, mut twist) = (0.0f32, 0.0f32);
    let (mut hard, mut all) = (0u32, 0u32);
    let mut last: Vec<Option<([f32; 3], f32)>> = Vec::new();
    for _ in 0..ticks {
        world.tick();
        let now: Vec<_> = (0..world.agents.len())
            .map(|a| moving(world, a).then(|| (world.pose(a as AgentId), world.agents.speed[a])))
            .collect();
        for (a, (was, is)) in last.iter().zip(&now).enumerate() {
            let (Some((p, v)), Some((q, w))) = (was, is) else {
                continue;
            };
            let moved = (q[0] - p[0]).hypot(q[1] - p[1]);
            // A new trip can start somewhere else within one tick.
            if moved > 30.0 {
                continue;
            }
            jump = jump.max(moved - v.max(*w) * dt);
            if world.agents.state[a] == AgentState::Driving {
                twist = twist.max(((q[2] - p[2] + PI).rem_euclid(TAU) - PI).abs());
            }
            all += 1;
            hard += u32::from((v - w) / dt > BRAKE * 1.2);
        }
        last = now;
    }
    (jump, twist, hard as f32 / all as f32)
}

#[test]
fn nothing_jumps_twists_or_slams_on_the_brakes() {
    let mut world = small_world(3);
    let (jump, twist, hard) = watch(&mut world, 3_000);
    assert!(jump < 1.0, "jumped {jump} m");
    assert!(twist < 0.5, "turned {twist} radians in a tick");
    assert!(hard < 0.002, "braked hard {hard} of the time");
}

/// How hard `agent` brakes at most on its way from `from` to `to`, m/s².
fn hardest(world: &mut World, agent: AgentId) -> f32 {
    let a = agent as usize;
    let mut hardest = 0.0f32;
    for _ in 0..400 {
        let before = world.agents.speed[a];
        world.tick();
        if world.agents.state[a] != AgentState::Driving {
            break;
        }
        hardest = hardest.max((before - world.agents.speed[a]) / world.cfg.dt);
    }
    hardest
}

#[test]
fn drivers_slow_down_before_a_slower_or_a_short_road() {
    for (length, class) in [(150.0, RoadClass::Street), (30.0, RoadClass::Main)] {
        // West to east along a main road onto the next; a street crosses the far end.
        let mut world = World::generate(Config::default(), 1, 1);
        let mut net = RoadNetwork::default();
        let far = 200.0 + length;
        let nodes = [
            (0.0, 0.0),
            (200.0, 0.0),
            (far, 0.0),
            (far, 100.0),
            (far, -100.0),
        ]
        .map(|(x, y)| net.add_node(x, y));
        net.add_road(nodes[0], nodes[1], RoadClass::Main);
        net.add_road(nodes[1], nodes[2], class);
        net.add_road(nodes[2], nodes[3], RoadClass::Street);
        net.add_road(nodes[2], nodes[4], RoadClass::Street);
        world.roads = net;
        world.sync_roads();
        world.traffic.ensure_lanes(world.roads.lane_count());
        let car = world.agents.push(nodes[0]);
        world.agents.path[car as usize] = vec![0, 2, 4];
        world.agents.dest[car as usize] = nodes[3];
        world.agents.state[car as usize] = AgentState::Entering;
        world.entering.push(car);
        world.tick();
        let hardest = hardest(&mut world, car);
        assert!(hardest < BRAKE * 1.2, "{length} m {class:?}: {hardest}");
    }
}

/// Cars between their stop line and the lane's end that hold no reservation.
fn unreserved(world: &World) -> usize {
    (0..world.agents.len())
        .filter(|&a| {
            let g = &world.agents;
            let l = g.lane[a] as usize;
            let next = g.path[a].get(g.path_idx[a] as usize + 1);
            g.state[a] == AgentState::Driving
                && g.cleared[a]
                && g.pos[a] > world.junctions.stop[l] + 0.1
                && next.is_some_and(|&next| {
                    let to = Track::new(next, g.next_track[a]);
                    !world
                        .junctions
                        .holds(g.track(a as AgentId), to, &world.roads)
                })
        })
        .count()
}

#[test]
fn every_car_in_a_junction_holds_its_reservation() {
    let mut world = small_world(1);
    let mut conflicts = 0;
    for _ in 0..3_000 {
        world.tick();
        conflicts += unreserved(&world);
    }
    assert_eq!(conflicts, 0);
}

/// Two main roads end to end, 200 m each, with a street between them.
fn main_street() -> World {
    let mut world = World::generate(Config::default(), 1, 1);
    let mut net = RoadNetwork::default();
    let nodes =
        [(0.0, 0.0), (200.0, 0.0), (400.0, 0.0), (200.0, 100.0)].map(|(x, y)| net.add_node(x, y));
    net.add_road(nodes[0], nodes[1], RoadClass::Main);
    net.add_road(nodes[1], nodes[2], RoadClass::Main);
    net.add_road(nodes[1], nodes[3], RoadClass::Street);
    world.roads = net;
    world.sync_roads();
    world.traffic.ensure_lanes(world.roads.lane_count());
    world
}

#[test]
fn a_car_changing_track_eases_over() {
    let mut world = main_street();
    let car = world.agents.push(0);
    let a = car as usize;
    world.agents.path[a] = vec![0, 2];
    world.agents.state[a] = AgentState::Driving;
    world.agents.cleared[a] = true;
    world.agents.next_track[a] = 1;
    world.settle_turn(car);
    let end = world.agents.way[a].end.min(200.0);
    let (mut last, mut steepest) = (None, 0.0f32);
    for step in 0..600 {
        let at = 170.0 + step as f32 * 0.1;
        world.agents.pos[a] = at;
        if at >= end {
            if world.agents.path_idx[a] == 0 {
                world.agents.path_idx[a] = 1;
                world.agents.lane[a] = 2;
                world.agents.on_track[a] = 1;
                world.settle_turn(car);
            }
            world.agents.pos[a] = at - end;
        }
        let [_, y, _] = world.pose(car);
        steepest = steepest.max(last.map_or(0.0, |was: f32| (y - was).abs() / 0.1));
        last = Some(y);
    }
    assert!((last.unwrap() + 1.5).abs() < 0.01, "ends at {last:?}");
    // Three metres over in thirty driven, twice as steep in the middle at most.
    assert!(
        (0.05..0.17).contains(&steepest),
        "{steepest} m over per metre"
    );
}

/// Twelve people walking `lane` 0 then 2, all exactly `pos` metres along it.
fn crowd(world: &mut World, pos: f32) -> Vec<[f32; 3]> {
    (0..12)
        .map(|_| {
            let agent = world.agents.push(0);
            let a = agent as usize;
            world.agents.path[a] = vec![0, 2];
            world.agents.walk_end[a] = 100.0;
            world.agents.state[a] = AgentState::Walking;
            world.agents.pos[a] = pos;
            world.settle_turn(agent);
            world.pose(agent)
        })
        .collect()
}

#[test]
fn people_at_one_kerb_stand_apart_on_the_sidewalk() {
    let mut world = main_street();
    let kerb = 200.0 - world.junctions.clear_of(&world.roads, 0);
    let people = crowd(&mut world, kerb);
    let mut close = 0;
    for (k, p) in people.iter().enumerate() {
        // Off the asphalt, short of the buildings, and not out on the crossing.
        assert!((6.2..7.8).contains(&-p[1]), "{p:?}");
        assert!((kerb - 5.0..kerb + 0.8).contains(&p[0]), "{p:?}");
        close += people[k + 1..]
            .iter()
            .filter(|q| (p[0] - q[0]).hypot(p[1] - q[1]) < 0.35)
            .count();
    }
    assert!(close <= 6, "{close} of 66 pairs stand in each other");
}

#[test]
fn someone_on_foot_moves_smoothly_over_a_crossing() {
    let mut world = main_street();
    crowd(&mut world, 150.0);
    for agent in 0..12u32 {
        let a = agent as usize;
        let mut last = world.pose(agent);
        for _ in 0..1_300 {
            world.agents.pos[a] += 0.1;
            if world.agents.path_idx[a] == 0 && world.agents.pos[a] >= 200.0 {
                world.agents.path_idx[a] = 1;
                world.agents.lane[a] = 2;
                world.agents.pos[a] -= 200.0;
                world.settle_turn(agent);
            }
            let now = world.pose(agent);
            let moved = now[0] - last[0];
            assert!((0.05..0.2).contains(&moved), "{moved} m at {now:?}");
            last = now;
        }
    }
}

#[test]
fn riders_spread_out_and_never_dart_through_a_junction() {
    let mut world = cycling::town(RoadClass::Main, 3);
    let mut last: Vec<Option<[f32; 3]>> = Vec::new();
    let mut seen = 0;
    for _ in 0..30_000 {
        world.tick();
        last.resize(world.agents.len(), None);
        for (a, was) in last.iter_mut().enumerate() {
            let rides = world.agents.state[a] == AgentState::Walking
                && (world.agents.citizen[a]).is_some_and(|c| world.citizens.bike_out[c as usize]);
            let now = rides.then(|| world.pose(a as AgentId));
            if let (Some(p), Some(q)) = (*was, now) {
                let moved = (q[0] - p[0]).hypot(q[1] - p[1]);
                // At most 5.4 m/s, and catching up; a new trip starts farther off.
                assert!(
                    !(1.7..30.0).contains(&moved),
                    "{moved} m in a tick at {q:?}"
                );
                seen += 1;
            }
            *was = now;
        }
    }
    assert!(seen > 1_000, "{seen}");
}

/// A car that turned left off a street is taken to have come from its innermost track, also once
/// that street has more tracks than when the city was loaded.
#[test]
fn a_loaded_car_came_from_the_innermost_track_of_a_road_widened_since() {
    let mut w = small_world(5);
    w.spawn_agents(400);
    let turned_left = |w: &World| {
        (0..w.agents.len()).find_map(|a| {
            let (path, k) = (&w.agents.path[a], w.agents.path_idx[a] as usize);
            let last = *path.get(k.checked_sub(1)?)?;
            let new = w.agents.state[a] == AgentState::Driving && w.agents.pos[a] < 6.0;
            let left = w.junctions.turn(last, path[k]) == crate::junction::Turn::Left;
            (new && left && last / 2 != path[k] / 2 && w.roads.tracks(last) == 1)
                .then_some((a, last))
        })
    };
    let mut found = None;
    for _ in 0..5_000 {
        w.tick();
        found = turned_left(&w);
        if found.is_some() {
            break;
        }
    }
    let (a, last) = found.expect("a car turns left off a street");
    let mut w = World::load(&w.save().unwrap()).unwrap();
    let (x, y) = w
        .roads
        .lane_point(last, w.roads.lane_len[last as usize] / 2.0, 0.0);
    let class = RoadClass::Main;
    assert!(w.apply(Command::SetRoadClass { x, y, class }));
    assert_eq!(w.roads.tracks(last), 2);
    let from = Track::within(&w.roads, last, w.agents.came_track[a]);
    assert_eq!(from.index, 1);
}
