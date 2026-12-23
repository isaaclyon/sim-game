//! Bikes and streets with bike lanes (ADR 0070).
use super::*;
use crate::agents::AgentState;
use crate::citizen::CitizenId;
use crate::zone::Zone;

/// Homes along one side of a town of `class` roads and work along the other, 720 m away.
pub(super) fn town(class: RoadClass, seed: u64) -> World {
    town_of(seed, |_| class)
}

/// The same of a class `pick` may have to make first.
pub(super) fn town_of(seed: u64, pick: impl FnOnce(&mut World) -> RoadClass) -> World {
    town_on(RoadNetwork::generate_lattice(8, 4, 120.0), seed, pick)
}

/// The same on other roads round the same blocks.
pub(super) fn town_on(
    net: RoadNetwork,
    seed: u64,
    pick: impl FnOnce(&mut World) -> RoadClass,
) -> World {
    let mut w = World::new(
        Config {
            ignore_demand: true,
            seed,
            ..Config::default()
        },
        net,
        Rng::new(seed),
    );
    w.treasury.balance = 10_000_000;
    w.sync_roads();
    let class = pick(&mut w);
    if class != RoadClass::Street {
        for k in 0..32 {
            for (x, y) in [
                (60.0 + (k % 8) as f32 * 120.0, (k / 8) as f32 * 120.0),
                ((k % 8) as f32 * 120.0, 60.0 + (k / 8) as f32 * 120.0),
            ] {
                w.apply(Command::SetRoadClass { x, y, class });
            }
        }
    }
    for y in [60.0, 180.0, 300.0] {
        for (x, zone) in [
            (60.0, Zone::ResidentialLow),
            (180.0, Zone::ResidentialLow),
            (660.0, Zone::CommercialLow),
            (780.0, Zone::IndustrialLow),
        ] {
            assert!(w.apply(Command::FillBlock { x, y, zone }));
        }
    }
    w
}

fn run(w: &mut World, ticks: u32) {
    for _ in 0..ticks {
        w.tick();
    }
}

/// Trips to work by bike and by car over `ticks`.
fn commutes(w: &mut World, ticks: u32) -> (u32, u32) {
    let mut under_way = vec![false; 10_000];
    let (mut bikes, mut cars) = (0, 0);
    for _ in 0..ticks {
        w.tick();
        for (c, under_way) in under_way.iter_mut().enumerate() {
            if c >= w.citizens.active.len() {
                break;
            }
            let going = w.citizens.destination[c].is_some()
                && w.citizens.activity[c] == crate::citizen::Activity::Work;
            if going && !*under_way {
                bikes += u32::from(w.citizens.bike_out[c]);
                cars += u32::from(w.citizens.car_out[c]);
            }
            *under_way = going;
        }
    }
    (bikes, cars)
}

#[test]
fn bike_lanes_get_people_out_of_their_cars() {
    let day = 86_400 / crate::clock::CLOCK_SECONDS_PER_SIM_SECOND as u32 * 10;
    let share = |class| {
        let mut w = town(class, 3);
        run(&mut w, day);
        let (bikes, cars) = commutes(&mut w, day);
        assert!(bikes + cars > 60, "{bikes} {cars}");
        bikes as f32 / (bikes + cars) as f32
    };
    let (main, street, lanes) = (
        share(RoadClass::Main),
        share(RoadClass::Street),
        share(RoadClass::BikeLanes),
    );
    assert!(
        main < street && street + 0.1 < lanes,
        "{main} {street} {lanes}"
    );
    assert!(lanes > 0.3 && lanes < 0.7, "{lanes}");
}

/// Runs `w` until someone rides, and answers who and their agent.
fn rider(w: &mut World) -> (CitizenId, usize) {
    for _ in 0..60_000 {
        w.tick();
        for c in 0..w.citizens.active.len() {
            let Some(a) = w.citizens.agent[c] else {
                continue;
            };
            if w.citizens.bike_out[c] && w.agents.state[a as usize] == AgentState::Walking {
                return (c as CitizenId, a as usize);
            }
        }
    }
    panic!("nobody rides");
}

