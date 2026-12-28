//! Main roads with two tracks each way (ADR 0064).
use super::*;
use crate::agents::AgentState;

// Lanes: arm k (east, north, west, south) enters on 2k + 1 and leaves on 2k. East and west are
// main roads, north and south streets.
const IN_E: LaneId = 1;
const IN_N: LaneId = 3;
const IN_W: LaneId = 5;
const IN_S: LaneId = 7;
const OUT_E: LaneId = 0;
const OUT_N: LaneId = 2;
const OUT_W: LaneId = 4;
const OUT_S: LaneId = 6;

/// `count` cars ready to pull out onto `from` and drive on to `to`.
fn waiting_to_enter(world: &mut World, from: LaneId, to: LaneId, count: u32) -> Vec<AgentId> {
    (0..count)
        .map(|_| {
            let agent = world.agents.push(world.roads.lane_from[from as usize]);
            let a = agent as usize;
            world.agents.dest[a] = world.roads.lane_to[to as usize];
            world.agents.path[a] = vec![from, to];
            world.agents.state[a] = AgentState::Entering;
            world.entering.push(agent);
            agent
        })
        .collect()
}

fn run(world: &mut World, seconds: f32) {
    for _ in 0..(seconds / world.cfg.dt) as u32 {
        world.tick();
    }
}

/// `crossroads` where cars that finish a trip stay parked.
fn quiet_crossroads() -> World {
    let mut world = crossroads(RoadClass::Main);
    (world.cfg.dwell_min_s, world.cfg.dwell_max_s) = (1e6, 1e6);
    world
}

fn finished(world: &World, cars: &[AgentId]) -> usize {
    cars.iter()
        .filter(|&&a| world.agents.state[a as usize] == AgentState::Parked)
        .count()
}

#[test]
fn a_busy_main_road_carries_far_more_than_one_lane_did() {
    let mut world = quiet_crossroads();
    let mut main = waiting_to_enter(&mut world, IN_E, OUT_W, 300);
    main.extend(waiting_to_enter(&mut world, IN_W, OUT_E, 300));
    waiting_to_enter(&mut world, IN_N, OUT_S, 60);
    waiting_to_enter(&mut world, IN_S, OUT_N, 60);
    run(&mut world, 300.0);
    // With every car kept to the outer track, 180 of these got through (ADR 0065).
    let done = finished(&world, &main);
    assert!(done as f32 >= 1.7 * 180.0, "{done}");
}

#[test]
fn cars_take_the_track_their_next_turn_needs() {
    let mut world = quiet_crossroads();
    let left = waiting_to_enter(&mut world, IN_E, OUT_S, 3);
    let right = waiting_to_enter(&mut world, IN_E, OUT_N, 3);
    let straight = waiting_to_enter(&mut world, IN_E, OUT_W, 8);
    let mut sides = [0; 2];
    for _ in 0..(60.0 / world.cfg.dt) as u32 {
        world.tick();
        for (cars, index) in [(&left, 1), (&right, 0)] {
            for &a in cars {
                let i = a as usize;
                if world.agents.state[i] == AgentState::Driving && world.agents.lane[i] == IN_E {
                    assert_eq!(world.agents.on_track[i], index);
                }
            }
        }
        for track in Track::of(&world.roads, IN_E) {
            let queue = world.traffic.queue(track);
            sides[track.index as usize] += queue.iter().filter(|a| straight.contains(a)).count();
        }
    }
    assert!(sides[0] > 0 && sides[1] > 0, "straight on uses both");
    for cars in [&left, &right, &straight] {
        assert_eq!(finished(&world, cars), cars.len());
    }
}

#[test]
fn a_car_going_straight_on_keeps_clear_of_waiting_left_turners() {
    let mut world = quiet_crossroads();
    // One on the left lane and two on the right: by the count alone it would take the left.
    let aim = (world.junctions).aim(&world.roads, None, IN_E, &[OUT_W], false, None);
    for (from, index, to) in [(IN_E, 1, OUT_S), (IN_E, 0, OUT_W), (IN_E, 0, OUT_W)] {
        let agent = wait_at_line(&mut world, from, to, 0);
        if index == 1 {
            world.traffic.remove(agent, &world.agents);
            (world.traffic).enter(Track::new(from, 1), 90.0, agent, &mut world.agents);
        }
    }
    let want = (world.junctions).wanted_track(
        &world.roads,
        &world.traffic,
        &world.agents,
        IN_E,
        &aim,
        None,
    );
    assert_eq!(want.index, 0);
}

#[test]
fn a_waiting_left_turner_does_not_hold_up_cars_going_straight_on() {
    let mut world = quiet_crossroads();
    let oncoming = waiting_to_enter(&mut world, IN_W, OUT_E, 40);
    run(&mut world, 8.0);
    let left = waiting_to_enter(&mut world, IN_E, OUT_S, 1);
    run(&mut world, 3.0);
    let straight = waiting_to_enter(&mut world, IN_E, OUT_W, 1);
    while finished(&world, &straight) == 0 {
        assert!(finished(&world, &oncoming) < 40);
        world.tick();
    }
    assert_eq!(finished(&world, &left), 0, "still waiting for a gap");
}

