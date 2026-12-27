//! What people expect of the rush to work, and what they get (ADR 0072).
use super::*;
use crate::citizen::Activity;
use crate::clock::clock_at;
use crate::world::Way;

/// `town` with towers for homes, all of whose people go east in the morning.
pub(super) fn commuters() -> World {
    commuters_of(Config::default().seed)
}

fn commuters_of(seed: u64) -> World {
    let mut w = World::new(
        Config {
            ignore_demand: true,
            seed,
            ..Config::default()
        },
        RoadNetwork::generate_lattice(9, 3, 120.0),
        Rng::new(3),
    );
    w.treasury.balance = 1_000_000_000;
    for (x, zone) in [
        (60.0, Zone::ResidentialHigh),
        (780.0, Zone::Office),
        (900.0, Zone::IndustrialHigh),
    ] {
        for y in [60.0, 180.0] {
            assert!(w.apply(Command::FillBlock { x, y, zone }));
        }
    }
    crosstown(&mut w);
    w
}

pub(super) fn until(w: &mut World, day: u32, hour: u32) {
    while {
        let t = clock_at(w.totals.tick, w.cfg.dt);
        t.day < day || t.second_of_day < hour * 3600
    } {
        w.tick();
    }
}

/// Seconds reckoned, taken, and to walk, for one trip.
type Trip = (f32, f32, f32);

/// The trips by car and by bus of those who set out in the first hour and a half of the rush.
fn first_out(w: &mut World) -> [Vec<Trip>; 2] {
    let mut under_way: Vec<(CitizenId, usize, u64, f32, f32)> = Vec::new();
    let mut done = [Vec::new(), Vec::new()];
    for tick in 0..10_000 {
        w.tick();
        let slots = if tick < 3_000 {
            [w.entering.clone(), w.walking.clone()]
        } else {
            [Vec::new(), Vec::new()]
        };
        for (way, slots) in slots.into_iter().enumerate() {
            for a in slots {
                let Some(c) = w.agents.citizen[a as usize] else {
                    continue;
                };
                let (i, new) = (c as usize, !under_way.iter().any(|t| t.0 == c));
                let bound = w.citizens.destination[i];
                let Some(to) = bound.filter(|_| new && w.citizens.activity[i] == Activity::Work)
                else {
                    continue;
                };
                let reckoned = if way == 0 {
                    let route = w.agents.path[a as usize].clone();
                    w.car_s(&route, (0.0, f32::INFINITY), 0.0)
                } else if let Some((time, _)) = w.transit.ride(c).and(w.best_ride(c, to)) {
                    time
                } else {
                    continue;
                };
                let walk = w.walk_s(c, w.citizens.location[i], to);
                under_way.push((c, way, w.totals.tick, reckoned, walk));
            }
        }
        under_way.retain(|&(c, way, since, reckoned, walk)| {
            let going = w.citizens.destination[c as usize].is_some();
            if !going {
                let took = (w.totals.tick - since) as f32 * w.cfg.dt;
                done[way].push((reckoned, took, walk));
            }
            going
        });
    }
    done
}

#[test]
fn the_first_out_reckon_with_the_rush_that_is_coming() {
    let morning = |seed: u64| {
        let mut w = commuters_of(seed);
        // Nobody rides, so that the roads fill up.
        w.bikeless = true;
        until(&mut w, 1, 22);
        for c in (0..w.citizens.active.len()).step_by(3) {
            w.citizens.owns_car[c] = false;
        }
        until(&mut w, 3, 6);
        first_out(&mut w)
    };
    // Whether a jam forms in the first hour is a matter of luck, so one town says little.
    let towns = std::thread::scope(|s| {
        let runs = [Config::default().seed, 3, 4, 5].map(|seed| s.spawn(move || morning(seed)));
        runs.map(|run| run.join().unwrap())
    });
    // Whether the bus gets away before the jam closes decides for everyone on it at once, so a
    // town's share of late riders swings by the morning.
    let (mut riders, mut late) = (0, 0);
    for [cars, buses] in towns {
        assert!(cars.len() >= 40, "{}", cars.len());
        let mut ratios: Vec<f32> = cars.iter().map(|t| t.1 / t.0).collect();
        ratios.sort_by(f32::total_cmp);
        let median = ratios[ratios.len() / 2];
        assert!((0.6..1.1).contains(&median), "{median}");
        let slower = buses.iter().filter(|t| t.1 > t.2).count();
        assert!(buses.len() >= 15, "{} riders", buses.len());
        assert!(slower * 5 <= buses.len() * 2, "{slower} of {}", buses.len());
        riders += buses.len();
        late += slower;
    }
    // The bus stands in that jam (and cruising traffic, ADR 0097) too, so few take it who would be quicker on foot.
    assert!(riders >= 100, "{riders} riders");
    assert!(late * 5 <= riders, "{late} of {riders}");
}

