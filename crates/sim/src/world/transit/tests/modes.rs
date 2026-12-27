//! Who takes the bus, and when (ADR 0072).
use super::*;
use crate::citizen::Activity;
use crate::world::Way;

/// `town` with its line and people living in it, everyone at home and nobody on the road.
fn settled(seed: u64) -> World {
    let mut w = town();
    w.cfg.seed = seed;
    crosstown(&mut w);
    run(&mut w, 1_500);
    for c in 0..w.citizens.active.len() as u32 {
        w.cancel_citizen_trip(c);
        let i = c as usize;
        w.citizens.location[i] = w.home_building(c);
        (w.citizens.car_out[i], w.citizens.bike_out[i]) = (false, false);
    }
    w
}

fn adults(w: &World) -> Vec<CitizenId> {
    (0..w.citizens.active.len() as u32)
        .filter(|&c| w.citizens.active[c as usize] && !w.citizens.child[c as usize])
        .collect()
}

/// The workplace farthest from the homes.
fn far_work(w: &World) -> u32 {
    (0..w.buildings.active.len() as u32)
        .filter(|&b| w.buildings.active[b as usize])
        .max_by(|&a, &b| w.building_front(a).0.total_cmp(&w.building_front(b).0))
        .unwrap()
}

/// Sends `c` from home to work at `to`, and plans the way.
fn send(w: &mut World, c: CitizenId, to: u32) {
    w.citizens.trip_start[c as usize] = w.totals.tick;
    set_out(w, c, to);
}

fn set_out(w: &mut World, c: CitizenId, to: u32) {
    w.citizens.destination[c as usize] = Some(to);
    w.citizens.activity[c as usize] = Activity::Work;
    w.start_citizen_trip(c);
    w.plan_paths();
}

/// Fills every lane of the roads `on` answers true for with cars that stand still.
fn jam(w: &mut World, on: impl Fn(Point) -> bool) {
    for lane in 0..w.roads.lane_count() as u32 {
        let len = w.roads.lane_len[lane as usize];
        if !on(w.roads.lane_point(lane, len / 2.0, 0.0)) {
            continue;
        }
        for k in 0..8 {
            let car = w.agents.push(0);
            let track = crate::traffic::Track::kerb(lane);
            let at = len - 20.0 - 10.0 * k as f32;
            w.traffic.enter(track, at, car, &mut w.agents);
            w.agents.speed[car as usize] = 0.0;
            w.agents.state[car as usize] = AgentState::Driving;
        }
    }
}

#[test]
fn someone_without_a_car_takes_the_bus_just_when_it_beats_walking() {
    let (mut rode, mut walked) = (0, 0);
    for seed in 1..4 {
        let mut w = settled(seed);
        w.bikeless = true;
        w.citizens.owns_car.fill(false);
        w.citizens.walk_limit.fill(1e6);
        let places: Vec<u32> = (0..w.buildings.active.len() as u32).step_by(5).collect();
        for c in adults(&w).into_iter().step_by(4) {
            for &to in &places {
                let from = w.home_building(c);
                if to == from {
                    continue;
                }
                let walk = w.front_distance(from, to) * 1.25 / w.citizens.walk_speed[c as usize];
                let bus = w.best_ride(c, to).map_or(f32::INFINITY, |b| b.0);
                w.citizens.destination[c as usize] = Some(to);
                w.choose_mode(c, to);
                let takes = w.transit.ride(c).is_some();
                assert_eq!(takes, bus < walk, "bus {bus} s, walk {walk} s");
                *(if takes { &mut rode } else { &mut walked }) += 1;
                w.leave_transit(c);
            }
        }
    }
    assert!(rode > 50 && walked > 50, "{rode} {walked}");
}

#[test]
fn on_quiet_streets_people_with_cars_drive() {
    for seed in 1..4 {
        let mut w = settled(seed);
        w.bikeless = true;
        let to = far_work(&w);
        let owners = adults(&w).into_iter();
        let owners: Vec<u32> = owners
            .filter(|&c| w.citizens.owns_car[c as usize])
            .collect();
        assert!(owners.len() > 20);
        for c in owners {
            send(&mut w, c, to);
            assert!(w.citizens.car_out[c as usize], "seed {seed}, citizen {c}");
            // Off the road again before the next one looks at the traffic.
            w.cancel_citizen_trip(c);
        }
    }
}

