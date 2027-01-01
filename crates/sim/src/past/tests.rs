//! What the past lays, and what it changes for prices, drawing, grids and growth (ADR 0111).

use super::*;
use crate::geometry::lerp;
use crate::land::MapKind;
use crate::road::RoadClass;
use crate::world::{Command, Config, World};

fn town(kind: MapKind, seed: u64) -> World {
    let cfg = Config {
        seed,
        ..Config::default()
    };
    World::on_map(kind, cfg, 60, 60).with_outside_road()
}

/// The longest straight piece of this kind.
fn longest(w: &World, kind: Old) -> (Point, Point) {
    (w.land.past.pieces())
        .filter(|&(k, ..)| k == kind)
        .map(|(_, a, b)| (a, b))
        .max_by(|a, b| dist(a.0, a.1).total_cmp(&dist(b.0, b.1)))
        .unwrap()
}

fn straight(a: Point, b: Point) -> Shape {
    Shape {
        a,
        b,
        control: None,
    }
}

#[test]
fn maps_start_with_farms_lanes_and_a_crossing_over_a_river() {
    for kind in MapKind::ALL {
        for seed in 1..=3 {
            let w = town(kind, seed);
            let past = &w.land.past;
            let count = |k| past.lines.iter().filter(|l| l.kind == k).count();
            let what = format!("{kind:?} {seed}");
            assert!(count(Old::Lane) >= 4 && count(Old::Lane) <= 16, "{what}");
            assert!(count(Old::Edge) >= 12 && past.fields.len() >= 12, "{what}");
            past.check(w.bounds()).expect(&what);
            for &(old, a, b) in &past.pieces().collect::<Vec<_>>() {
                let wet = !w.land.bridges(a, b).is_empty();
                assert_eq!(wet, old == Old::Crossing, "{what}: {old:?} {a:?} {b:?}");
            }
            if kind == MapKind::River {
                assert_eq!(count(Old::Crossing), 1, "{what}");
            }
        }
    }
}

#[test]
fn the_same_seed_lays_the_same_past_and_another_a_different_one() {
    let lay = |seed| town(MapKind::Flat, seed).land.past;
    assert_eq!(lay(1), lay(1));
    assert_ne!(lay(1), lay(2));
}

#[test]
fn a_road_along_an_old_line_costs_less_and_one_across_it_does_not() {
    let w = town(MapKind::River, 1);
    let saving = |a, b| w.land.past.saving(&w.land, straight(a, b));
    for (kind, share) in [(Old::Lane, 0.5), (Old::Edge, 0.25)] {
        let (a, b) = longest(&w, kind);
        let along = saving(a, b);
        assert!(
            along.share >= share - 1e-6 && along.share <= 0.5,
            "{along:?}"
        );
        let (m, d) = (lerp(a, b, 0.5), minus(b, a));
        // At 45°, as fields have edges square to one another.
        let n = 60.0 / dist(a, b);
        let way = ((d.0 - d.1) * n, (d.0 + d.1) * n);
        let across = saving((m.0 - way.0, m.1 - way.1), (m.0 + way.0, m.1 + way.1));
        assert!(across.share < 0.1, "{kind:?} {across:?}");
    }
    let (a, b) = longest(&w, Old::Crossing);
    let over = saving(a, b);
    let bridge = w.land.bridge_m(straight(a, b));
    assert!(over.bridge_m > 0.35 * bridge && over.bridge_m <= 0.55 * bridge);
}

#[test]
fn the_town_pays_what_the_quote_says_and_the_quote_names_what_is_saved() {
    let mut w = town(MapKind::Flat, 2);
    let (a, b) = longest(&w, Old::Lane);
    let raw = [a.0, a.1, 0.0, b.0, b.1, 0.0];
    let cost = w.draft_cost(&raw, RoadClass::Street).unwrap();
    let saved = w.draft_saving(&raw, RoadClass::Street);
    assert!((cost - saved).abs() <= 1, "half off: {cost} and {saved}");
    let before = w.money().balance;
    assert!(w.apply(w.draft_command(&raw, RoadClass::Street).unwrap()));
    assert_eq!(before - w.money().balance, cost);
}

#[test]
fn drawing_catches_on_old_lines_only_with_guide_lines_on() {
    use crate::guide::GUIDES;
    let w = town(MapKind::Flat, 2);
    let (a, b) = longest(&w, Old::Lane);
    let (m, d) = (lerp(a, b, 0.5), minus(b, a));
    let n = 4.0 / dist(a, b);
    let near = (m.0 - d.1 * n, m.1 + d.0 * n);
    let drawn = |snap: u8| w.draft(&[near.0, near.1, f32::from(snap)]).points[0];
    assert!(off(a, b, drawn(GUIDES)) < 0.05);
    assert_eq!(drawn(0), near);
}

