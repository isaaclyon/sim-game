//! Batteries, gas and the plants of ADR 0073 in a running town.

use super::super::World;
use crate::clock::clock_seconds;
use crate::power::{OUTPUT_STEP_S, PlantKind};
use crate::world::advice::Need;
use crate::{Command, Config, Zone};

const FULL: u32 = 192_000;

/// A grown town of a few hundred units of use, joined to a coal plant that then goes.
fn town() -> World {
    let mut w = World::new(
        Config {
            ignore_demand: true,
            ..Config::default()
        },
        crate::road::RoadNetwork::generate_lattice(4, 3, 120.0),
        crate::rng::Rng::new(1),
    );
    for (x, zone) in [(60.0, Zone::ResidentialLow), (180.0, Zone::CommercialLow)] {
        for y in [60.0, 180.0] {
            assert!(w.apply(Command::FillBlock { x, y, zone }));
        }
    }
    until_hour(&mut w, 9);
    // From here on power counts; the lots left are full, so use stays as it is.
    w.cfg.ignore_demand = false;
    w.power_cache.key = None;
    w
}

/// Ticks to the next time the clock shows `hour`.
pub(super) fn until_hour(w: &mut World, hour: u32) {
    loop {
        w.tick();
        let s = clock_seconds(w.totals.tick, w.cfg.dt) % 86_400;
        if s / 3600 == u64::from(hour) && s % 3600 < 2 {
            return;
        }
    }
}

pub(super) fn place(w: &mut World, kind: PlantKind, x: f32, y: f32) {
    assert!(w.apply(Command::PlacePlant { kind, x, y }), "{kind:?}");
}

/// Solar farms joined to the east road, `n` of them.
fn solar(w: &mut World, n: u32) {
    solar_beside(w, n, 360.0);
}

/// The same beside the road along `road`.
fn solar_beside(w: &mut World, n: u32, road: f32) {
    for k in 0..n {
        let (x, y) = (road + 60.0 + 40.0 * k as f32, 60.0);
        place(w, PlantKind::Solar, x, y);
        assert!(w.apply(Command::BuildLine {
            ax: x,
            ay: y,
            bx: road + 2.0,
            by: y,
        }));
    }
}

#[test]
fn a_battery_fills_by_day_and_keeps_a_solar_town_lit_at_night() {
    let (mut with, mut without) = (town(), town());
    for w in [&mut with, &mut without] {
        let demand = w.power_stats().demand;
        assert!((100..600).contains(&demand), "{demand}");
        solar(w, 2);
    }
    for y in [160.0, 190.0] {
        place(&mut with, PlantKind::Battery, 375.0, y);
    }
    assert_eq!(with.power_stats().stored, 0, "it comes empty");
    until_hour(&mut with, 10);
    let s = with.power_stats();
    assert!(
        s.charging > 0 && s.stored > 0 && s.discharging == 0,
        "{s:?}"
    );
    for w in [&mut with, &mut without] {
        until_hour(w, 23);
    }
    assert!(without.power_stats().unpowered > 0, "solar alone goes dark");
    let s = with.power_stats();
    assert_eq!(s.unpowered, 0, "{s:?}");
    assert_eq!(s.supply, 0);
    assert!(
        s.discharging > 0 && s.discharging + s.starter >= s.used,
        "{s:?}"
    );
    let before = s.stored;
    until_hour(&mut with, 1);
    let used = s.discharging * 2;
    let drained = before - with.power_stats().stored;
    assert!(drained.abs_diff(used) <= used / 20, "{drained} of {used}");
}

#[test]
fn an_empty_battery_leaves_the_newest_buildings_dark() {
    let mut w = town();
    place(&mut w, PlantKind::Battery, 375.0, 160.0);
    w.power.plant_level[0] = w.power_stats().demand;
    w.power_cache.key = None;
    w.ensure_power();
    assert_eq!(w.power_stats().unpowered, 0);
    until_hour(&mut w, 11);
    assert!(w.power.plant_level[0] < 200);
    assert!(w.power_stats().unpowered > 0);
}

#[test]
fn a_battery_serves_its_own_grid_only() {
    let mut w = town();
    // The road it stands at joins no other.
    assert!(w.apply(Command::BuildRoad {
        ax: 700.0,
        ay: 0.0,
        bx: 700.0,
        by: 100.0,
        class: crate::road::RoadClass::Street,
    }));
    place(&mut w, PlantKind::Battery, 712.0, 50.0);
    w.power.plant_level[0] = FULL;
    w.power_cache.key = None;
    w.ensure_power();
    assert!(w.power_stats().unpowered > 0);
    assert!(w.apply(Command::BuildLine {
        ax: 362.0,
        ay: 60.0,
        bx: 698.0,
        by: 60.0,
    }));
    assert_eq!(w.power_stats().unpowered, 0, "a line shares it");
}

