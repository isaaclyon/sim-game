use super::*;
use crate::agents::AgentState;

/// Set the driver off while work still has room; a full lot on arrival forces a parking search.
fn commute() -> (World, u32) {
    let mut w = town();
    isolate(&mut w);
    driver(&mut w, 0);
    let job = distant(&w, 0);
    assign_job(&mut w, 0, job);
    w.unpark_car(0);
    w.parking.building_stalls[job as usize] = 1;
    journey(&mut w, 0, job, Activity::Work);
    w.tick();
    let a = w.citizens.agent[0].unwrap() as usize;
    assert_eq!(w.agents.state[a], AgentState::Driving);
    w.parking.building_stalls[job as usize] = 0;
    (w, job)
}

#[test]
fn driving_then_walking_counts_once_at_the_door() {
    let (mut w, job) = commute();
    let before = w.totals.trips_completed;
    let walks = w.totals.walks_completed;
    let mut parked = false;
    for _ in 0..3000 {
        w.tick();
        if w.citizens.destination[0].is_none() {
            break;
        }
        parked |= w.parking.walk_from_car[0];
        assert_eq!(w.totals.trips_completed, before);
    }
    assert!(parked);
    assert_eq!(w.citizens.location[0], job);
    assert_eq!(w.totals.trips_completed, before + 1);
    assert_eq!(w.totals.walks_completed, walks + 1);
}

#[test]
fn cruising_in_search_of_a_stall_is_not_an_arrival() {
    let (mut w, job) = commute();
    w.parking.curb_stalls.fill([0; 2]);
    let before = w.totals.trips_completed;
    let mut legs = 0;
    for _ in 0..3000 {
        w.tick();
        if w.citizens.destination[0].is_none() {
            break;
        }
        legs = legs.max(w.parking.cruising[0]);
        assert_eq!(w.totals.trips_completed, before);
    }
    assert_eq!(legs, 3);
    assert_eq!(w.citizens.location[0], job);
    assert_eq!(w.totals.trips_completed, before + 1);
    assert!(w.parking.citizen_struggled(0));
}
