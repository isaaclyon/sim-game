//! Laying out a quarter (ADR 0108): the plan shown is what gets built, all of it or nothing, as one
//! step; it joins the town, keeps what stands there, and leaves no scraps, whatever the seed.

mod kinds;
mod streets;

use sim::land::MapKind;
use sim::quarter::{QuarterKind, QuarterRefusal};
use sim::road::RoadClass;
use sim::{Command, Config, Era, World, Zone};

type Point = (f32, f32);

fn on(map: MapKind) -> World {
    World::on_map(map, Config::default(), 30, 30).with_era(Era::Town)
}

/// With money for anything.
fn rich(map: MapKind) -> World {
    let mut w = on(map);
    assert!(w.apply(Command::UnlockAll));
    w
}

fn road(w: &mut World, a: Point, b: Point, class: RoadClass) {
    assert!(w.apply(Command::BuildRoad {
        ax: a.0,
        ay: a.1,
        bx: b.0,
        by: b.1,
        class
    }));
}

fn lay(w: &mut World, kind: QuarterKind, outline: &[Point], seed: u32) -> bool {
    w.apply(Command::LayOut {
        kind,
        outline: outline.to_vec(),
        seed,
    })
}

const M: f32 = 1500.0;

/// Every kind that can lie here: one needs a shore.
fn kinds(w: &World, outline: &[Point]) -> Vec<QuarterKind> {
    let dry =
        w.quarter_draft(QuarterKind::Waterfront, outline, 1).refusal == Some(QuarterRefusal::Shore);
    (QuarterKind::ALL.into_iter())
        .filter(|&k| k != QuarterKind::Waterfront || !dry)
        .collect()
}

fn convex() -> Vec<Point> {
    vec![
        (M - 230.0, M - 190.0),
        (M + 170.0, M - 240.0),
        (M + 250.0, M + 60.0),
        (M + 40.0, M + 220.0),
        (M - 250.0, M + 150.0),
    ]
}

fn concave() -> Vec<Point> {
    vec![
        (M - 240.0, M - 240.0),
        (M + 240.0, M - 240.0),
        (M + 260.0, M),
        (M, M + 20.0),
        (M + 20.0, M + 240.0),
        (M - 240.0, M + 220.0),
    ]
}

/// A bank of the river halfway up the map.
fn bank(w: &World) -> Point {
    (0..200)
        .map(|k| (M, 700.0 + 8.0 * k as f32))
        .find(|&p| w.land.in_river(p))
        .unwrap_or((M, M))
}

/// Cities and outlines that differ in all that should not break a plan.
fn places() -> Vec<(&'static str, World, Vec<Point>)> {
    let mut out = vec![
        ("convex", rich(MapKind::Flat), convex()),
        ("concave", rich(MapKind::Flat), concave()),
    ];
    let mut w = rich(MapKind::Flat);
    road(&mut w, (900.0, 1450.0), (2100.0, 1540.0), RoadClass::Main);
    road(
        &mut w,
        (1560.0, 1499.5),
        (1600.0, 2000.0),
        RoadClass::Street,
    );
    out.push(("over streets", w, convex()));
    let mut w = rich(MapKind::Flat);
    for k in 0..5 {
        let y = 1260.0 + 110.0 * k as f32;
        let end = if k % 2 == 0 { 1240.0 } else { 1290.0 };
        road(&mut w, (1000.0, y), (end, y), RoadClass::Street);
    }
    road(&mut w, (1240.0, 1200.0), (1240.0, 1760.0), RoadClass::Main);
    out.push(("beside a town", w, convex()));
    for (name, map) in [("river", MapKind::River), ("hills", MapKind::Hills)] {
        let w = rich(map);
        let (x, y) = bank(&w);
        let at = |dx: f32, dy: f32| (x + dx, y + dy);
        let outline = vec![
            at(-260.0, -440.0),
            at(260.0, -440.0),
            at(260.0, 60.0),
            at(-260.0, 60.0),
        ];
        out.push((name, w, outline));
    }
    out
}

type Road = ((i32, i32), (i32, i32), RoadClass);

/// Every road, sorted, whatever its ID.
fn roads(w: &World) -> Vec<Road> {
    let at = |n: u32| {
        let (x, y) = (w.roads.node_x[n as usize], w.roads.node_y[n as usize]);
        ((x * 100.0).round() as i32, (y * 100.0).round() as i32)
    };
    let mut out: Vec<_> = (w.roads.active_roads())
        .map(|r| {
            let (a, b) = w.roads.road_ends(r);
            let (a, b) = (at(a), at(b));
            (a.min(b), a.max(b), w.roads.road_class(r))
        })
        .collect();
    out.sort_by_key(|&(a, b, c)| (a, b, c.code()));
    out
}

fn zones(w: &World) -> Vec<Zone> {
    let n = w.zones.cells.len() as u32;
    (0..n).map(|c| w.zones.zone(c)).collect()
}

