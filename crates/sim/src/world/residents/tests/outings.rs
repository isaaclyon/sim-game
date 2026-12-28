//! Public spaces and school's end as people see them (ADR 0081, 0082).
use super::rhythm::{run_to, working_town};
use super::*;
use crate::world::ParkKind;

/// The town of `rhythm` with a public space of `kind` between the offices and the homes.
fn with_park(kind: ParkKind) -> (World, u32) {
    let mut w = working_town();
    assert!(w.apply(Command::PlacePark {
        kind,
        x: 300.0,
        y: 130.0,
    }));
    let b = w.parks.building[0];
    assert!(w.building_accepts_assignments(b));
    (w, b)
}

fn there(w: &World, b: u32) -> usize {
    let c = &w.citizens;
    (0..c.active.len())
        .filter(|&i| c.active[i] && c.destination[i].unwrap_or(c.location[i]) == b)
        .count()
}

/// Ticks to `hour`, and who came to `b`: worker in a break or not, and by car or not.
fn visits(w: &mut World, b: u32, hour: u32) -> (usize, usize, usize, usize) {
    let (mut breaks, mut others, mut cars, mut most) = (0, 0, 0, 0);
    let mut bound = vec![false; 0];
    while w.second_of_day() < hour * 3600 {
        w.tick();
        let c = &w.citizens;
        bound.resize(c.active.len(), false);
        for (i, was) in bound.iter_mut().enumerate() {
            let now = c.destination[i] == Some(b);
            if now && !*was {
                match c.activity[i] {
                    Activity::Break => breaks += 1,
                    _ => others += 1,
                }
                cars += usize::from(w.takes_car(i as u32));
            }
            *was = now;
        }
        most = most.max(there(w, b));
    }
    (breaks, others, cars, most)
}

#[test]
fn a_plaza_fills_at_lunch_and_nobody_drives_there_from_home() {
    let (mut w, plaza) = with_park(ParkKind::Plaza);
    run_to(&mut w, 2, 9);
    let (breaks, others, cars, _) = visits(&mut w, plaza, 20);
    assert!(breaks > 10 && others > 5, "{breaks} {others}");
    assert!(cars * 10 <= breaks + others, "{cars} came by car");
}

/// However long the ride feels to someone with a car at home, they do not take it to a park.
#[test]
fn nobody_leaves_home_for_a_public_space_by_car() {
    let (mut w, park) = with_park(ParkKind::Park);
    let mut sent = 0;
    for c in 0..w.citizens.active.len() as u32 {
        let i = c as usize;
        let at_home = w.citizens.active[i] && w.idle_at_home(c);
        if !at_home || w.citizens.child[i] || !w.citizens.owns_car[i] {
            continue;
        }
        let home = w.home_building(c);
        // Too far to walk, so that it is the bike or nothing.
        w.citizens.walk_limit[i] = 20.0;
        if !w.near_enough(c, home, park) {
            continue;
        }
        journey(&mut w, c, park, Activity::Shop);
        assert!(!w.takes_car(c) && w.citizens.bike_out[i], "{c}");
        sent += 1;
    }
    assert!(sent > 20, "{sent}");
}

#[test]
fn a_full_space_draws_nobody_else_and_a_shut_or_gone_one_nobody() {
    let (mut w, pocket) = with_park(ParkKind::Pocket);
    run_to(&mut w, 2, 11);
    let room = ParkKind::Pocket.capacity() as usize;
    let (breaks, others, _, most) = visits(&mut w, pocket, 19);
    // Few go to one this small: 4 to 23 a day over ten towns.
    assert!(breaks + others >= 3 && most <= room, "{most} of {room}");
    let at = |hour: u32| w.appeal(pocket, crate::world::outings::Purpose::Lunch, hour * 3600);
    assert!(at(12) > 0.0 && at(23) == 0.0 && at(3) == 0.0);

    // Whoever is there when it goes finds something else to do.
    for c in 0..3 {
        w.cancel_citizen_trip(c);
        w.citizens.location[c as usize] = pocket;
        w.citizens.activity[c as usize] = Activity::Shop;
    }
    let at = w.parks.footprint(0).centre;
    assert!(w.apply(Command::DeleteRoad { x: at.0, y: at.1 }));
    assert!(w.venue(pocket).is_none());
    assert_eq!(there(&w, pocket), 0);
}

#[test]
fn a_town_with_parks_goes_on_the_same_after_a_load() {
    let (mut w, _) = with_park(ParkKind::Park);
    run_to(&mut w, 2, 12);
    let mut loaded = World::load(&w.save().unwrap()).unwrap();
    run_to(&mut w, 2, 16);
    run_to(&mut loaded, 2, 16);
    assert_eq!(w.state_hash(), loaded.state_hash());
}

#[test]
fn school_lets_everyone_out_around_half_past_two() {
    let mut w = working_town();
    assert!(w.apply(Command::PlaceSchool {
        kind: crate::world::SchoolKind::Primary,
        x: 60.0,
        y: 130.0,
    }));
    run_to(&mut w, 2, 13);
    let mut left = Vec::new();
    let pupils = |w: &World| {
        (0..w.citizens.active.len())
            .filter(|&i| {
                w.citizens.activity[i] == Activity::School && w.citizens.destination[i].is_none()
            })
            .collect::<Vec<_>>()
    };
    let mut before = pupils(&w);
    let pupils_at_one = before.len();
    assert!(pupils_at_one > 20, "{pupils_at_one}");
    while w.second_of_day() < 16 * 3600 {
        w.tick();
        let now = pupils(&w);
        let out = before.iter().filter(|c| now.binary_search(c).is_err());
        left.extend(out.map(|_| w.second_of_day() / 60));
        before = now;
    }
    // A few wait for whoever fetches them.
    let fetched = before.len();
    assert!(fetched * 10 < pupils_at_one, "{fetched} of {pupils_at_one}");
    let (first, last) = (left[0], left[left.len() * 9 / 10]);
    assert!(first >= 14 * 60 && last <= 15 * 60 + 5, "{first} to {last}");
    assert!(last - first > 15, "all at once");
}