#[test]
fn people_leave_the_car_for_a_bus_that_gets_round_the_jam() {
    let mut w = settled(1);
    w.bikeless = true;
    // The bus runs along y = 120. Everything else stands.
    jam(&mut w, |p| (p.1 - 120.0).abs() > 1.0);
    let to = far_work(&w);
    let c = (adults(&w).into_iter())
        .filter(|&c| w.building_front(w.home_building(c)).0 < 240.0)
        .find(|&c| {
            let on = w.building_access(w.home_building(c)).unwrap().0;
            let y = |lane| w.roads.lane_point(lane, 5.0, 0.0).1;
            w.citizens.owns_car[c as usize] && (y(on * 2) - 120.0).abs() > 1.0
        })
        .unwrap();
    send(&mut w, c, to);
    assert!(w.transit.ride(c).is_some());
    assert!(!w.citizens.car_out[c as usize]);
    let info = w.citizen_info(c).unwrap();
    assert!(
        info.quicker_than == Some(Way::Car),
        "{:?}",
        info.quicker_than
    );
}

/// How many of 60 owners walk and ride to the far end of town when nothing on the roads moves.
fn leave_the_car(w: &mut World) -> (u32, u32) {
    jam(w, |_| true);
    let to = far_work(w);
    let owners = adults(w).into_iter();
    let owners: Vec<u32> = owners
        .filter(|&c| w.citizens.owns_car[c as usize])
        .collect();
    let (mut walks, mut bikes) = (0, 0);
    for c in owners.into_iter().take(60) {
        send(w, c, to);
        let i = c as usize;
        assert!(!w.citizens.car_out[i], "citizen {c}");
        assert!(w.transit.ride(c).is_none(), "the bus stands too");
        assert!(!w.citizens.bike_out[i] || w.ride_limit(c) > 0.0);
        *(if w.citizens.bike_out[i] {
            &mut bikes
        } else {
            &mut walks
        }) += 1;
    }
    (walks, bikes)
}

#[test]
fn people_go_on_foot_or_by_bike_when_every_road_stands_still() {
    let (walks, bikes) = leave_the_car(&mut settled(1));
    assert!(walks > 5 && bikes > 5, "{walks} {bikes}");

    // Some have too far to ride, until the streets have lanes for bikes.
    let mut w = settled(1);
    for road in 0..w.roads.lane_count() as u32 / 2 {
        let (x, y) = w.roads.lane_point(road * 2, 60.0, 0.0);
        let class = RoadClass::BikeLanes;
        assert!(w.apply(Command::SetRoadClass { x, y, class }));
    }
    let (_, more) = leave_the_car(&mut w);
    assert!(more > bikes + 3, "{bikes} to {more}");
}

#[test]
fn a_school_run_goes_by_car_however_slow() {
    let mut w = settled(1);
    jam(&mut w, |_| true);
    let to = far_work(&w);
    let c = (adults(&w).into_iter()).find(|&c| w.citizens.owns_car[c as usize]);
    let c = c.unwrap();
    w.citizens.destination[c as usize] = Some(to);
    w.citizens.activity[c as usize] = Activity::SchoolRun;
    w.start_citizen_trip(c);
    w.plan_paths();
    assert!(w.citizens.car_out[c as usize]);
}

/// The wait for the bus from the first stop to the last, seconds.
fn wait(w: &mut World) -> f32 {
    w.transit.live.clear();
    w.time_line(0, true);
    let line = &w.transit.lines[0];
    let (from, to) = (line[0], line[3]);
    w.wait_and_ride_s(0, from, to).unwrap().0
}