#[test]
fn making_a_main_road_a_street_merges_its_tracks() {
    let mut world = quiet_crossroads();
    let mut cars = waiting_to_enter(&mut world, IN_E, OUT_W, 20);
    cars.extend(waiting_to_enter(&mut world, IN_E, OUT_S, 5));
    run(&mut world, 12.0);
    let inner = Track::new(IN_E, 1);
    assert!(!world.traffic.queue(inner).is_empty());
    let on_lane = world.traffic.cars(IN_E).count();
    assert!(world.apply(Command::SetRoadClass {
        x: 50.0,
        y: 0.0,
        class: RoadClass::Street
    }));
    assert!(world.traffic.queue(inner).is_empty());
    assert_eq!(world.traffic.queue(Track::kerb(IN_E)).len(), on_lane);
    assert!(World::load(&world.save().unwrap()).is_ok());
    run(&mut world, 180.0);
    assert_eq!(finished(&world, &cars), cars.len(), "nobody is lost");
    assert_eq!(world.stats().despawned_stuck, 0);
}

#[test]
fn saves_keep_cars_on_their_tracks_and_carry_on_the_same() {
    let mut world = quiet_crossroads();
    for (from, to) in [(IN_E, OUT_W), (IN_W, OUT_N), (IN_W, OUT_E), (IN_N, OUT_W)] {
        waiting_to_enter(&mut world, from, to, 30);
    }
    let mut crossing_saved = false;
    for _ in 0..20 {
        run(&mut world, 2.3);
        crossing_saved |= !world.junctions.inner_crossings().is_empty();
        let bytes = world.save().unwrap();
        let mut copy = World::load(&bytes).unwrap();
        assert_eq!(copy.save().unwrap(), bytes);
        assert_eq!(copy.state_hash(), world.state_hash());
        run(&mut copy, 2.3);
        run(&mut world, 2.3);
        assert_eq!(copy.state_hash(), world.state_hash());
    }
    assert!(crossing_saved);
    // An inner track a road does not have is refused.
    let mut world = crossroads(RoadClass::Street);
    let car = wait_at_line(&mut world, IN_E, OUT_W, 0);
    world.traffic.remove(car, &world.agents);
    world
        .traffic
        .enter(Track::new(IN_E, 1), 0.0, car, &mut world.agents);
    assert!(World::load(&world.save().unwrap()).is_err());
}

#[test]
fn cars_turn_every_way_from_the_one_lane_they_have_beside_a_bus_lane() {
    let mut world = crossroads(RoadClass::BusLanes);
    (world.cfg.dwell_min_s, world.cfg.dwell_max_s) = (1e6, 1e6);
    let mut cars = Vec::new();
    for to in [OUT_N, OUT_W, OUT_S] {
        cars.extend(waiting_to_enter(&mut world, IN_E, to, 6));
    }
    cars.extend(waiting_to_enter(&mut world, IN_N, OUT_W, 6));
    for _ in 0..(180.0 / world.cfg.dt) as u32 {
        world.tick();
        for lane in [IN_E, IN_W, OUT_E, OUT_W] {
            assert!(world.traffic.queue(Track::kerb(lane)).is_empty());
        }
    }
    assert_eq!(finished(&world, &cars), cars.len());
    assert_eq!(world.stats().despawned_stuck, 0);
}

/// A main road from the east that gets bus lanes west of the crossing: both its lanes flow into
/// one, turn about. The one that keeps its track used to go first every time.
#[test]
fn both_lanes_of_a_main_road_take_turns_into_the_one_beside_a_bus_lane() {
    let mut world = quiet_crossroads();
    let class = RoadClass::BusLanes;
    let (x, y) = world.roads.lane_point(OUT_W, 50.0, 0.0);
    assert!(world.apply(Command::SetRoadClass { x, y, class }));
    let cars = waiting_to_enter(&mut world, IN_E, OUT_W, 80);
    let (mut from, mut on) = ([0i32; 2], vec![None; cars.len()]);
    for _ in 0..(150.0 / world.cfg.dt) as u32 {
        world.tick();
        for (k, &a) in cars.iter().enumerate() {
            let i = a as usize;
            if world.agents.state[i] != AgentState::Driving {
                continue;
            }
            if world.agents.lane[i] == IN_E {
                on[k] = Some(world.agents.on_track[i]);
            } else if let Some(index) = on[k].take() {
                from[usize::from(index)] += 1;
            }
        }
    }
    assert!(from[0] > 10 && (from[0] - from[1]).abs() < 8, "{from:?}");
}
