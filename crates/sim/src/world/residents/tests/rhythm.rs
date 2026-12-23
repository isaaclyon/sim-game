//! Shifts, breaks and outings (ADR 0081).
use super::*;
use crate::clock::clock_at;
use std::collections::BTreeMap;
use std::sync::OnceLock;

const HOUR: u32 = 3600;

/// A town with every kind of work, at 05:00 of day 2. Grown once, for it takes a while.
pub(super) fn working_town() -> World {
    static GROWN: OnceLock<Vec<u8>> = OnceLock::new();
    World::load(GROWN.get_or_init(|| grow().save().unwrap())).unwrap()
}

fn grow() -> World {
    let mut w = World::new(
        Config {
            ignore_demand: true,
            ..Config::default()
        },
        crate::road::RoadNetwork::generate_lattice(6, 4, 120.0),
        crate::rng::Rng::new(5),
    );
    assert!(w.apply(Command::UnlockAll));
    let blocks = [
        Zone::ResidentialHigh,
        Zone::Townhouse,
        Zone::CommercialLow,
        Zone::Office,
        Zone::IndustrialLow,
    ];
    for (k, zone) in blocks.into_iter().enumerate() {
        for y in [60.0, 180.0, 300.0] {
            let x = 60.0 + 120.0 * k as f32;
            assert!(w.apply(Command::FillBlock { x, y, zone }));
        }
    }
    run_to(&mut w, 2, 5);
    w
}

pub(super) fn run_to(w: &mut World, day: u32, hour: u32) {
    while {
        let t = clock_at(w.totals.tick, w.cfg.dt);
        t.day < day || t.second_of_day < hour * HOUR
    } {
        w.tick();
    }
}

#[test]
fn work_starts_at_all_hours_and_only_some_of_industry_works_nights() {
    let w = working_town();
    let mut leaves: BTreeMap<&str, Vec<u32>> = BTreeMap::new();
    let mut late = 0;
    for c in 0..w.citizens.active.len() as u32 {
        let (Some(job), Some(shift)) = (w.citizens.job[c as usize], w.shift(c)) else {
            continue;
        };
        assert_eq!(w.shift(c), w.shift(c));
        let length = shift.ends - shift.leaves;
        assert!((4 * HOUR..=11 * HOUR).contains(&length), "{shift:?}");
        let kind = match w.buildings.zone[job as usize] {
            Zone::Office => "office",
            Zone::CommercialLow => {
                let shop = w.venue(job).unwrap();
                assert!(shift.leaves + 2 * HOUR >= shop.opens);
                assert!(shift.ends <= shop.closes + HOUR);
                late += u32::from(shift.ends > shop.closes);
                "shop"
            }
            _ => "industry",
        };
        leaves.entry(kind).or_default().push(shift.leaves / HOUR);
    }
    let share = |kind: &str, hours: std::ops::Range<u32>| {
        let all = &leaves[kind];
        all.iter().filter(|h| hours.contains(h)).count() as f32 / all.len() as f32
    };
    assert!(leaves.values().all(|v| v.len() > 40), "{leaves:?}");
    assert!(share("office", 6..10) > 0.75);
    let nights = share("industry", 19..24);
    assert!((0.1..0.33).contains(&nights), "{nights}");
    assert!(share("industry", 4..7) > 0.2 && share("industry", 12..15) > 0.1);
    assert!(
        share("shop", 10..16) > 0.4 && late > 0,
        "shops close staffed"
    );
    assert_eq!(share("shop", 19..24), 0.0);
    assert!((0.0..0.08).contains(&share("office", 19..24)));
}