/// Drives to work, and car-seconds stood still in thousands, on each of days 3 to 5.
fn workdays(seed: u64, unwary: bool) -> [(u32, f32); 3] {
    let mut w = commuters_of(seed);
    // Offset the apartment capacity lost to structured parking so the rush still jams (ADR 0097).
    assert!(w.apply(Command::FillBlock {
        x: 180.0,
        y: 60.0,
        zone: Zone::ResidentialHigh,
    }));
    w.unwary = unwary;
    until(&mut w, 3, 0);
    [3, 4, 5].map(|day| {
        let (mut drives, mut stood) = (0, 0);
        let mut was = w.citizens.trip_start.clone();
        while clock_at(w.totals.tick, w.cfg.dt).day == day {
            w.tick();
            if !w.totals.tick.is_multiple_of(10) {
                continue;
            }
            let c = &w.citizens;
            was.resize(c.active.len(), u64::MAX);
            for (i, was) in was.iter_mut().enumerate() {
                let sets_out = c.trip_start[i] != *was && c.destination[i].is_some();
                *was = c.trip_start[i];
                let to_work = sets_out && c.activity[i] == Activity::Work;
                drives += u32::from(to_work && w.takes_car(i as u32));
            }
            stood += (w.agents.state.iter().zip(&w.agents.speed))
                .filter(|&(&state, &speed)| state == AgentState::Driving && speed < 1.0)
                .count();
        }
        (drives, stood as f32 / 1000.0)
    })
}

/// Reckoning with the worst of the day is a rule and no forecast (ADR 0081). This is what it is for.
#[test]
fn reckoning_with_the_worst_of_the_day_keeps_cars_at_home_and_jams_short() {
    let towns = std::thread::scope(|s| {
        let runs =
            [1, 3].map(|seed| [false, true].map(|unwary| s.spawn(move || workdays(seed, unwary))));
        runs.map(|pair| pair.map(|run| run.join().unwrap()))
    });
    let mut stood = [0.0, 0.0];
    for town in towns {
        let drives = town.map(|days| days.iter().map(|d| d.0).sum::<u32>());
        assert!(drives[0] * 100 < drives[1] * 98, "{town:?}");
        for (total, days) in stood.iter_mut().zip(&town) {
            *total += days.iter().map(|d| d.1).sum::<f32>();
        }
        // People do not all leave the car one day and all take it the next.
        for (n, _) in town[0] {
            assert!(
                n * 3 * 5 > drives[0] * 4 && n * 3 * 4 < drives[0] * 5,
                "{town:?}"
            );
        }
    }
    assert!(stood[0] < stood[1] * 0.85, "{stood:?}");
}

#[test]
fn the_rush_to_work_says_nothing_about_the_way_home() {
    let mut w = commuters();
    until(&mut w, 2, 8);
    let mut round = |to_work: bool, times: f32| {
        commuted(&mut w, times);
        w.transit.live.clear();
        w.time_line(0, to_work);
        w.transit.live[0].round
    };
    assert!(round(true, 9.0) > round(true, 1.0) * 1.5);
    assert_eq!(round(false, 9.0), round(false, 1.0));
}