#[test]
fn gas_burns_only_the_shortfall_and_charges_for_it() {
    let mut w = town();
    place(&mut w, PlantKind::Gas, 385.0, 180.0);
    let s = w.power_stats();
    assert_eq!((s.unpowered, s.supply), (0, 12_000));
    let burned = w
        .plant_info(385.0, 180.0)
        .map_or_else(|| w.plant_flows()[0], |info| info.output);
    assert!(burned > 0 && burned < i64::from(s.demand), "{burned}");
    assert_eq!(w.fuel_cents(), burned * 2);
    assert_eq!(w.money().utilities, 10 + (burned * 2 + 50) / 100);

    place(&mut w, PlantKind::Geothermal, 420.0, 60.0);
    assert!(w.fuel_cents() > 0, "not joined yet");
    assert!(w.apply(Command::BuildLine {
        ax: 420.0,
        ay: 60.0,
        bx: 362.0,
        by: 60.0,
    }));
    assert_eq!(w.fuel_cents(), 0, "steady power comes first");
}

#[test]
fn the_balance_pays_for_fuel() {
    let hour_of = |fuel: bool| {
        let mut w = town();
        place(&mut w, PlantKind::Gas, 385.0, 180.0);
        if !fuel {
            place(&mut w, PlantKind::Geothermal, 420.0, 60.0);
            let (ax, bx) = (420.0, 362.0);
            assert!(w.apply(Command::BuildLine {
                ax,
                ay: 60.0,
                bx,
                by: 60.0
            }));
        }
        let (rate, balance) = (w.fuel_cents(), w.money().balance);
        let taxes = w.money().taxes;
        until_hour(&mut w, 10);
        (rate / 100, w.money().balance - balance - taxes)
    };
    let ((fuel, with), (none, without)) = (hour_of(true), hour_of(false));
    assert_eq!(none, 0);
    // The geothermal plant costs $20 an hour to keep.
    let gap = without - 20 - with;
    assert!((gap + 20 - (fuel - 20)).abs() <= 25, "{gap} for {fuel}");
}

#[test]
fn growth_on_batteries_stops_at_what_lasts_the_night() {
    let mut w = town();
    solar(&mut w, 2);
    for y in [160.0, 190.0] {
        place(&mut w, PlantKind::Battery, 375.0, y);
    }
    w.power.plant_level.fill(0);
    let first = w
        .power
        .plant_kind
        .iter()
        .position(|&k| k == PlantKind::Battery);
    w.power.plant_level[first.unwrap()] = FULL;
    w.power_cache.key = None;
    w.ensure_power();
    let lot = w.buildings.lot[w.buildings.active_buildings().last().unwrap() as usize];
    let c = &w.power_cache;
    let g = c.grid[w.buildings.active_buildings().last().unwrap() as usize] as usize;
    let used = c.pool[g].total() - c.left[g];
    // 14 hours from two batteries of 32,000, less than the sun's 5,120 with enough of them.
    let most = 64_000 / 14;
    assert!(used < most && c.left[g] > 2 * most, "{used}");
    assert!(w.power_for(lot, most - used).is_some());
    assert!(w.power_for(lot, most - used + 1).is_none());
}

/// A town that lives by day on `n` solar farms and has lots left to fill, with power counting
/// from the start.
pub(super) fn growing(n: u32, batteries: u32) -> World {
    let mut w = World::new(
        Config::default(),
        crate::road::RoadNetwork::generate_lattice(7, 6, 120.0),
        crate::rng::Rng::new(1),
    );
    w.add_funds_for_bench(1_000_000);
    assert!(w.apply(Command::UnlockAll));
    for i in 0..30 {
        let zone = match i % 6 {
            2 | 5 => Zone::IndustrialLow,
            3 => Zone::CommercialLow,
            _ => Zone::Townhouse,
        };
        let (x, y) = (60.0 + 120.0 * (i % 6) as f32, 60.0 + 120.0 * (i / 6) as f32);
        assert!(w.apply(Command::FillBlock { x, y, zone }));
    }
    solar_beside(&mut w, n, 720.0);
    for k in 0..batteries {
        place(&mut w, PlantKind::Battery, 730.0, 140.0 + 15.0 * k as f32);
    }
    for hour in [5, 12, 5, 12] {
        until_hour(&mut w, hour);
    }
    w
}

pub(super) fn needs(w: &World) -> Vec<Need> {
    let power = |n: &Need| {
        use Need::{Batteries, BatteriesToGrow, Charging, ChargingToGrow, Power, PowerToGrow};
        [
            Power,
            PowerToGrow,
            Batteries,
            BatteriesToGrow,
            Charging,
            ChargingToGrow,
        ]
        .contains(n)
    };
    w.advice().iter().map(|a| a.need).filter(power).collect()
}

