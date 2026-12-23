//! Batteries come empty: a town grows on them only as far as they last from now on, and says
//! when they need nothing but time (ADR 0073).

use super::storage_tests::{growing, needs, place, until_hour};
use crate::power::{OUTPUT_STEP_S, PlantKind};
use crate::world::World;
use crate::world::advice::Need;

fn batteries(w: &mut World, n: u32) {
    for k in 0..n {
        place(w, PlantKind::Battery, 730.0, 140.0 + 15.0 * k as f32);
    }
}

/// Output steps with anything dark in the next `hours`.
fn dark_steps(w: &mut World, hours: u64) -> u32 {
    let mut dark = 0;
    for _ in 0..hours * 6 {
        for _ in 0..(OUTPUT_STEP_S as f32 / 1.8) as u32 {
            w.tick();
        }
        dark += u32::from(w.power_stats().unpowered > 0);
    }
    dark
}

#[test]
fn batteries_placed_at_any_hour_never_leave_a_night_dark() {
    let mut town = growing(2, 0);
    until_hour(&mut town, 3);
    let before = town.power_stats().demand;
    for hour in [9, 12, 15, 17, 21] {
        until_hour(&mut town, hour);
        let mut w = World::load(&town.save().unwrap()).unwrap();
        batteries(&mut w, 2);
        assert_eq!(dark_steps(&mut w, 40), 0, "batteries placed at {hour}");
        let after = w.power_stats().demand;
        assert!(
            after > before + 300,
            "{hour}: grew from {before} to {after}"
        );
    }
}

#[test]
fn a_settled_grid_grows_as_far_as_its_batteries_carry_at_every_hour() {
    for (farms, n) in [(1, 1), (2, 2), (1, 3)] {
        let mut w = growing(farms, n);
        for hour in [15, 18, 21, 0, 3, 6, 9, 12] {
            until_hour(&mut w, hour);
            let c = &w.power_cache;
            let steady: Vec<u32> = c.steady.iter().map(|s| s.most).collect();
            assert_eq!(c.now, steady, "{farms} farms, {n} batteries, {hour}:00");
        }
    }
}

#[test]
fn batteries_that_only_have_to_charge_ask_for_nothing() {
    let mut w = growing(2, 0);
    until_hour(&mut w, 17);
    batteries(&mut w, 1);
    until_hour(&mut w, 22);
    let s = w.power_stats();
    assert!(s.waiting > 0 && s.unpowered == 0, "{s:?}");
    assert!(s.batteries_charging && !s.batteries_short, "{s:?}");
    assert_eq!(needs(&w), [Need::ChargingToGrow]);

    // Charged, and grown as far as they carry, it needs a second.
    // By the next afternoon the smaller homes have filled the spare capacity.
    for hour in [12, 11, 17] {
        until_hour(&mut w, hour);
    }
    let s = w.power_stats();
    assert!(!s.batteries_charging && s.batteries_short, "{s:?}");
    assert_eq!(needs(&w), [Need::BatteriesToGrow]);
}

#[test]
fn a_town_dark_for_batteries_that_come_back_empty_is_told_to_wait() {
    let mut w = growing(2, 2);
    until_hour(&mut w, 22);
    w.power.plant_level.fill(0);
    w.power_cache.key = None;
    w.ensure_power();
    let s = w.power_stats();
    assert!(s.unpowered > 0 && s.batteries_charging, "{s:?}");
    assert_eq!(needs(&w), [Need::Charging]);
}

/// One farm and one battery carry 2,285, and starter power 150 more. A second farm would add
/// nothing; a battery adds what the farm still has to spare.
#[test]
fn starter_power_does_not_hide_that_batteries_are_the_limit() {
    let mut w = growing(1, 1);
    // The real farm's 2,560 exceeds even 2,285 + 150, so forgetting to subtract starter
    // power would go unnoticed. Put the ceiling between grid and whole-town demand.
    w.power_cache.steady[0].with_batteries = 2_400;
    let s = w.power_stats();
    assert!(s.demand > 2_400 && s.waiting > 0, "{s:?}");
    assert_eq!(needs(&w), [Need::BatteriesToGrow]);
}
