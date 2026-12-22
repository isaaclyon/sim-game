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