#[test]
fn a_solar_town_is_told_to_build_batteries_and_the_first_one_never_costs_it_growth() {
    let without = growing(2, 0);
    let s = without.power_stats();
    assert!(s.waiting > 0 && s.batteries_short, "{s:?}");
    assert_eq!(needs(&without), [Need::BatteriesToGrow]);

    let with = growing(2, 1);
    let t = with.power_stats();
    assert!(t.demand > s.demand, "{t:?} after {s:?}");
    assert_eq!(needs(&with), [Need::BatteriesToGrow], "one is not enough");

    // Neither grew by noon's sun into a dark night.
    for mut w in [without, with] {
        until_hour(&mut w, 23);
        assert_eq!(w.power_stats().unpowered, 0, "{:?}", w.power_stats());
    }
}

/// Batteries once emptied before gas started, so a night came down to the gas alone and the
/// farms and batteries beside it let nothing more grow.
#[test]
fn sun_and_batteries_carry_more_people_beside_a_gas_plant() {
    let grown = |farms, batteries| {
        let mut w = growing(farms, batteries);
        place(&mut w, PlantKind::Gas, 750.0, 300.0);
        until_hour(&mut w, 12);
        *w.power_cache.now.iter().max().unwrap()
    };
    assert_eq!(grown(0, 0), 12_000);
    assert_eq!(grown(2, 4), 12_000 + 5_120);
}

#[test]
fn a_town_with_batteries_to_spare_is_told_to_build_plants() {
    let mut w = growing(1, 4);
    let s = w.power_stats();
    assert!(s.waiting > 0 && !s.batteries_short, "{s:?}");
    assert_eq!(needs(&w), [Need::PowerToGrow]);
    // Dark buildings on a grid of batteries alone lack plants, not batteries.
    let farm = w.power.footprint(0).centre;
    assert!(w.apply(Command::DeleteRoad {
        x: farm.0,
        y: farm.1
    }));
    until_hour(&mut w, 11);
    assert!(w.power_stats().unpowered > 0);
    assert_eq!(needs(&w), [Need::Power]);
}

#[test]
fn stats_say_what_batteries_could_give_and_how_long_they_last() {
    let mut w = town();
    place(&mut w, PlantKind::Battery, 375.0, 160.0);
    w.power.plant_level[0] = FULL;
    w.power_cache.key = None;
    until_hour(&mut w, 1);
    let s = w.power_stats();
    let hours = 6;
    assert!(s.reserve > s.discharging, "{s:?}");
    assert!(
        s.reserve.abs_diff(s.stored / hours) <= s.reserve / 50,
        "{s:?}"
    );
    let lasts = s.stored * 60 / s.discharging;
    assert!(s.lasts.abs_diff(lasts) <= 10, "{lasts}: {s:?}");
}

#[test]
fn levels_are_saved_hashed_and_go_with_the_battery() {
    let mut w = town();
    solar(&mut w, 2);
    place(&mut w, PlantKind::Battery, 375.0, 160.0);
    until_hour(&mut w, 13);
    let level = w.power.plant_level[2];
    assert!(level > 0 && level <= FULL);
    let mut loaded = World::load(&w.save().unwrap()).unwrap();
    assert_eq!(loaded.power.plant_level[2], level);
    assert_eq!(loaded.power_stats(), w.power_stats());
    for _ in 0..3 * OUTPUT_STEP_S {
        w.tick();
        loaded.tick();
    }
    assert_eq!(loaded.state_hash(), w.state_hash());
    loaded.power.plant_level[2] -= 1;
    assert_ne!(loaded.state_hash(), w.state_hash());

    loaded.power.plant_level[2] = FULL + 1;
    assert!(World::load(&loaded.save().unwrap()).is_err());

    let at = w.power.footprint(2).centre;
    assert!(w.apply(Command::DeleteRoad { x: at.0, y: at.1 }));
    assert_eq!(w.power_stats().capacity, 0);
    assert!(w.apply(Command::Undo));
    let s = w.power_stats();
    assert_eq!((s.capacity, s.stored), (FULL / 6, 0), "it comes back empty");
}

#[test]
fn roadside_kinds_need_a_road_and_the_rest_stand_anywhere() {
    let mut w = town();
    for kind in PlantKind::ALL {
        assert_eq!(
            w.plant_fits(kind, 700.0, 700.0),
            !kind.beside_road(),
            "{kind:?}"
        );
        w.add_funds_for_bench(100_000);
    }
    let at = w.plant_spot(PlantKind::Battery, 385.0, 160.0).unwrap();
    assert_eq!(at.front, (-1.0, 0.0), "it faces its road");
}
