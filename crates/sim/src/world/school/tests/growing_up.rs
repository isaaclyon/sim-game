//! Coming of age with a school day under way, and what a school does to demand.
use super::*;

/// One plan at a time: nobody sets out twice, wherever the day finds them on turning 18.
#[test]
fn a_child_who_comes_of_age_away_from_home_finishes_the_trip_first() {
    let mut w = town();
    tireless(&mut w);
    assert!(place(&mut w, SchoolKind::High, 180.0, 135.0));
    let (mut walking, mut in_class) = (0, 0);
    for _ in 0..w.days_to_ticks(2.0) {
        w.tick();
        for c in children(&w) {
            let i = c as usize;
            let school = w.school_building(c);
            let out = w.citizens.destination[i].is_some();
            let there = school.is_some() && Some(w.citizens.location[i]) == school;
            if !(out && walking < 3 || !out && there && in_class < 3) {
                continue;
            }
            if out {
                walking += 1;
            } else {
                in_class += 1;
            }
            let due = w.citizens.due[i];
            w.grow_up(c);
            assert_eq!(w.citizens.due[i], due, "no second plan for the day");
        }
    }
    assert_eq!((walking, in_class), (3, 3), "both were seen");
}

#[test]
fn teachers_are_jobs_but_take_no_shops_place() {
    let mut w = town();
    let before = w.demand();
    assert!(place(&mut w, SchoolKind::High, 180.0, 135.0));
    w.register_buildings();
    let after = w.demand();
    assert_eq!(after.commercial, before.commercial);
    assert_eq!(after.residential, before.residential + 24);
}