/// How many roads meet at each node that has any.
fn arms(w: &World) -> Vec<(u32, usize)> {
    let mut n = vec![0; w.roads.node_count()];
    for r in w.roads.active_roads() {
        let (a, b) = w.roads.road_ends(r);
        n[a as usize] += 1;
        n[b as usize] += 1;
    }
    (0..).zip(n).filter(|&(_, n)| n > 0).collect()
}

#[test]
fn every_kind_joins_up_without_scraps_wherever_it_is_drawn() {
    for (name, w, outline) in places() {
        let before = w.roads.active_roads().count();
        let ends = |w: &World| arms(w).iter().filter(|a| a.1 == 1).count();
        for kind in kinds(&w, &outline) {
            for seed in 1..=2 {
                let what = format!("{kind:?} {seed}, {name}");
                let mut w = World::load(&w.save().unwrap()).unwrap();
                let old = ends(&w);
                assert!(lay(&mut w, kind, &outline, seed), "{what}");
                let made = w.roads.active_roads().count() - before;
                assert!(made > 8, "{what}: {made} roads");
                let parts = w.roads.walk_components();
                let mut parts: Vec<u32> = arms(&w).iter().map(|a| parts[a.0 as usize]).collect();
                parts.dedup();
                parts.sort_unstable();
                parts.dedup();
                assert_eq!(parts.len(), 1, "{what}: in {} parts", parts.len());
                assert!(ends(&w) <= old, "{what}: new dead ends");
                assert!(
                    arms(&w).iter().all(|a| a.1 <= 4),
                    "{what}: five streets meet"
                );
                let alleys = (w.roads.active_roads())
                    .filter(|&r| w.roads.road_class(r) == RoadClass::Alley)
                    .count();
                assert_eq!(alleys, 0, "{what}: zoning cut alleys");
                assert!(w.lots.active_lots().count() > 20, "{what}: hardly any lots");
            }
        }
    }
}

#[test]
fn the_preview_is_what_gets_built() {
    for (name, mut w, outline) in places() {
        let draft = w.quarter_draft(QuarterKind::Neighborhood, &outline, 7);
        let again = w.quarter_draft(QuarterKind::Neighborhood, &outline, 7);
        assert_eq!(draft.roads, again.roads, "{name}");
        let (money, was) = (w.money().balance, zones(&w));
        let hash = w.state_hash();
        assert!(lay(&mut w, QuarterKind::Neighborhood, &outline, 7));
        assert_ne!(hash, w.state_hash());
        assert_eq!(money - w.money().balance, draft.cost, "{name}");
        // Every cell that changed is one the preview named, in that zone, and the other way round.
        let mut shown = was;
        for run in draft.zones.as_chunks::<5>().0 {
            let zone = Zone::from_u8(run[4] as u8).unwrap();
            for c in 0..shown.len() as u32 {
                let (x, y) = w.zones.centre(c);
                if x > run[0] && x < run[2] && y > run[1] && y < run[3] {
                    shown[c as usize] = zone;
                }
            }
        }
        assert!(shown == zones(&w), "{name}: other cells were zoned");
    }
}

#[test]
fn a_seed_makes_one_plan_and_another_seed_another() {
    let built = |seed| {
        let mut w = rich(MapKind::Flat);
        assert!(lay(&mut w, QuarterKind::OldTown, &convex(), seed));
        (w.state_hash(), roads(&w))
    };
    assert_eq!(built(3), built(3));
    assert_ne!(built(3).1, built(4).1);
}

#[test]
fn it_is_one_step_that_undo_and_redo_take_whole() {
    for (name, mut w, outline) in places() {
        let (r0, z0, money) = (roads(&w), zones(&w), w.money().balance);
        assert!(lay(&mut w, QuarterKind::OldTown, &outline, 2));
        let (r1, z1) = (roads(&w), zones(&w));
        let mut w = World::load(&w.save().unwrap()).unwrap();
        assert!(w.apply(Command::Undo), "{name}");
        assert_eq!(roads(&w), r0, "{name}");
        assert!(zones(&w) == z0, "{name}: zoning left behind");
        assert_eq!(w.money().balance, money);
        assert!(w.apply(Command::Redo), "{name}");
        assert_eq!(roads(&w), r1, "{name}");
        assert!(zones(&w) == z1, "{name}: zoning not restored");
    }
}

#[test]
fn nothing_is_built_that_the_city_cannot_pay_for() {
    let mut w = on(MapKind::Flat);
    let big = QuarterKind::IndustrialPark;
    let outline: Vec<Point> = (convex().iter())
        .map(|p| ((p.0 - M) * 1.7 + M, (p.1 - M) * 1.7 + M))
        .collect();
    // Spend some first.
    for k in 0..3 {
        let y = 300.0 + 100.0 * k as f32;
        road(&mut w, (300.0, y), (2300.0, y), RoadClass::Main);
    }
    let draft = w.quarter_draft(big, &outline, 1);
    assert_eq!(draft.refusal, None);
    assert!(!draft.affordable, "${}", draft.cost);
    let hash = w.state_hash();
    assert!(!lay(&mut w, big, &outline, 1));
    assert_eq!(hash, w.state_hash());
}

