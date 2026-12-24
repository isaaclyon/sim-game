//! A busy crossing where people and cars keep coming: each gets their turn (ADR 0026).
use super::*;
use crate::agents::AgentState;

/// Arm `k` leaves the centre on lane `2k` and arrives on `2k + 1`; east, north, west, south.
fn crossing(class: RoadClass) -> World {
    let mut net = RoadNetwork::default();
    let centre = net.add_node(0.0, 0.0);
    for (x, y) in [(120.0, 0.0), (0.0, 120.0), (-120.0, 0.0), (0.0, -120.0)] {
        let end = net.add_node(x, y);
        assert!(net.add_road(centre, end, class));
    }
    let mut w = World::new(Config::default(), net, Rng::new(1));
    // Whoever finishes a trip is done.
    (w.cfg.dwell_min_s, w.cfg.dwell_max_s) = (1e6, 1e6);
    w
}

pub(super) fn on_foot(w: &mut World, from: u32, to: u32) {
    let c = (w.citizens).push(0, 0, 0, false, &mut Rng::new(w.agents.len() as u64));
    // No household: only the walk itself runs.
    w.citizens.active[c as usize] = false;
    let agent = w.agents.push(1 + from);
    let a = agent as usize;
    w.agents.citizen[a] = Some(c);
    w.citizens.agent[c as usize] = Some(agent);
    w.agents.lane[a] = 2 * from + 1;
    w.agents.path[a] = vec![2 * from + 1, 2 * to];
    w.agents.walk_end[a] = f32::INFINITY;
    w.agents.pos[a] = 95.0;
    w.agents.state[a] = AgentState::Walking;
    w.walking.push(agent);
    w.settle_turn(agent);
}

fn by_car(w: &mut World, from: u32, to: u32) {
    let agent = w.agents.push(1 + from);
    let a = agent as usize;
    w.agents.dest[a] = 1 + to;
    w.agents.path[a] = vec![2 * from + 1, 2 * to];
    w.agents.state[a] = AgentState::Entering;
    w.entering.push(agent);
}

/// Half an hour with somebody going each way about every `walk_s` on foot and `car_s` by car:
/// trips by car, cars given up as stuck, and the longest a car and a person stood, seconds.
fn half_an_hour(class: RoadClass, walk_s: f32, car_s: f32) -> (u64, u64, f32, f32) {
    let mut w = crossing(class);
    let mut rng = Rng::new(2);
    let mut stood = Vec::new();
    let (mut car, mut person) = (0, 0);
    for _ in 0..18_000 {
        for (from, to) in (0..16).map(|k| (k / 4, k % 4)).filter(|(a, b)| a != b) {
            if rng.range(0.0, walk_s) < w.cfg.dt {
                on_foot(&mut w, from, to);
            }
            if rng.range(0.0, car_s) < w.cfg.dt {
                by_car(&mut w, from, to);
            }
        }
        w.tick();
        let agents = &mut w.agents;
        w.walking.retain(|&a| {
            let a = a as usize;
            let gone = agents.path_idx[a] == 1 && agents.pos[a] > 30.0;
            if gone {
                agents.state[a] = AgentState::Dormant;
            }
            !gone
        });
        stood.resize(w.agents.len(), 0);
        for (a, stood) in stood.iter_mut().enumerate() {
            let longest = match w.agents.state[a] {
                AgentState::Driving => &mut car,
                AgentState::Walking => &mut person,
                _ => continue,
            };
            *stood = if w.agents.speed[a] < 0.05 {
                *stood + 1
            } else {
                0
            };
            *longest = (*longest).max(*stood);
        }
    }
    let s = w.stats();
    let secs = |ticks: u32| ticks as f32 * w.cfg.dt;
    (
        s.trips_completed,
        s.despawned_stuck,
        secs(car),
        secs(person),
    )
}

#[test]
fn a_crowd_and_the_cars_both_get_across_without_a_light() {
    let (trips, stuck, car, person) = half_an_hour(RoadClass::Street, 25.0, 60.0);
    // When only people could insist, 1 car in 6 was given up as stuck.
    assert_eq!(stuck, 0);
    assert!(trips > 300, "{trips}");
    assert!(car < 60.0 && person < 60.0, "{car} {person}");
}

#[test]
fn a_crowd_and_turning_cars_share_a_green() {
    let (trips, stuck, car, person) = half_an_hour(RoadClass::Main, 15.0, 60.0);
    assert_eq!(stuck, 0);
    assert!(trips > 330, "{trips}");
    assert!(car < 90.0 && person < 90.0, "{car} {person}");
}