#[test]
fn some_go_out_at_noon_and_come_back_to_work_without_moving_their_car() {
    let mut w = working_town();
    run_to(&mut w, 2, 11);
    let (mut out, mut back, mut on_foot) = (Vec::new(), 0, 0);
    let mut commute = Vec::new();
    for _ in 0..2_000 {
        for _ in 0..5 {
            w.tick();
        }
        for i in 0..w.citizens.active.len() {
            let c = &w.citizens;
            if !matches!(c.activity[i], Activity::Break | Activity::Work) {
                continue;
            }
            let known = out.iter().position(|&c| c == i);
            match (known, c.activity[i], c.destination[i]) {
                (None, Activity::Break, Some(to)) => {
                    out.push(i);
                    commute.push((c.commute[i], c.job[i]));
                    assert!(w.venue(to).is_some());
                    on_foot += u32::from(!w.takes_car(i as u32) && !c.bike_out[i]);
                }
                (Some(k), Activity::Work, None) if commute[k].1.is_some() => {
                    let (minutes, job) = std::mem::take(&mut commute[k]);
                    // Some lose their job meanwhile, and a few find another.
                    if c.job[i] != job {
                        continue;
                    }
                    assert_eq!(Some(c.location[i]), job);
                    assert_eq!(c.commute[i], minutes, "a walk back is no commute");
                    back += 1;
                }
                _ => {}
            }
        }
    }
    assert!(out.len() > 20, "{}", out.len());
    assert!(back * 10 >= out.len() * 9, "{back} of {}", out.len());
    assert!(
        on_foot as usize * 2 > out.len(),
        "{on_foot} of {}",
        out.len()
    );
    assert!(w.citizens.car_out.contains(&true));
}

#[test]
fn midday_is_alive_and_the_night_is_quiet_but_staffed() {
    let mut w = working_town();
    let mut busy = [0u32; 24];
    let mut at_work = [0u32; 24];
    for _ in 0..48_000 {
        w.tick();
        if !w.totals.tick.is_multiple_of(100) {
            continue;
        }
        let h = (w.second_of_day() / HOUR) as usize;
        for i in 0..w.citizens.active.len() {
            let going = w.citizens.destination[i].is_some();
            busy[h] += u32::from(going);
            at_work[h] += u32::from(!going && w.citizens.activity[i] == Activity::Work);
        }
    }
    let peak = *busy.iter().max().unwrap();
    let noon = (busy[11] + busy[12] + busy[13]) / 3;
    assert!(noon * 8 > peak, "{busy:?}");
    assert!(peak > noon * 2, "the rush still shows: {busy:?}");
    assert!(busy[2] * 20 < peak, "{busy:?}");
    assert!(
        at_work[2] > 0 && at_work[2] * 8 < at_work[11],
        "{at_work:?}"
    );
}

/// Everyone's plan, as a city saved before shifts has it: away between 7:00 and 9:00 tomorrow.
#[test]
fn a_city_from_before_shifts_settles_without_a_rush_of_its_own() {
    let mut w = working_town();
    run_to(&mut w, 2, 6);
    for c in 0..w.citizens.active.len() as u32 {
        if w.citizens.active[c as usize] && w.idle_at_home(c) && !w.citizens.child[c as usize] {
            let at = w.citizens.departure[c as usize] - w.second_of_day();
            w.schedule_activity(c, at as f32 / 18.0);
        }
    }
    let mut w = World::load(&w.save().unwrap()).unwrap();
    let mut most = 0;
    while clock_at(w.totals.tick, w.cfg.dt).day < 3 {
        let before = w.citizens.destination.clone();
        w.tick();
        let left = (w.citizens.destination.iter().zip(before))
            .filter(|(now, was)| now.is_some() && was.is_none())
            .count();
        most = most.max(left);
        for i in 0..w.citizens.active.len() {
            let c = &w.citizens;
            if c.destination[i].is_some() && before_work(&w, i) {
                let shift = w.shift(i as u32).unwrap();
                assert!(shift.near(w.second_of_day()) || c.trip_start[i] < w.totals.tick);
            }
        }
    }
    assert!(most <= 8, "{most} set out at once");
}

fn before_work(w: &World, i: usize) -> bool {
    w.citizens.activity[i] == Activity::Work
        && w.citizens.job[i].is_some()
        && w.citizens.location[i] == w.home_building(i as u32)
}

#[test]
fn a_day_of_shifts_is_the_same_twice_and_across_a_save() {
    let mut a = working_town();
    let mut b = working_town();
    assert_eq!(a.state_hash(), b.state_hash());
    run_to(&mut a, 2, 12);
    let mut loaded = World::load(&a.save().unwrap()).unwrap();
    run_to(&mut b, 2, 15);
    run_to(&mut a, 2, 15);
    run_to(&mut loaded, 2, 15);
    assert_eq!(a.state_hash(), b.state_hash());
    assert_eq!(a.state_hash(), loaded.state_hash());
}