/// Everyone's last trip to work took `times` as long as on clear roads.
fn commuted(w: &mut World, times: f32) {
    for c in 0..w.citizens.active.len() as CitizenId {
        let i = c as usize;
        if let Some(job) = w.citizens.job[i] {
            let clear = w.front_distance(w.home_building(c), job) / 9.0;
            w.citizens.commute[i] = (clear * times * 0.3).round() as u16;
        }
    }
    w.rush = Default::default();
}

#[test]
fn people_ask_those_who_leave_when_they_do_how_long_it_took() {
    let mut w = commuters();
    until(&mut w, 2, 1);
    commuted(&mut w, 3.0);
    assert_eq!(w.rush(), 1.0, "nobody goes to work now");
    until(&mut w, 2, 8);
    commuted(&mut w, 3.0);
    let c = 0;
    let to = (w.citizens.job.iter()).find_map(|j| *j).unwrap();
    assert!((w.rush() - 3.0).abs() < 0.1, "{}", w.rush());
    let times = |w: &mut World| {
        w.transit.live.clear();
        w.time_line(0, true);
        let mut home = w.home_building(c);
        std::mem::swap(&mut home, &mut w.citizens.location[c as usize]);
        let t = (w.on_own_s(c, to, true), w.transit.live[0].round);
        w.citizens.location[c as usize] = home;
        t
    };
    let slow = times(&mut w);
    let mut loaded = World::load(&w.save().unwrap()).unwrap();
    assert_eq!(loaded.rush(), w.rush(), "a loaded town remembers");
    commuted(&mut w, 1.0);
    assert!(w.rush() < 1.1);
    let quick = times(&mut w);
    // A bike waits longer to cross, and a bus takes longer to come round.
    assert!(slow.0 > quick.0 * 1.2, "{slow:?} {quick:?}");
    assert!(slow.1 > quick.1 * 1.2, "{slow:?} {quick:?}");
    // As long as a walk is no drive, so it says nothing.
    commuted(&mut w, 60.0);
    assert_eq!(w.rush(), 1.0);
}

#[test]
fn the_list_of_who_leaves_when_follows_hiring_and_firing() {
    let mut w = commuters();
    until(&mut w, 2, 6);
    w.rush();
    let before = w.rush.leaving.clone().unwrap();
    for c in 0..20 {
        w.release_job(c);
    }
    until(&mut w, 2, 12);
    let kept = w.rush.leaving.clone().unwrap();
    assert_ne!(before, kept);
    assert_eq!(kept, w.put_in_order());
}

#[test]
fn a_loaded_town_looks_as_far_ahead() {
    let mut w = commuters();
    until(&mut w, 2, 7);
    // Whoever leaves later has it worse.
    commuted(&mut w, 1.5);
    for i in 0..w.citizens.active.len() {
        if w.shift(i as u32)
            .is_some_and(|s| s.leaves > 7 * 3600 + 1200)
        {
            w.citizens.commute[i] *= 3;
        }
    }
    let mut loaded = World::load(&w.save().unwrap()).unwrap();
    // How long the round was when it was last worked out is not saved.
    w.transit.live.clear();
    w.time_line(0, true);
    w.transit.live[0].forget_tick();
    w.time_line(0, true);
    loaded.time_line(0, true);
    assert!(w.rush_within(500.0) > w.rush() * 1.5);
    assert_eq!(loaded.transit.live[0].round, w.transit.live[0].round);
}

#[test]
fn the_reason_for_the_bus_is_gone_once_they_get_off() {
    let mut w = busy();
    let (mut aboard, mut after) = (0, 0);
    for _ in 0..6_000 {
        let riding: Vec<CitizenId> = (w.transit.buses.iter())
            .flat_map(|b| b.aboard.iter().copied())
            .collect();
        w.tick();
        for c in riding {
            let info = w.citizen_info(c).unwrap();
            if info.bus.is_some() {
                aboard += u32::from(info.quicker_than == Some(Way::Walk));
            } else if info.on_foot {
                after += 1;
                assert_eq!(info.quicker_than, None);
            }
        }
    }
    assert!(aboard > 0 && after > 0, "{aboard} {after}");
}
