//! When to build which plant (ADR 0073). For each option, one situation where it is the best
//! choice and one where it is not, from the sim's own prices, output and battery rules.
//! `cargo test -p sim --test power_balance -- --nocapture table` prints every situation.

mod fleet;

use Place::{Edge, Far, Homes};
use fleet::{Fleet, Place, cheapest};
use sim::power::PlantKind::{self, Battery, Coal, Gas, Geothermal, Nuclear, Solar, Wind};

/// The ways to power a town by one kind, with what makes it last the night.
const WAYS: [&[PlantKind]; 9] = [
    &[Coal],
    &[Gas],
    &[Geothermal],
    &[Nuclear],
    &[Wind],
    &[Wind, Battery],
    &[Solar, Battery],
    &[Solar, Gas],
    &[Wind, Gas],
];

/// The kinds in the cheapest fleet that keeps `demand` lit day and night for `days`.
fn best(demand: u32, place: Place, days: u32) -> Vec<PlantKind> {
    let ways = WAYS.iter().filter_map(|w| cheapest(w, demand, place, days));
    let fleet = ways.min_by_key(|f| f.total).expect("something serves it");
    fleet.plants.iter().map(|p| p.0).collect()
}

fn total(way: &[PlantKind], demand: u32, place: Place, days: u32) -> i64 {
    cheapest(way, demand, place, days).map_or(i64::MAX, |f| f.total)
}

#[test]
fn wind_is_for_the_first_few_homes() {
    assert_eq!(best(800, Edge, 10), [Wind]);
    assert_eq!(best(800, Homes, 30), [Wind]);
    assert!(total(&[Wind], 12_000, Edge, 10) > 2 * total(&[Coal], 12_000, Edge, 10));
}

#[test]
fn gas_is_for_much_power_now_with_little_money() {
    assert_eq!(best(12_000, Edge, 3), [Gas]);
    let build = |k| cheapest(&[k], 12_000, Edge, 3).unwrap().build;
    for k in [Coal, Geothermal, Nuclear, Wind] {
        assert!(build(Gas) * 5 < build(k) * 2, "{k:?}");
    }
    assert!(total(&[Gas], 12_000, Edge, 30) > total(&[Coal], 12_000, Edge, 30));
}

#[test]
fn geothermal_is_for_steady_power_among_homes() {
    assert_eq!(best(6_000, Homes, 10), [Geothermal]);
    assert_eq!(best(12_000, Homes, 30), [Geothermal]);
    assert_ne!(best(2_000, Homes, 10), [Geothermal]);
    assert_ne!(best(36_000, Edge, 10), [Geothermal]);
}

#[test]
fn coal_is_for_a_big_town_with_an_empty_edge() {
    for days in [10, 30] {
        assert_eq!(best(36_000, Edge, days), [Coal]);
    }
    assert_ne!(best(6_000, Edge, 10), [Coal]);
    assert_ne!(best(12_000, Homes, 10), [Coal]);
}

#[test]
fn nuclear_is_for_a_city_with_homes_all_round() {
    for days in [10, 30] {
        assert_eq!(best(72_000, Homes, days), [Nuclear]);
    }
    assert_ne!(best(36_000, Homes, 30), [Nuclear]);
    assert_ne!(best(72_000, Edge, 10), [Nuclear]);
}

#[test]
fn solar_with_batteries_is_for_a_small_town_that_plans_ahead() {
    for (demand, days) in [(2_000, 10), (4_000, 10), (2_000, 30), (4_000, 30)] {
        assert_eq!(best(demand, Edge, days), [Solar, Battery]);
    }
    assert_ne!(best(4_000, Edge, 3), [Solar, Battery], "gas is quicker");
    assert_ne!(
        best(4_000, Homes, 30),
        [Solar, Battery],
        "it takes the most land"
    );
}

#[test]
fn solar_alone_goes_dark_but_saves_gas_by_day() {
    assert!(cheapest(&[Solar], 800, Edge, 30).is_none());
    assert!(total(&[Solar, Gas], 6_000, Edge, 30) < total(&[Gas], 6_000, Edge, 30));
    assert!(total(&[Solar, Gas], 6_000, Edge, 3) > total(&[Gas], 6_000, Edge, 3));
}

#[test]
fn batteries_are_for_solar_and_wind_only() {
    assert!(total(&[Wind, Battery], 4_000, Edge, 10) < total(&[Wind], 4_000, Edge, 10));
    assert!(cheapest(&[Solar, Battery], 800, Edge, 10).is_some());
    assert!(total(&[Coal, Battery], 12_000, Edge, 10) > total(&[Coal], 12_000, Edge, 10));
}

#[test]
fn a_longer_line_turns_a_town_from_coal_far_out_to_geothermal_among_its_homes() {
    let coal = |place| total(&[Coal], 18_000, place, 30);
    let geothermal = total(&[Geothermal], 18_000, Homes, 30);
    assert!(coal(Edge) < geothermal);
    assert!(coal(Far) > geothermal);
    // A big town still pays for the longest line.
    assert!(total(&[Coal], 36_000, Far, 30) < total(&[Nuclear], 36_000, Homes, 30));
}

#[test]
#[allow(clippy::print_stdout)] // The table is what it is for.
fn table() {
    for (place, days) in [
        (Edge, 3),
        (Edge, 10),
        (Edge, 30),
        (Far, 10),
        (Far, 30),
        (Homes, 10),
        (Homes, 30),
    ] {
        println!(
            "{place:?}, {days} days: dollars per 1,000 units for an hour, all night; build price; m2"
        );
        for demand in [800, 2_000, 4_000, 6_000, 12_000, 18_000, 36_000, 72_000] {
            let mut row: Vec<Fleet> = WAYS
                .iter()
                .filter_map(|w| cheapest(w, demand, place, days))
                .collect();
            row.sort_by_key(|f| f.total);
            let cells: Vec<String> = row.iter().map(|f| f.describe(demand, days)).collect();
            println!("  {demand:>6}: {}", cells.join(" | "));
        }
    }
}
