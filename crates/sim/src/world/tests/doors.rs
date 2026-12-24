//! Side lanes, where cars stop at the door (ADR 0093).
use super::*;
use crate::agents::AgentState;
use crate::junction::Turn;
use crate::road::Layout;

fn boulevard(w: &mut World) -> RoadClass {
    let (name, layout) = Layout::ready()[2].clone();
    assert_eq!(name, "Boulevard, side lanes");
    assert!(w.apply(Command::DefineRoad { layout }));
    w.class_of(crate::road::CUSTOM_CODE).unwrap()
}

#[derive(Default, Debug)]
struct Seen {
    at_door: usize,
    elsewhere: usize,
    off_at_door: usize,
    off_elsewhere: usize,
    longest_wait: u32,
}

/// Follows everyone in a car who is bound for a door on a side lane, or leaves from one.
fn follow(w: &mut World, ticks: u32) -> Seen {
    let mut seen = Seen::default();
    let mut was: Vec<(AgentState, Option<u32>, u32)> = Vec::new();
    for _ in 0..ticks {
        w.tick();
        was.resize(w.agents.len(), (AgentState::Dormant, None, 0));
        for (a, was) in was.iter_mut().enumerate() {
            let state = w.agents.state[a];
            let Some(c) = w.agents.citizen[a] else {
                continue;
            };
            let bound = w.citizens.destination[c as usize];
            let (old, to, waited) = *was;
            if state == AgentState::Entering {
                *was = (state, bound, waited + 1);
                seen.longest_wait = seen.longest_wait.max(waited);
                continue;
            }
            if old != AgentState::Driving
                && state == AgentState::Driving
                && let Some((lane, at)) = w.side_door(w.citizens.location[c as usize])
            {
                let here = w.agents.lane[a] == lane && (w.agents.pos[a] - at).abs() < 15.0;
                *(if here {
                    &mut seen.off_at_door
                } else {
                    &mut seen.off_elsewhere
                }) += 1;
            }
            if old == AgentState::Driving
                && state == AgentState::Dormant
                && let Some((lane, at)) = to.and_then(|b| w.side_door(b))
            {
                let here = w.agents.lane[a] == lane
                    && w.agents.on_track[a] == 0
                    && (w.agents.pos[a] - at).abs() < 0.1;
                *(if here {
                    &mut seen.at_door
                } else {
                    &mut seen.elsewhere
                }) += 1;
            }
            *was = (state, bound, 0);
        }
    }
    seen
}

fn boulevards() -> World {
    let mut w = cycling::town_of(1, boulevard);
    w.bikeless = true;
    w.apply(Command::SpawnAgents { count: 400 });
    w
}

#[test]
fn a_town_of_boulevards_stops_at_the_door() {
    let mut w = boulevards();
    let seen = follow(&mut w, 144_000);
    assert!(seen.at_door > 500 && seen.elsewhere == 0, "{seen:?}");
    // The rest wanted to turn left or round where there was no other way.
    assert!(seen.off_at_door > 9 * seen.off_elsewhere, "{seen:?}");
    assert!(seen.longest_wait < 300, "{seen:?}");
    assert_eq!(w.totals.despawned_stuck, 0);
}

/// Runs until a car stands at its door.
fn until_dropping(w: &mut World) -> u32 {
    for _ in 0..144_000 {
        w.tick();
        let stands = |&&a: &&u32| w.agents.pos[a as usize] >= w.agents.halt[a as usize] - 0.1;
        if let Some(&a) = w.dropping.iter().find(stands) {
            return a;
        }
    }
    panic!("nobody stopped at a door");
}

#[test]
fn a_town_saved_with_a_car_at_the_door_goes_on_the_same() {
    let mut w = boulevards();
    run_for(&mut w, 20_000);
    until_dropping(&mut w);
    let mut back = World::load(&w.save().unwrap()).unwrap();
    assert_eq!(back.dropping, w.dropping);
    for _ in 0..3_000 {
        w.tick();
        back.tick();
    }
    assert_eq!(back.state_hash(), w.state_hash());
}

