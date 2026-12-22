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
                    let to = Track {
                        lane: next,
                        inner: g.next_inner[a],
                    };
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