#[test]
fn riders_keep_to_the_bike_lane_faster_than_walkers_and_slower_than_cars() {
    let mut w = town(RoadClass::BikeLanes, 3);
    let (c, a) = rider(&mut w);
    let info = w.citizen_info(c).unwrap();
    assert!(info.cycling && !info.on_foot && !info.driving);
    let mut out = Vec::new();
    w.write_agent_snapshot(&mut out);
    assert_eq!(out[a * SNAPSHOT_STRIDE + 4], 5.0);
    let mut far = 0.0f32;
    for _ in 0..200 {
        let before = w.agents.pos[a];
        let lane = w.agents.lane[a];
        w.tick();
        if w.agents.state[a] != AgentState::Walking {
            break;
        }
        if w.agents.lane[a] == lane {
            far = far.max(w.agents.pos[a] - before);
            let [x, y, _] = w.pose(a as u32);
            let (len, pos) = (w.roads.lane_len[lane as usize], w.agents.pos[a]);
            if pos > 15.0 && pos < len - 15.0 {
                let (cx, cy) = w.roads.lane_point(lane, pos, 0.0);
                let side = (x - cx).hypot(y - cy);
                assert!((2.7..4.0).contains(&side), "{side} from the middle");
            }
        }
    }
    let speed = far / w.cfg.dt;
    assert!((3.9..5.4).contains(&speed), "{speed} m/s");
}

#[test]
fn a_bike_comes_home_with_its_rider_and_survives_a_save() {
    let mut w = town(RoadClass::Street, 5);
    let (c, _) = rider(&mut w);
    let mut copy = World::load(&w.save().unwrap()).unwrap();
    assert!(copy.citizens.bike_out[c as usize]);
    assert_eq!(copy.state_hash(), w.state_hash());
    let mut back = false;
    for _ in 0..40_000 {
        w.tick();
        copy.tick();
        for i in 0..w.citizens.active.len() {
            assert!(!(w.citizens.bike_out[i] && w.citizens.car_out[i]));
            assert!(!w.citizens.bike_out[i] || w.transit.ride(i as u32).is_none());
        }
        if !w.citizens.bike_out[c as usize] {
            assert_eq!(w.citizens.location[c as usize], w.home_building(c));
            back = true;
            break;
        }
    }
    assert!(back);
    assert_eq!(copy.state_hash(), w.state_hash());

    // Nobody is out with both.
    w.citizens.bike_out.fill(false);
    w.citizens.car_out.fill(true);
    w.citizens.bike_out[0] = true;
    assert!(
        World::load(&w.save().unwrap()).is_err(),
        "by bike and by car"
    );
}

#[test]
fn nobody_rides_through_a_red_light() {
    let mut w = town(RoadClass::Main, 3);
    let mut waited = 0;
    for _ in 0..40_000 {
        let before: Vec<_> = (0..w.agents.pos.len())
            .map(|a| (w.agents.lane[a], w.agents.pos[a], w.agents.path_idx[a]))
            .collect();
        w.tick();
        for (a, &(lane, pos, at)) in before.iter().enumerate() {
            let rides = w.agents.citizen[a].is_some_and(|c| w.citizens.bike_out[c as usize]);
            if !rides
                || w.agents.state[a] != AgentState::Walking
                || w.agents.path_idx[a] != at
                || w.agents.lane[a] != lane
                || at as usize + 1 >= w.agents.path[a].len()
                || {
                    let next = w.agents.path[a][at as usize + 1];
                    let lights = w.junctions.crossings(&w.roads, lane, next);
                    let node = w.roads.lane_to[lane as usize];
                    w.junctions.walk_allowed(node, lights.first)
                }
            {
                continue;
            }
            let line = w.junctions.kerb(&w.roads, lane);
            let now = w.agents.pos[a];
            assert!(
                !(pos < line && now > line),
                "agent {a}: {pos} to {now} past {line}"
            );
            waited += u32::from(pos == now);
        }
    }
    assert!(waited > 100, "{waited}");
}