/// Side lanes taken away and given back under cars bound for a door, one of them standing at it.
#[test]
fn roads_change_under_cars_at_the_door() {
    let mut w = boulevards();
    let class = w.class_of(crate::road::CUSTOM_CODE).unwrap();
    run_for(&mut w, 20_000);
    let wide: Vec<u32> = (w.roads.active_roads())
        .filter(|r| w.roads.has_side_lane(2 * r))
        .collect();
    for class in [RoadClass::Main, class, RoadClass::Street, class] {
        if w.roads.has_side_lane(2 * wide[0]) {
            until_dropping(&mut w);
        }
        for &road in &wide {
            let half = w.roads.lane_len[2 * road as usize] / 2.0;
            let (x, y) = w.roads.lane_point(2 * road, half, 0.0);
            assert!(w.apply(Command::SetRoadClass { x, y, class }));
        }
        run_for(&mut w, 3_000);
        assert!(w.roads.has_side_lane(2 * wide[0]) || w.dropping.is_empty());
    }
    assert!(w.totals.despawned_stuck < 5, "{}", w.totals.despawned_stuck);
}

fn run_for(w: &mut World, ticks: u32) {
    for _ in 0..ticks {
        w.tick();
    }
}

/// Metres a second that cars going straight on make along a road with shops, short of the lights, in
/// the lanes they drive through by.
fn pace_past_shops(class: impl FnOnce(&mut World) -> RoadClass) -> f32 {
    const STRETCH: f32 = 80.0;
    let mut w = World::new(
        Config {
            ignore_demand: true,
            ..Config::default()
        },
        RoadNetwork::generate_lattice(5, 3, 140.0),
        Rng::new(2),
    );
    w.treasury.balance = 1_000_000_000;
    w.bikeless = true;
    w.sync_roads();
    let class = class(&mut w);
    let (homes, shops) = (Zone::ResidentialHigh, Zone::CommercialLow);
    for (x, zone) in [
        (70.0, homes),
        (210.0, shops),
        (350.0, shops),
        (490.0, homes),
    ] {
        assert!(w.apply(Command::SetRoadClass { x, y: 140.0, class }));
        for y in [70.0, 210.0] {
            assert!(w.apply(Command::FillBlock { x, y, zone }));
        }
    }
    run_for(&mut w, 40_000);
    w.apply(Command::SpawnAgents { count: 400 });
    run_for(&mut w, 2_000);
    let (mut metres, mut seconds) = (0.0, 0.0);
    for _ in 0..20_000 {
        w.tick();
        for lane in 0..w.roads.lane_count() as LaneId {
            let (x, y) = w.roads.lane_point(lane, 50.0, 0.0);
            if (y - 140.0).abs() > 1.0 || !(140.0..420.0).contains(&x) {
                continue;
            }
            for a in w.traffic.sharing(&w.roads, lane, false).map(|a| a as usize) {
                let (path, k) = (&w.agents.path[a], w.agents.path_idx[a] as usize);
                let on = |&next: &LaneId| w.junctions.turn(lane, next) == Turn::Straight;
                if k > 0 && w.agents.pos[a] < STRETCH && path.get(k + 1).is_some_and(on) {
                    metres += w.agents.speed[a] * w.cfg.dt;
                    seconds += w.cfg.dt;
                }
            }
        }
    }
    metres / seconds
}

/// A boulevard against the same lanes and width without side lanes, and against a main road.
#[test]
fn cars_that_stop_at_shops_hold_up_nobody_in_the_main_lanes() {
    let without = pace_past_shops(|w| {
        let flat: [[u8; 3]; 9] = [
            [6, 0, 30],
            [4, 0, 30],
            [0, 1, 32],
            [0, 1, 32],
            [4, 0, 24],
            [0, 0, 32],
            [0, 0, 32],
            [4, 0, 30],
            [6, 0, 30],
        ];
        let layout = Layout::from_flat(true, flat.as_flattened()).unwrap();
        assert!(w.apply(Command::DefineRoad { layout }));
        w.class_of(crate::road::CUSTOM_CODE).unwrap()
    });
    let (with, main) = (
        pace_past_shops(boulevard),
        pace_past_shops(|_| RoadClass::Main),
    );
    // On a main road drivers stop at the lights and not at the door, so it is no slower for its shops: the
    // boulevard only has to keep up with it.
    assert!(
        with > 1.1 * without && with > main,
        "{with} m/s against {without} and {main}"
    );
}
