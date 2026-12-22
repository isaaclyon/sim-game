//! Buses of one line keep apart.
use super::*;

fn with_buses(units: u32) -> World {
    let mut w = town();
    crosstown(&mut w);
    let set = Command::SetUnits {
        x: 60.0,
        y: 115.0,
        units,
    };
    assert!(units == START_BUSES || w.apply(set));
    w
}

fn round(w: &World) -> f32 {
    w.transit.loops[0].as_ref().unwrap().seconds
}

/// The narrowest gap between two buses as a share of an even one.
fn narrowest(w: &World) -> f32 {
    let buses: Vec<usize> = w.transit.buses_of(0).collect();
    let even = round(w) / buses.len() as f32;
    let gaps = buses.iter().map(|&b| w.bus_gaps(b).unwrap().0);
    gaps.fold(f32::INFINITY, f32::min) / even
}

/// Has every bus start again at the line's first stop, a few seconds apart.
fn bunch(w: &mut World) {
    let first = w.transit.loops[0].as_ref().unwrap().visits[0];
    for b in 0..w.transit.buses.len() {
        w.take_bus_off(b);
        let until = w.totals.tick + 30 * (b as u64 + 1);
        let bus = &mut w.transit.buses[b];
        (bus.task, bus.stop, bus.back, bus.until) = (Task::Depot, first.stop, first.back, until);
    }
}

/// Runs until a bus has been ready to leave its stop for a second and waits.
fn until_held(w: &mut World) -> usize {
    for _ in 0..5_000 {
        w.tick();
        let now = w.totals.tick;
        let held = w.transit.buses_of(0).find(|&b| {
            let bus = &w.transit.buses[b];
            bus.task == Task::Stopped && now == bus.until + 10 && w.keeps_distance(b)
        });
        if let Some(b) = held {
            return b;
        }
    }
    panic!("no bus waits");
}

#[test]
fn buses_that_bunch_spread_out_again_and_stay_so() {
    let mut w = with_buses(4);
    bunch(&mut w);
    run(&mut w, 200);
    assert!(narrowest(&w) < 0.2, "{}", narrowest(&w));
    run(&mut w, 15_000);
    let mut sum = 0.0;
    for _ in 0..100 {
        run(&mut w, 100);
        sum += narrowest(&w);
    }
    assert!(sum / 100.0 > 0.7, "mean narrowest gap {}", sum / 100.0);
    assert_eq!(w.stats().despawned_stuck, 0);
}

#[test]
fn a_bus_alone_on_its_line_waits_for_nobody() {
    let mut w = with_buses(1);
    for _ in 0..10_000 {
        w.tick();
        let bus = &w.transit.buses[0];
        assert!(bus.task != Task::Stopped || w.totals.tick <= bus.until);
    }
}

#[test]
fn a_bus_waits_less_when_full_or_in_the_way() {
    let mut w = with_buses(4);
    bunch(&mut w);
    let b = until_held(&mut w);
    let waits = |w: &mut World, s: u64| {
        w.transit.buses[b].until = w.totals.tick - s * 10;
        w.keeps_distance(b)
    };
    assert!(waits(&mut w, 19) && !waits(&mut w, 20));
    w.transit.buses[b].aboard = vec![0; BUS_SEATS];
    assert!(waits(&mut w, 9) && !waits(&mut w, 10), "full");
    w.transit.buses[b].aboard.clear();

    let bus = w.transit.buses[b].agent;
    let (track, pos) = (w.agents.track(bus), w.agents.pos[bus as usize]);
    let car = w.agents.push(0);
    w.traffic.enter(track, pos - 30.0, car, &mut w.agents);
    assert!(waits(&mut w, 19), "it is some way back");
    w.agents.pos[car as usize] = pos - 8.0;
    assert!(waits(&mut w, 9) && !waits(&mut w, 10), "a car is held up");
    w.agents.pos[car as usize] = pos - 30.0;
    w.agents.pos[bus as usize] = 12.0;
    assert!(!waits(&mut w, 10), "no car fits into the road behind it");
}

#[test]
fn a_city_saved_while_a_bus_waits_goes_on_the_same() {
    let mut w = with_buses(4);
    bunch(&mut w);
    until_held(&mut w);
    let mut loaded = assert_saves(&w);
    for _ in 0..3_000 {
        w.tick();
        loaded.tick();
        assert_eq!(loaded.state_hash(), w.state_hash());
    }
}

#[test]
fn a_bus_the_budget_adds_starts_in_the_widest_gap() {
    let mut w = with_buses(2);
    bunch(&mut w);
    for later in [0, 700, 900] {
        run(&mut w, later);
        let buses: Vec<usize> = w.transit.buses_of(0).collect();
        let widest =
            |w: &World| (buses.iter().map(|&b| w.bus_gaps(b).unwrap().0)).fold(0.0, f32::max);
        let was = widest(&w);
        let start = w.starts(0, 1)[0];
        // The gap it leaves on either side is about half; stops are up to 80 s apart.
        let at = w.transit.loops[0].as_ref().unwrap().visits.iter();
        assert!(at.clone().any(|v| *v == start));
        let to = |b: usize| (w.way_round(b).unwrap() - start.at).rem_euclid(round(&w));
        let ahead = buses.iter().map(|&b| to(b)).fold(f32::INFINITY, f32::min);
        assert!(
            (0.25..=0.75).contains(&(ahead / was)),
            "{ahead} s behind the next in a gap of {was} s"
        );
    }
    // From none, they start evenly.
    let mut w = town();
    assert!(stop(&mut w, 0, 60.0, 115.0) && stop(&mut w, 0, 900.0, 115.0));
    assert!(narrowest(&w) > 0.6, "{}", narrowest(&w));
}

#[test]
fn the_card_says_how_long_a_round_really_takes() {
    let mut w = with_buses(2);
    let timetable = w.line_info(0).unwrap().round;
    let (mut was, mut since, mut rounds) = (Task::Depot, None, Vec::new());
    for t in 0..20_000 {
        w.tick();
        let bus = &w.transit.buses[0];
        if bus.task == Task::Stopped
            && was != Task::Stopped
            && bus.stop == 0
            && let Some(last) = since.replace(t)
        {
            rounds.push((t - last) as f32 / 10.0);
        }
        was = bus.task;
    }
    // A clock minute is 60 / 18 seconds.
    let real = rounds.iter().sum::<f32>() / rounds.len() as f32 * 0.3;
    let info = w.line_info(0).unwrap();
    assert!((info.round / real - 1.0).abs() < 0.1, "{info:?}, {real}");
    assert!((timetable / real - 1.0).abs() > 0.2, "it was {timetable}");
    assert_eq!(info.every, info.round / 2.0);
}
