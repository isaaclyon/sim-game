//! R/C/I demand decides what grows next (ADR 0025).
use sim::{Command, Config, World, Zone};

fn advance(w: &mut World, seconds: u32) {
    for _ in 0..seconds * 10 {
        w.tick();
    }
}

fn fill(w: &mut World, blocks: &[(f32, f32)], zone: Zone) {
    for &(x, y) in blocks {
        assert!(w.apply(Command::FillBlock { x, y, zone }));
    }
}

fn built(w: &World, zones: [Zone; 2]) -> usize {
    w.buildings
        .active_buildings()
        .filter(|&b| zones.contains(&w.buildings.zone[b as usize]))
        .count()
}

/// Places a coal plant and a pump beside the town, so growth waits only on demand
/// (ADR 0041, 0052).
fn power(w: &mut World) {
    let kind = sim::power::PlantKind::Coal;
    let spot = (0..400)
        .map(|i| (-20.0 - (i % 20) as f32, (i / 20) as f32 * 10.0))
        .find(|&(x, y)| w.plant_fits(kind, x, y))
        .expect("room for a plant west of the town");
    assert!(w.apply(Command::PlacePlant {
        kind,
        x: spot.0,
        y: spot.1,
    }));
    let kind = sim::water::WaterKind::Pump;
    let (x, y) = (0..400)
        .map(|i| (-20.0 - (i % 20) as f32, (i / 20) as f32 * 10.0))
        .find(|&(x, y)| w.water_fits(kind, x, y))
        .expect("room for a pump west of the town");
    assert!(w.apply(Command::PlaceWater { kind, x, y }));
}

const HOMES: [Zone; 2] = [Zone::ResidentialLow, Zone::ResidentialHigh];
const ROW: [(f32, f32); 5] = [
    (60.0, 60.0),
    (180.0, 60.0),
    (300.0, 60.0),
    (420.0, 60.0),
    (540.0, 60.0),
];

#[test]
fn an_empty_town_wants_a_little_of_everything() {
    let w = World::generate(Config::default(), 6, 6);
    let d = w.stats().demand;
    assert!(
        d.residential > 0 && d.commercial > 0 && d.industrial > 0,
        "{d:?}"
    );
}

#[test]
fn housing_without_jobs_stops_growing_until_jobs_arrive() {
    let mut w = World::generate(Config::default(), 6, 6);
    power(&mut w);
    fill(&mut w, &ROW, Zone::ResidentialHigh);
    advance(&mut w, 300);
    let homes = built(&w, HOMES);
    assert!(homes > 0, "the base demand starts a village");
    assert!(
        homes < w.lots.active_lots().count(),
        "zoned lots wait for demand"
    );
    assert!(w.stats().demand.residential <= 0);
    assert!(w.stats().demand.industrial > 0, "residents want jobs");

    let before = w.stats().demand.residential;
    fill(
        &mut w,
        &[(60.0, 300.0), (180.0, 300.0)],
        Zone::IndustrialLow,
    );
    fill(
        &mut w,
        &[(300.0, 300.0), (420.0, 300.0)],
        Zone::CommercialLow,
    );
    // A newly built home can absorb the extra demand before the minute is up.
    let mut peak = before;
    for _ in 0..60 {
        advance(&mut w, 1);
        peak = peak.max(w.stats().demand.residential);
    }
    assert!(built(&w, [Zone::IndustrialLow; 2]) > 0);
    assert!(built(&w, [Zone::CommercialLow; 2]) > 0);
    assert!(peak > before, "new jobs raise housing demand");
    advance(&mut w, 300);
    assert!(built(&w, HOMES) > homes, "new jobs pull in residents");
}

#[test]
fn a_single_use_is_capped_by_its_own_demand() {
    let mut w = World::generate(Config::default(), 6, 6);
    fill(&mut w, &ROW, Zone::CommercialLow);
    advance(&mut w, 300);
    let shops = built(&w, [Zone::CommercialLow; 2]);
    assert!(shops > 0 && shops < w.lots.active_lots().count());
    assert!(w.stats().demand.commercial <= 0);
}

#[test]
fn demand_driven_growth_is_deterministic() {
    let run = || {
        let mut w = World::generate(Config::default(), 6, 6);
        fill(&mut w, &ROW, Zone::ResidentialLow);
        fill(&mut w, &[(60.0, 300.0)], Zone::IndustrialLow);
        fill(&mut w, &[(180.0, 300.0)], Zone::CommercialLow);
        advance(&mut w, 400);
        (w.state_hash(), w.stats().demand)
    };
    assert_eq!(run(), run());
}
