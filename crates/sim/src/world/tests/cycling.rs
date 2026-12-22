//! Bikes and streets with bike lanes (ADR 0070).
use super::*;
use crate::agents::AgentState;
use crate::citizen::CitizenId;
use crate::zone::Zone;

/// Homes along one side of a town of `class` roads and work along the other, 720 m away.
fn town(class: RoadClass, seed: u64) -> World {
    let mut w = World::new(
        Config {
            ignore_demand: true,
            seed,
            ..Config::default()
        },
        RoadNetwork::generate_lattice(8, 4, 120.0),
        Rng::new(seed),
    );
    w.treasury.balance = 10_000_000;
    w.sync_roads();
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