#[test]
fn what_stands_there_stays() {
    let mut w = rich(MapKind::Flat);
    for y in [1360.0, 1450.0] {
        road(&mut w, (1300.0, y), (1700.0, y), RoadClass::Street);
    }
    for x in [1300.0, 1400.0, 1500.0, 1600.0, 1700.0] {
        road(&mut w, (x, 1360.0), (x, 1450.0), RoadClass::Street);
    }
    assert!(w.apply(Command::PlaceStation {
        x: 1600.0,
        y: 1470.0
    }));
    assert!(w.apply(Command::PaintZone {
        ax: 1300.0,
        ay: 1360.0,
        bx: 1500.0,
        by: 1450.0,
        zone: Zone::ResidentialLow
    }));
    assert!(w.apply(Command::PaintZone {
        ax: 1510.0,
        ay: 1360.0,
        bx: 1700.0,
        by: 1450.0,
        zone: Zone::IndustrialLow
    }));
    assert!(w.apply(Command::PlacePlant {
        kind: sim::power::PlantKind::Coal,
        x: 1330.0,
        y: 1470.0
    }));
    for _ in 0..80_000 {
        w.tick();
    }
    let standing: Vec<u32> = w.buildings.active_buildings().collect();
    assert!(standing.len() > 5, "only {} grew", standing.len());
    let classes = roads(&w);
    let was = zones(&w);
    for kind in kinds(&w, &convex()) {
        for seed in 1..=2 {
            let mut w = World::load(&w.save().unwrap()).unwrap();
            assert!(lay(&mut w, kind, &convex(), seed), "{kind:?} {seed}");
            let left: Vec<u32> = w.buildings.active_buildings().collect();
            assert!(standing.iter().all(|b| left.contains(b)), "{kind:?} {seed}");
            let mut stations = Vec::new();
            w.write_fire_stations(&mut stations);
            assert_eq!(stations.len(), 5);
            for (now, was) in zones(&w).iter().zip(&was) {
                assert!(*was == Zone::None || now == was, "{kind:?} {seed} rezoned");
            }
            // Old roads may be split, never given another class.
            let street = |r: &[Road]| r.iter().all(|r| r.2 != RoadClass::Alley);
            assert_eq!(street(&classes), street(&roads(&w)));
        }
    }
}

#[test]
fn a_village_gets_what_a_village_knows() {
    let mut w = World::on_map(MapKind::Flat, Config::default(), 30, 30);
    assert!(lay(&mut w, QuarterKind::OldTown, &convex(), 1));
    let known = [
        Zone::None,
        Zone::ResidentialLow,
        Zone::CommercialLow,
        Zone::Homes,
    ];
    assert!(zones(&w).iter().all(|z| known.contains(z)));
}

#[test]
fn an_outline_that_cannot_be_filled_says_why() {
    let w = rich(MapKind::Flat);
    let why = |o: &[Point]| w.quarter_draft(QuarterKind::OldTown, o, 1).refusal;
    assert_eq!(why(&[(M, M), (M + 9.0, M)]), Some(QuarterRefusal::Outline));
    let nan = [(M, M), (f32::NAN, M), (M, M + 300.0)];
    assert_eq!(why(&nan), Some(QuarterRefusal::Outline));
    let square = |s: f32| [(M, M), (M + s, M), (M + s, M + s), (M, M + s)];
    assert_eq!(why(&square(40.0)), Some(QuarterRefusal::Small));
    assert_eq!(why(&square(1200.0)), Some(QuarterRefusal::Large));
    assert_eq!(why(&square(300.0)), None);
    // Either way round, and crossing itself without a panic.
    let mut turned = square(300.0);
    turned.reverse();
    assert_eq!(why(&turned), None);
    let _ = why(&[
        (M, M),
        (M + 300.0, M + 300.0),
        (M + 300.0, M),
        (M, M + 300.0),
    ]);
}

#[test]
fn there_is_room_beside_a_town_however_the_outline_meets_it() {
    let mut w = rich(MapKind::Flat);
    assert!(lay(&mut w, QuarterKind::Neighborhood, &convex(), 1));
    for i in 0..60 {
        let turn = i as f32 * std::f32::consts::TAU / 60.0;
        let far = 330.0 + 25.0 * (i % 5) as f32;
        let (x, y) = (M + far * turn.cos(), M + far * turn.sin());
        let outline = [
            (x - 225.0, y - 160.0),
            (x + 225.0, y - 160.0),
            (x + 225.0, y + 160.0),
            (x - 225.0, y + 160.0),
        ];
        for kind in kinds(&w, &outline) {
            let draft = w.quarter_draft(kind, &outline, 1);
            assert_eq!(draft.refusal, None, "{kind:?} at {x} {y}");
            assert!(draft.length > 400.0, "{kind:?} at {x} {y}: hardly a street");
        }
    }
}
