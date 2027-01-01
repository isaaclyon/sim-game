//! What tells the kinds apart, and how they lie on streams and shores.

use super::*;
use sim::world::QuarterDraft;

/// How many runs of `zone` lie within `reach` of `at`.
fn near(d: &QuarterDraft, at: Point, reach: f32, zone: Zone) -> usize {
    (d.zones.as_chunks::<5>().0.iter())
        .filter(|r| r[4] as u8 == zone as u8)
        .filter(|r| {
            let (x, y) = ((r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0);
            (x - at.0).hypot(y - at.1) < reach
        })
        .count()
}

fn classes(d: &QuarterDraft) -> Vec<RoadClass> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < d.roads.len() {
        out.extend(RoadClass::from_u8(d.roads[i] as u8));
        i += 2 + 2 * d.roads[i + 1] as usize;
    }
    out
}

#[test]
fn a_shopping_center_has_a_street_on_foot_and_a_transit_village_one_for_buses() {
    let w = rich(MapKind::Flat);
    let has = |kind, class| classes(&w.quarter_draft(kind, &convex(), 1)).contains(&class);
    assert!(has(QuarterKind::ShoppingCenter, RoadClass::Pedestrian));
    assert!(has(QuarterKind::TransitVillage, RoadClass::BusLanes));
    assert!(!has(QuarterKind::CottageLanes, RoadClass::Main));
}

#[test]
fn a_transit_village_is_densest_at_its_bus_stop() {
    for x in [M - 110.0, M + 110.0] {
        let mut w = rich(MapKind::Flat);
        road(&mut w, (x, M - 300.0), (x, M + 300.0), RoadClass::Street);
        let stop = (x, M);
        assert!(w.apply(Command::StartLoop {
            line: 0,
            x: stop.0,
            y: stop.1
        }));
        let d = w.quarter_draft(QuarterKind::TransitVillage, &convex(), 1);
        let far = (2.0 * M - x, M);
        let stores = |at| near(&d, at, 90.0, Zone::CommercialHigh);
        assert!(stores(stop) > 0, "no stores at the stop at {x}");
        assert!(stores(stop) > stores(far), "more stores away from {x}");
    }
}

#[test]
fn a_waterfront_needs_a_shore_and_puts_its_shops_there() {
    let flat = rich(MapKind::Flat).quarter_draft(QuarterKind::Waterfront, &convex(), 1);
    assert_eq!(flat.refusal, Some(QuarterRefusal::Shore));
    let (_, w, outline) = places().remove(4);
    let d = w.quarter_draft(QuarterKind::Waterfront, &outline, 1);
    assert_eq!(d.refusal, None);
    let runs = d.zones.as_chunks::<5>().0;
    let away = |zone: Zone| {
        let far: Vec<f32> = (runs.iter())
            .filter(|r| r[4] as u8 == zone as u8)
            .map(|r| {
                let p = ((r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0);
                (0..60)
                    .map(|k| 8.0 * k as f32)
                    .find(|&d| {
                        [(d, 0.0), (-d, 0.0), (0.0, d), (0.0, -d)]
                            .iter()
                            .any(|o| w.land.in_river((p.0 + o.0, p.1 + o.1)))
                    })
                    .unwrap_or(480.0)
            })
            .collect();
        far.iter().sum::<f32>() / far.len().max(1) as f32
    };
    assert!(away(Zone::Mixed) < away(Zone::ResidentialLow));
}

#[test]
fn both_banks_of_a_river_are_filled() {
    for map in [MapKind::River, MapKind::Hills] {
        let w = rich(map);
        let wet = |x: f32| w.land.in_river((x, M));
        // The river runs down this map or across it; look along the middle for its two banks.
        let across: Vec<f32> = (100..650)
            .map(|k| 4.0 * k as f32)
            .filter(|&x| wet(x))
            .collect();
        let (west, east) = (across[0], *across.last().unwrap());
        assert!(east - west < 300.0, "one crossing");
        let outline = [
            (west - 260.0, M - 200.0),
            (east + 260.0, M - 200.0),
            (east + 260.0, M + 200.0),
            (west - 260.0, M + 200.0),
        ];
        for kind in QuarterKind::ALL {
            let d = w.quarter_draft(kind, &outline, 1);
            let runs = d.zones.as_chunks::<5>().0;
            let left = runs.iter().filter(|r| r[2] < west).count();
            let right = runs.iter().filter(|r| r[0] > east).count();
            assert!(left > 10 && right > 10, "{kind:?}: {left} and {right}");
        }
    }
}

#[test]
fn nothing_is_zoned_over_a_stream() {
    let w = rich(MapKind::Hills);
    let mut looked = 0;
    let mut streams = Vec::new();
    w.land.write_streams(&mut streams);
    let mut i = 0;
    while i < streams.len() {
        let n = streams[i] as usize;
        let line = streams[i + 1..i + 1 + 3 * n].as_chunks::<3>().0;
        i += 1 + 3 * n;
        let [x, y, _] = line[n / 2];
        if !(400.0..2600.0).contains(&x) || !(400.0..2600.0).contains(&y) {
            continue;
        }
        let outline = [
            (x - 220.0, y - 220.0),
            (x + 220.0, y - 220.0),
            (x + 220.0, y + 220.0),
            (x - 220.0, y + 220.0),
        ];
        for kind in [QuarterKind::OldTown, QuarterKind::WindingSuburb] {
            let d = w.quarter_draft(kind, &outline, 1);
            looked += d.zones.len() / 5;
            for r in d.zones.as_chunks::<5>().0 {
                let on = |&[x, y, _]: &[f32; 3]| r[0] < x && x < r[2] && r[1] < y && y < r[3];
                assert!(!line.iter().any(on), "{kind:?} zones a stream at {r:?}");
            }
        }
    }
    assert!(looked > 100, "hardly anything was planned by a stream");
}