#[test]
fn full_buses_and_people_left_behind_make_the_wait_longer() {
    let mut w = settled(1);
    let (first, last) = (w.transit.lines[0][0], w.transit.lines[0][3]);
    let trip = w.transit.loops[0].clone().unwrap();
    // Both buses on their way to the first stop: from the second, and from the third.
    for (b, stop) in [(0, first), (1, w.transit.lines[0][1])] {
        w.transit.buses[b].task = Task::Driving;
        (w.transit.buses[b].stop, w.transit.buses[b].back) = (stop, b == 1);
    }
    let empty = wait(&mut w);
    let every = w.transit.live[0].round / 2.0;
    assert!(trip.between(first, last).is_some());
    let ride = |from, to| Ride {
        line: 0,
        from,
        to,
        since: 0,
    };
    let seats = BUS_SEATS as u32;
    w.transit.rides = vec![None; 200];

    // As many at the stop as there are seats: the next bus goes without you.
    for c in 0..seats {
        w.transit.rides[c as usize] = Some(ride(first, last));
        w.transit.waiting[first as usize].push(c);
        w.transit.headed[first as usize] += 1;
    }
    let left = wait(&mut w);
    assert!((left - empty - every).abs() < 1.0, "{empty} {left} {every}");

    // The next bus is full as well, of people going further: one more goes by. If they all get
    // off here, it does not.
    let second = w.transit.lines[0][1];
    for c in seats..2 * seats {
        w.transit.rides[c as usize] = Some(ride(second, last));
        w.transit.buses[0].aboard.push(c);
    }
    let full = wait(&mut w);
    assert!((full - left - every).abs() < 1.0, "{left} {full} {every}");
    for c in seats..2 * seats {
        w.transit.rides[c as usize] = Some(ride(second, first));
    }
    assert!((wait(&mut w) - left).abs() < 1.0);

    // With so long a wait that they would give up, nobody sets out for it.
    let c = adults(&w)[0];
    w.transit.rides[c as usize] = None;
    let to = far_work(&w);
    assert!(w.best_ride(c, to).is_some());
    w.transit.headed[first as usize] += 1_000;
    w.transit.headed[second as usize] += 1_000;
    assert!(w.best_ride(c, to).is_none());
}

#[test]
fn buses_in_a_convoy_are_a_longer_wait_than_buses_spread_out() {
    let mut w = settled(1);
    let line = w.transit.lines[0].clone();
    let mut at = |a: StopId, b: StopId| {
        for (k, stop) in [(0, a), (1, b)] {
            w.take_bus_off(k);
            let bus = &mut w.transit.buses[k];
            (bus.task, bus.stop, bus.back) = (Task::Depot, stop, false);
        }
        wait(&mut w)
    };
    let (convoy, spread) = (at(line[0], line[1]), at(line[0], line[3]));
    assert!(convoy > spread * 1.3, "{convoy} {spread}");
}

#[test]
fn a_ride_through_a_jam_takes_longer() {
    let mut w = settled(1);
    let (a, b) = (w.transit.lines[0][1], w.transit.lines[0][2]);
    let ride = |w: &mut World| {
        w.transit.live.clear();
        w.time_line(0, true);
        w.wait_and_ride_s(0, a, b).unwrap().1
    };
    let quiet = ride(&mut w);
    jam(&mut w, |p| {
        (p.1 - 120.0).abs() < 1.0 && p.0 > 240.0 && p.0 < 600.0
    });
    let busy = ride(&mut w);
    assert!(busy > 3.0 * quiet, "{quiet} {busy}");
}

#[test]
fn the_reckoned_drive_and_ride_are_what_quiet_streets_take() {
    let mut w = settled(1);
    w.bikeless = true;
    let to = far_work(&w);
    let c = (adults(&w).into_iter()).find(|&c| w.citizens.owns_car[c as usize]);
    let c = c.unwrap();
    send(&mut w, c, to);
    let a = w.citizens.agent[c as usize].unwrap() as usize;
    let route = w.agents.path[a].clone();
    w.entering.clear();
    let reckoned = w.car_s(&route, (0.0, f32::INFINITY), 0.0);
    w.entering.push(a as u32);
    let start = w.totals.tick;
    while w.citizens.destination[c as usize].is_some() {
        w.tick();
    }
    let took = (w.totals.tick - start) as f32 / 10.0;
    assert!((reckoned / took - 1.0).abs() < 0.25, "{reckoned} {took}");
}

