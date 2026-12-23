//! Coming back from a break, and what happens to those out on one, or at work at night, when a
//! place they count on goes (ADR 0081).
use super::closure::consistent;
use super::rhythm::{run_to, working_town};
use super::*;

/// Who is in a break now, away at a shop, with a home and job elsewhere.
fn out_at_noon(w: &World) -> Vec<u32> {
    let c = &w.citizens;
    (0..c.active.len() as u32)
        .filter(|&k| {
            let i = k as usize;
            c.active[i] && c.activity[i] == Activity::Break && c.destination[i].is_none()
        })
        .collect()
}

/// `working_town` when people in a break are at two places or more, for two employers or more.
fn town_at_noon() -> World {
    let mut w = working_town();
    run_to(&mut w, 2, 12);
    let differ = |of: Vec<u32>| of.iter().any(|&b| b != of[0]);
    loop {
        w.tick();
        let out = out_at_noon(&w);
        let at = out
            .iter()
            .map(|&c| w.citizens.location[c as usize])
            .collect();
        let homes = out.iter().map(|&c| w.home_building(c)).collect();
        if differ(at) && differ(homes) && differ(out.iter().map(|&c| job(&w, c)).collect()) {
            return w;
        }
    }
}

/// Runs well over half a day, over which nobody is left where they are for good, and every count holds.
fn goes_on(mut w: World) {
    consistent(&w);
    let mut was = Vec::new();
    for _ in 0..30_000 {
        w.tick();
        let c = &w.citizens;
        was.resize(c.active.len(), (0, None));
        for (i, (since, what)) in was.iter_mut().enumerate() {
            let now = Some((c.activity[i], c.location[i], c.destination[i]));
            if now != *what {
                (*since, *what) = (w.totals.tick, now);
            }
            // Longer than any shift, and than any trip in this town.
            assert!(
                !c.active[i] || w.idle_at_home(i as u32) || w.totals.tick - *since < 25_000,
                "{i} is stuck: {now:?}"
            );
        }
        if w.totals.tick.is_multiple_of(500) {
            consistent(&w);
        }
    }
    let kept = w.rush.leaving.clone();
    assert!(kept.is_none_or(|kept| kept == w.put_in_order()));
}

fn bulldoze(w: &mut World, b: u32) {
    let (x, y) = w.building_centre(b);
    assert!(w.apply(Command::DeleteRoad { x, y }));
    assert!(!w.buildings.active[b as usize]);
}

/// Repaints the block of `b`, whose zone differs, so that it closes.
fn close(w: &mut World, b: u32) {
    let (x, y) = w.building_centre(b);
    let zone = if w.buildings.zone[b as usize] == Zone::Office {
        Zone::CommercialHigh
    } else {
        Zone::Office
    };
    assert!(w.apply(Command::FillBlock { x, y, zone }));
    assert!(w.building_closing(b));
}

/// One worker lives over a shop, and one over the shop they work in.
#[test]
fn back_from_a_break_is_no_commute_even_from_the_home_building() {
    for lives_at_work in [false, true] {
        let mut w = town();
        isolate(&mut w);
        let c = 0;
        let home = w.home_building(c);
        w.buildings.zone[home as usize] = Zone::Mixed;
        let job = if lives_at_work { home } else { distant(&w, c) };
        assign_job(&mut w, c, job);
        walker(&mut w, c);
        w.citizens.commute[0] = 12;
        w.citizens.location[0] = job;
        // What the last trip to work left behind.
        w.citizens.trip_start[0] = 0;
        w.citizens.activity[0] = Activity::Break;
        w.citizens.location[0] = home;
        w.schedule_activity(c, 1.0);
        let mut back = false;
        for _ in 0..20_000 {
            w.tick();
            back = w.citizens.activity[0] == Activity::Work && w.citizens.destination[0].is_none();
            if back {
                break;
            }
        }
        assert!(back, "went back to work");
        assert_eq!(w.citizens.location[0], job);
        assert_eq!(w.citizens.commute[0], 12, "lives at work: {lives_at_work}");
    }
}

/// The day's own trip to work is still timed.
#[test]
fn the_trip_from_home_is_a_commute() {
    let mut w = working_town();
    let before = w.citizens.commute.clone();
    run_to(&mut w, 2, 11);
    let timed = (w.citizens.commute.iter().zip(&before)).filter(|(now, was)| now != was);
    assert!(timed.count() > 100);
}

#[test]
fn nobody_lunches_where_they_live_or_already_are() {
    let mut w = working_town();
    run_to(&mut w, 2, 12);
    for c in 0..w.citizens.active.len() as u32 {
        if w.citizens.active[c as usize] && w.citizens.activity[c as usize] == Activity::Work {
            let to = w.lunch(c);
            assert!(to != Some(w.home_building(c)));
            assert!(to != Some(w.citizens.location[c as usize]));
        }
    }
}

/// Bulldozes what `place` finds for the first of `people` and closes it for one with another.
fn both_go(w: &mut World, people: &[u32], place: impl Fn(&World, u32) -> u32) {
    let first = place(w, people[0]);
    let other = people.iter().map(|&c| place(w, c)).find(|&b| b != first);
    let other = other.expect("two places");
    bulldoze(w, first);
    if w.buildings.active[other as usize] {
        close(w, other);
    }
    consistent(w);
    assert!(w.citizens.job.iter().all(|&j| j != Some(first)));
    assert!(
        w.citizens
            .location
            .iter()
            .zip(&w.citizens.active)
            .all(|(&at, &on)| !on || at != first)
    );
}

fn job(w: &World, c: u32) -> u32 {
    w.citizens.job[c as usize].unwrap()
}

#[test]
fn workplaces_places_to_eat_and_homes_go_while_people_are_in_a_break() {
    let places: [fn(&World, u32) -> u32; 3] = [
        job,
        |w, c| w.citizens.location[c as usize],
        |w, c| w.home_building(c),
    ];
    for place in places {
        let mut w = town_at_noon();
        let people = out_at_noon(&w);
        both_go(&mut w, &people, place);
        goes_on(w);
    }
}

#[test]
fn a_park_goes_while_people_have_their_break_there() {
    let mut w = working_town();
    let (x, y) = (300.0, 130.0);
    let kind = crate::world::ParkKind::Plaza;
    assert!(w.apply(Command::PlacePark { kind, x, y }));
    let park = w.parks.building[0];
    run_to(&mut w, 2, 11);
    while !out_at_noon(&w)
        .iter()
        .any(|&c| w.citizens.location[c as usize] == park)
    {
        w.tick();
        assert!(w.second_of_day() < 15 * 3600, "nobody came");
    }
    let (x, y) = w.parks.footprint(0).centre;
    assert!(w.apply(Command::DeleteRoad { x, y }));
    goes_on(w);
}

#[test]
fn workplaces_and_homes_go_during_a_night_shift() {
    let mut w = working_town();
    run_to(&mut w, 3, 2);
    let c = &w.citizens;
    let working =
        |i: usize| c.active[i] && c.activity[i] == Activity::Work && c.destination[i].is_none();
    let people: Vec<u32> = (0..c.active.len() as u32)
        .filter(|&i| working(i as usize))
        .collect();
    both_go(&mut w, &people, job);
    let left: Vec<u32> = (people.into_iter())
        .filter(|&c| w.citizens.job[c as usize].is_some())
        .collect();
    both_go(&mut w, &left, |w, c| w.home_building(c));
    goes_on(w);
}
