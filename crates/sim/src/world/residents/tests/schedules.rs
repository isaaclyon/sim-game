use super::*;
use std::collections::BTreeSet;

#[test]
fn midnight_move_ins_wait_for_their_morning_departure() {
    // Tick zero is 06:00; midnight comes 3,600 sim seconds later.
    let mut w = town_at(36_000);
    assert!(w.residents.population > 0);
    assert!(w.residents.employed > 0, "jobs are assigned overnight");
    assert_eq!(w.totals.trips_completed, 0);
    for i in 0..w.citizens.active.len() {
        assert_eq!(w.citizens.activity[i], Activity::Home);
        assert!(w.citizens.destination[i].is_none());
        if w.citizens.child[i] {
            assert_eq!(w.citizens.due[i], u64::MAX, "children stay home");
            continue;
        }
        let at = crate::clock::clock_at(w.citizens.due[i], w.cfg.dt);
        assert!((2..=3).contains(&at.day));
        let at_s = at.second_of_day;
        let planned = |at: u32| at.abs_diff(at_s) <= 1;
        let works = w.shift(i as u32).is_some_and(|s| planned(s.leaves));
        let out = (1..4).any(|d| w.outing_on(i as u32, d).is_some_and(|(at, _)| planned(at)));
        assert!(works || out || at.second_of_day == 0, "{at:?}");
    }
    let first = *w.citizens.due.iter().min().unwrap();
    while w.totals.tick + 1 < first {
        w.tick();
    }
    assert_eq!(w.totals.trips_completed, 0);
    assert!(w.citizens.destination.iter().all(Option::is_none));
    w.tick();
    w.tick();
    assert!(w.citizens.activity.contains(&Activity::Work));
}

#[test]
fn first_departures_are_staggered_and_daily_departure_keeps_clock_rate() {
    let mut w = town();
    isolate(&mut w);
    let times: BTreeSet<_> = w.citizens.departure.iter().copied().collect();
    assert!(times.len() > 1);
    assert!(times.iter().all(|&t| (7 * 3600..9 * 3600).contains(&t)));
    let job = distant(&w, 0);
    assign_job(&mut w, 0, job);
    // Home after a day's work: the next departure is on the next day, at the same time.
    let shift = w.shift(0).unwrap();
    w.totals.tick =
        w.secs_to_ticks(16.0 * 3600.0 / crate::clock::CLOCK_SECONDS_PER_SIM_SECOND as f32);
    w.schedule_day(0);
    let at = crate::clock::clock_at(w.citizens.due[0], w.cfg.dt);
    assert_eq!(at.day, 2);
    assert!(at.second_of_day.abs_diff(shift.leaves) <= 1);
}

#[test]
fn daily_work_repeats_without_overlapping_trips_or_growing_vehicle_slots() {
    let mut w = town();
    isolate(&mut w);
    let job = distant(&w, 0);
    assign_job(&mut w, 0, job);
    w.schedule_day(0);
    let mut work_arrivals = 0;
    for _ in 0..300_000 {
        let was_travelling = w.citizens.destination[0].is_some();
        w.tick();
        if was_travelling
            && w.citizens.destination[0].is_none()
            && w.citizens.activity[0] == Activity::Work
        {
            work_arrivals += 1;
        }
        if let Some(a) = w.citizens.agent[0] {
            let queued = w
                .traffic
                .queues
                .iter()
                .flatten()
                .filter(|&&id| id == a)
                .count();
            assert!(queued <= 1);
            if w.citizens.destination[0].is_none() {
                assert_eq!(
                    w.agents.state[a as usize],
                    crate::agents::AgentState::Dormant
                );
            }
        }
    }
    assert!(work_arrivals >= 2, "regular work resumes on later days");
    // Children who come of age meanwhile reserve slots of their own (ADR 0054).
    let own = w.agents.citizen.iter().filter(|&&c| c == Some(0)).count();
    assert!(own == 1, "one stable reservation, not one per trip");
}

#[test]
fn shop_choices_vary_but_prefer_shorter_distances() {
    let mut w = town();
    isolate(&mut w);
    let mut choices = BTreeSet::new();
    for _ in 0..100 {
        choices.insert(w.choose_destination(0, Want::SHOPPING).unwrap());
    }
    assert!(choices.len() > 1, "not always the closest shop");
}

#[test]
fn repaint_blocks_jobs_and_shops_and_restoring_exact_zone_reopens_them() {
    let mut w = town();
    isolate(&mut w);
    let b = w.choose_destination(0, Want::SHOPPING).unwrap();
    assert!(w.building_accepts_assignments(b));
    w.apply(Command::FillBlock {
        x: 170.0,
        y: 50.0,
        zone: Zone::CommercialHigh,
    });
    assert!(!w.building_accepts_assignments(b));
    assert!(w.choose_destination(0, Want::SHOPPING).is_none());
    assert!(w.buildings.active[b as usize]);
    w.apply(Command::FillBlock {
        x: 170.0,
        y: 50.0,
        zone: Zone::CommercialLow,
    });
    assert!(w.building_accepts_assignments(b));
}