#[test]
fn owners_differ_in_how_much_slower_a_bus_they_take() {
    let mut w = settled(1);
    w.bikeless = true;
    let to = far_work(&w);
    let owners: Vec<u32> = (adults(&w).into_iter())
        .filter(|&c| w.citizens.owns_car[c as usize])
        .collect();
    let (mut nearly, mut slower, mut asked) = (0, 0, 0);
    for c in owners {
        let i = c as usize;
        w.citizens.destination[i] = Some(to);
        let Some((bus, _)) = w.best_ride(c, to) else {
            continue;
        };
        if bus >= w.on_own_s(c, to, false) {
            continue;
        }
        // A route repeated until the bus takes little longer, or about twice as long.
        let route = |w: &mut World, drive: f32| {
            let mut route = vec![0];
            while w.car_s(&route, (0.0, f32::INFINITY), 0.0) < drive {
                route.push(0);
            }
            route
        };
        if w.citizens.activity[i] == Activity::SchoolRun {
            continue;
        }
        asked += 1;
        let close = route(&mut w, bus - 45.0);
        assert!(
            w.car_s(&close, (0.0, f32::INFINITY), 0.0) < bus,
            "the car is quicker"
        );
        nearly += usize::from(w.leaves_car(c, Some(&close), (0.0, f32::INFINITY)));
        w.leave_transit(c);
        w.citizens.car_out[i] = true;
        let far = route(&mut w, bus / 2.0);
        slower += usize::from(w.leaves_car(c, Some(&far), (0.0, f32::INFINITY)));
        w.leave_transit(c);
    }
    assert!(nearly * 10 > asked * 8, "{nearly} of {asked}");
    assert!(slower > 5 && slower * 4 < nearly * 3, "{slower} of {asked}");
}

#[test]
fn a_loaded_town_makes_the_same_choices() {
    let mut w = town();
    crosstown(&mut w);
    run(&mut w, 3_000);
    let mut loaded = World::load(&w.save().unwrap()).unwrap();
    for _ in 0..3_000 {
        w.tick();
        loaded.tick();
    }
    assert_eq!(w.state_hash(), loaded.state_hash());
}

/// Back from their break by bus when the line goes: they still get to work, untimed.
#[test]
fn a_line_removed_under_someone_coming_back_from_a_break_leaves_nobody_stuck() {
    let mut w = settled(5);
    w.bikeless = true;
    let to = far_work(&w);
    let job = w.citizens.job.clone();
    let c = (adults(&w).into_iter())
        .find(|&c| job[c as usize] == Some(to))
        .unwrap_or_else(|| {
            let c = adults(&w)[0];
            w.release_job(c);
            w.citizens.job[c as usize] = Some(to);
            w.residents.workers[to as usize] += 1;
            w.residents.employed += 1;
            c
        });
    let i = c as usize;
    w.citizens.owns_car[i] = false;
    w.citizens.walk_speed[i] = 0.5;
    w.citizens.commute[i] = 7;
    // Not the day's trip to work, so nobody times it.
    w.citizens.trip_start[i] = u64::MAX;
    set_out(&mut w, c, to);
    assert!(w.on_break(c) && w.transit.ride(c).is_some());
    let aboard = |w: &World| w.transit.buses.iter().any(|b| b.aboard.contains(&c));
    for _ in 0..30_000 {
        w.tick();
        if aboard(&w) {
            break;
        }
    }
    assert!(aboard(&w), "they got on");
    let stops: Vec<Point> = (w.transit.lines[0].iter())
        .map(|&s| w.transit.point(s))
        .collect();
    for (x, y) in stops {
        assert!(w.apply(Command::DeleteRoad { x, y }));
    }
    assert!(w.transit.buses.iter().all(|b| b.aboard.is_empty()) || aboard(&w));
    for _ in 0..30_000 {
        w.tick();
        if w.citizens.destination[i].is_none() {
            break;
        }
    }
    assert_eq!(w.citizens.location[i], to);
    assert_eq!(w.citizens.commute[i], 7);
    assert!(w.transit.ride(c).is_none() && w.citizens.due[i] != u64::MAX);
    let counted = |b: u32| w.citizens.job.iter().filter(|&&j| j == Some(b)).count() as u32;
    assert_eq!(w.residents.workers[to as usize], counted(to));
}