#[test]
fn drivers_who_ride_keep_to_their_limit_door_to_door() {
    let mut w = town(RoadClass::Street, 3);
    let mut seen = 0;
    let mut riding = vec![false; 10_000];
    for _ in 0..60_000 {
        w.tick();
        for (c, was) in riding.iter_mut().enumerate().take(w.citizens.active.len()) {
            let rides = w.citizens.bike_out[c];
            if rides && !*was && w.citizens.owns_car[c] {
                let i = c as CitizenId;
                let (from, to) = (w.citizens.location[c], w.citizens.destination[c].unwrap());
                let (a, b) = (w.door(from).unwrap(), w.door(to).unwrap());
                let mut path = Vec::new();
                let (start, end) = w.find_way(a, b, Some(f32::INFINITY), &mut path).unwrap();
                let felt = w.felt_length(&path, start, end);
                assert!(felt <= w.ride_limit(i) + 0.1, "{felt} {}", w.ride_limit(i));
                assert!(felt + 0.1 >= 2.0 * w.front_distance(from, to), "{felt}");
                seen += 1;
            }
            *was = rides;
        }
    }
    assert!(seen > 20, "{seen}");
}

#[test]
fn someone_out_by_bike_shops_within_a_ride_even_beside_a_bus() {
    let mut w = town(RoadClass::Street, 3);
    for x in [60.0, 180.0, 660.0, 780.0] {
        assert!(w.apply(Command::PlaceStop {
            line: 0,
            x,
            y: 115.0
        }));
    }
    run(&mut w, 30_000);
    // Someone who can neither walk nor ride to a shop, on the bus line.
    let far = (0..w.citizens.active.len() as u32).find(|&o| {
        let i = o as usize;
        w.citizens.active[i] && w.ride_limit(o) == 0.0 && !w.citizens.child[i]
    });
    let far = far.expect("someone never rides") as usize;
    let home = w.home_building(far as u32);
    let neighbour = (0..w.buildings.active.len() as u32).find(|&b| {
        b != home
            && w.buildings.zone[b as usize] == Zone::ResidentialLow
            && w.building_front(b).0 < 130.0
            && !w.stops_near(b).is_empty()
    });
    w.citizens.location[far] = neighbour.unwrap();
    w.citizens.car_out[far] = false;
    w.citizens.owns_car[far] = false;
    w.citizens.walk_limit[far] = 1.0;
    w.citizens.bike_out[far] = true;
    for _ in 0..20 {
        assert_eq!(
            w.choose_destination(far as u32, outings::Want::SHOPPING),
            None
        );
    }
    w.citizens.bike_out[far] = false;
    assert!(
        w.choose_destination(far as u32, outings::Want::SHOPPING)
            .is_some(),
        "by bus"
    );
}

#[test]
fn saves_with_a_child_on_a_bike_are_refused() {
    let mut w = town(RoadClass::Street, 5);
    run(&mut w, 20_000);
    w.citizens.bike_out.fill(false);
    let child = (0..w.citizens.active.len())
        .find(|&c| w.citizens.child[c] && !w.citizens.car_out[c])
        .unwrap();
    assert!(World::load(&w.save().unwrap()).is_ok());
    w.citizens.bike_out[child] = true;
    assert!(World::load(&w.save().unwrap()).is_err());
    // A column cut short is refused too, without a panic.
    w.citizens.child.truncate(child);
    assert!(World::load(&w.save().unwrap()).is_err());
}

#[test]
fn a_ride_cancelled_at_the_door_puts_the_bike_away() {
    let mut w = town(RoadClass::Street, 5);
    let c = loop {
        let c = rider(&mut w).0;
        if w.citizens.location[c as usize] == w.home_building(c) {
            break c as usize;
        }
    };
    let to = w.citizens.destination[c].unwrap();
    w.buildings.active[to as usize] = false;
    w.reconcile_residents();
    assert_eq!(w.citizens.destination[c], None);
    assert!(!w.citizens.bike_out[c]);
}

#[test]
fn the_search_reaches_the_corner_a_door_belongs_to_on_a_lopsided_bend() {
    let mut w = World::empty(Config::default(), 10, 10);
    w.treasury.balance = 10_000_000;
    assert!(w.apply(Command::BuildCurve {
        ax: 0.0,
        ay: 0.0,
        cx: 200.0,
        cy: 300.0,
        bx: 200.0,
        by: 0.0,
        class: RoadClass::Street,
        chain: false,
    }));
    let (from, to) = (w.roads.lane_from[0], w.roads.lane_to[0]);
    let len = w.roads.lane_len[0];
    assert_eq!(w.felt_to_node((from, 0, 0.6 * len)), 2.0 * 0.6 * len);
    assert_eq!(w.felt_to_node((to, 0, 0.6 * len)), 2.0 * (len - 0.6 * len));
}
