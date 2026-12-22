//! Batteries, gas and the plants of ADR 0073 in a running town.

use super::super::World;
use crate::clock::clock_seconds;
use crate::power::{OUTPUT_STEP_S, PlantKind};
use crate::{Command, Config, Zone};

const FULL: u32 = 48_000;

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
fn until_hour(w: &mut World, hour: u32) {
    loop {
        w.tick();
        let s = clock_seconds(w.totals.tick, w.cfg.dt) % 86_400;
        if s / 3600 == u64::from(hour) && s % 3600 < 2 {
            return;
        }
    }
}

fn place(w: &mut World, kind: PlantKind, x: f32, y: f32) {
    assert!(w.apply(Command::PlacePlant { kind, x, y }), "{kind:?}");
}

/// Solar farms joined to the east road, `n` of them.
fn solar(w: &mut World, n: u32) {
    for k in 0..n {
        let (x, y) = (420.0 + 40.0 * k as f32, 60.0);
        place(w, PlantKind::Solar, x, y);
        assert!(w.apply(Command::BuildLine {
            ax: x,
            ay: y,
            bx: 362.0,
            by: y,
        }));
    }
}

#[test]
fn a_battery_fills_by_day_and_keeps_a_solar_town_lit_at_night() {
    let (mut with, mut without) = (town(), town());
    for w in [&mut with, &mut without] {
        let demand = w.power_stats().demand;
        assert!((200..1_200).contains(&demand), "{demand}");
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
    assert_eq!((s.unpowered, s.supply), (0, 3_000));
    let burned = w
        .plant_info(385.0, 180.0)
        .map_or_else(|| w.plant_flows()[0], |info| info.output);
    assert!(burned > 0 && burned < i64::from(s.demand), "{burned}");
    assert_eq!(w.fuel_cents(), burned * 8);
    assert_eq!(w.money().utilities, 10 + (burned * 8 + 50) / 100);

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
    // 14 hours from two batteries of 8,000, less than the sun's average of 1,332.
    let most = 16_000 / 14;
    assert!(used < most && c.left[g] > 2 * most, "{used}");
    assert!(w.power_for(lot, most - used).is_some());
    assert!(w.power_for(lot, most - used + 1).is_none());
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