/// A grid over the first farm and some ground round it, turned 10° from its fields.
fn grid(w: &World, bend: bool) -> Command {
    let farm = (w.land.past.lines.iter()).find(|l| l.points.len() == 5);
    let [a, b, ..] = farm.unwrap().points[..] else {
        panic!("no farm")
    };
    let (e, l) = (minus(b, a), dist(a, b));
    let (ux, uy) = (e.0 / l, e.1 / l);
    let (c, s) = (0.984_807_8, 0.173_648_2);
    Command::BuildGrid {
        ox: a.0 - 30.0 * ux + 50.0 * uy,
        oy: a.1 - 30.0 * uy - 50.0 * ux,
        ux: ux * c - uy * s,
        uy: ux * s + uy * c,
        cell: 80.0,
        cols: 5,
        rows: 5,
        class: RoadClass::Street,
        bend,
    }
}

#[test]
fn a_grid_bends_to_the_fields_and_costs_less_for_it() {
    for seed in 1..=4 {
        let w = town(MapKind::Flat, seed);
        let plain = w.grid_preview(&grid(&w, false)).unwrap();
        let bent = w.grid_preview(&grid(&w, true)).unwrap();
        assert!(bent.saved > plain.saved, "{} {}", bent.saved, plain.saved);
        let straight = |r: &&[f32; 6]| plain.roads.contains(r);
        let kinked = bent.roads.iter().filter(|r| !straight(r)).count();
        assert!(kinked >= 15, "{kinked}");
        assert!(
            bent.roads.len() + 4 >= plain.roads.len(),
            "few are left out"
        );
        for r in &bent.roads {
            assert!(dist((r[0], r[1]), (r[3], r[4])) > 20.0, "{r:?}");
        }
    }
}

#[test]
fn lots_along_old_lines_build_first() {
    let mut w = town(MapKind::Flat, 2);
    w.add_funds_for_bench(10_000_000);
    w.apply(Command::UnlockAll);
    let mut s = Vec::new();
    w.write_first_street(&mut s);
    let Command::BuildGrid { ox, oy, .. } = grid(&w, true) else {
        unreachable!()
    };
    for (a, b) in [((s[0], s[1]), (s[2], s[3])), ((s[2], s[3]), (ox, oy))] {
        assert!(w.apply(Command::BuildRoad {
            ax: a.0,
            ay: a.1,
            bx: b.0,
            by: b.1,
            class: RoadClass::Street,
        }));
    }
    assert!(w.apply(grid(&w, true)));
    let path = vec![(ox - 600.0, oy - 600.0), (ox + 600.0, oy + 600.0)];
    assert!(w.apply(Command::ZoneSweep {
        pick: crate::zone::Pick::Area,
        path,
        zone: crate::Zone::ResidentialLow,
    }));
    let lots = w.lots.active_lots().collect::<Vec<_>>();
    let (old, new): (Vec<_>, Vec<_>) = lots.iter().partition(|&&l| w.on_old_way(l));
    assert!(
        old.len() > 15 && new.len() > 15,
        "{} {}",
        old.len(),
        new.len()
    );
    while w.buildings.active_buildings().count() < 20 {
        w.tick();
        let built = w.buildings.active_buildings().count();
        assert!(w.stats().tick < 40_000, "{built} of {}", lots.len());
    }
    let share = |lots: &[u32]| {
        let built = (w.buildings.active_buildings())
            .filter(|&b| lots.contains(&w.buildings.lot[b as usize]));
        built.count() as f32 / lots.len() as f32
    };
    assert!(
        share(&old) > 1.5 * share(&new),
        "{} {}",
        share(&old),
        share(&new)
    );
}

#[test]
fn a_saved_town_keeps_its_past_and_broken_ones_are_refused() {
    let w = town(MapKind::River, 1);
    let back = World::load(&w.save().unwrap()).unwrap();
    assert_eq!(back.land.past, w.land.past);
    assert_eq!(back.state_hash(), w.state_hash());
    let mut bad = w.land.past.clone();
    bad.lines[0].points[0].0 = f32::NAN;
    assert!(bad.check(w.bounds()).is_err());
    bad.lines[0].points[0].0 = 1e6;
    assert!(bad.check(w.bounds()).is_err());
}
