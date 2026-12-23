//! What the riverside is worth: land value, home taxes and pumps.
use sim::road::RoadClass::Street;
use sim::water::{PUMP_OUTPUT, RIVER_PUMP_OUTPUT, WaterKind};
use sim::world::SITE_RIVER;
use sim::{Command, Config, World, Zone};

use crate::Site;

fn value(s: &Site, across: f32) -> f32 {
    let (x, y) = s.at(across, 0.0);
    s.w.pollution_at(x, y).unwrap().land_value
}

#[test]
fn land_is_worth_more_by_the_river_from_the_first_moment() {
    for seed in 0..8 {
        let s = Site::new(seed);
        let far = value(&s, -250.0);
        assert!((far - 0.5).abs() < 0.01, "seed {seed}: {far}");
        assert!(value(&s, -10.0) > 0.6, "seed {seed}");
        let steps = [-10.0, -50.0, -90.0, -250.0].map(|d| value(&s, d));
        assert!(steps.is_sorted_by(|a, b| a >= b), "seed {seed}: {steps:?}");
        assert!(value(&s, s.width + 10.0) > 0.6, "both banks");
    }
    let flat = World::empty(Config::default(), 60, 60);
    let b = flat.bounds();
    let mid = flat.pollution_at((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0);
    assert!((mid.unwrap().land_value - 0.5).abs() < 0.01);
}

/// A street along the bank and one far from it, with houses on both.
fn two_streets() -> Site {
    let mut s = Site::rich(1);
    for across in [-60.0, -330.0] {
        for (a, b) in [
            ((across, -90.0), (across, 90.0)),
            ((across - 80.0, -90.0), (across - 80.0, 90.0)),
            ((across, -90.0), (across - 80.0, -90.0)),
            ((across, 90.0), (across - 80.0, 90.0)),
        ] {
            assert!(s.road(a, b, Street));
        }
        let (x, y) = s.at(across - 40.0, 0.0);
        assert!(s.w.apply(Command::FillBlock {
            x,
            y,
            zone: Zone::ResidentialLow,
        }));
    }
    s
}

#[test]
fn homes_by_the_river_say_so_and_pay_more() {
    let mut s = two_streets();
    for _ in 0..12_000 {
        s.w.tick();
    }
    let (mut near, mut far) = (Vec::new(), Vec::new());
    for b in s.w.buildings.active_buildings() {
        let info = s.w.building_info(b).unwrap();
        let (land, site) = info.land.unwrap();
        let (cx, cy) = s.w.buildings.footprint(b)[0];
        let across = (cx - s.edge.0) * s.way.0 + (cy - s.edge.1) * s.way.1;
        let by_river = site & SITE_RIVER != 0;
        if across < -300.0 {
            assert!(!by_river, "{across}");
            far.push(land);
        } else if across > -90.0 {
            assert!(by_river, "{across}");
            near.push(land);
        }
    }
    assert!(!near.is_empty() && !far.is_empty());
    let mean = |v: &[u8]| v.iter().map(|&x| f32::from(x)).sum::<f32>() / v.len() as f32;
    assert!(mean(&near) > mean(&far) + 8.0, "{near:?} {far:?}");
}

#[test]
fn a_pump_by_the_river_gives_more_and_says_so_first() {
    let mut s = two_streets();
    let mut supply = 0;
    for (across, gives) in [(-48.0, RIVER_PUMP_OUTPUT), (-318.0, PUMP_OUTPUT)] {
        let (x, y) = s.at(across, 0.0);
        assert_eq!(s.w.water_output(WaterKind::Pump, x, y), gives);
        assert_eq!(s.w.water_output(WaterKind::Tower, x, y), 0);
        let kind = WaterKind::Pump;
        assert!(s.w.apply(Command::PlaceWater { kind, x, y }));
        supply += gives;
        assert_eq!(s.w.water_stats().supply, supply);
    }
    let bytes = s.w.save().unwrap();
    let loaded = World::load(&bytes).unwrap();
    assert_eq!(loaded.water_stats().supply, supply);
    assert_eq!(loaded.state_hash(), s.w.state_hash());
}

#[test]
fn a_loaded_city_values_its_riverside_the_same() {
    let mut a = two_streets();
    let mut b = World::load(&a.w.save().unwrap()).unwrap();
    for _ in 0..600 {
        a.w.tick();
        b.tick();
    }
    assert_eq!(a.w.state_hash(), b.state_hash());
}
