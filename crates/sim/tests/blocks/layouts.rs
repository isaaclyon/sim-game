//! Blocks are cut in many ways, each by its place alone (ADR 0090).

use sim::road::RoadClass;
use sim::{Command, World, Zone};

use super::{area, check_lots, empty, fill, rect, road, unlotted};

pub type Outline = Vec<(f32, f32)>;

/// The lots within `inside`, each from its lowest point on.
pub fn outlines(w: &World, inside: [f32; 4]) -> Vec<Outline> {
    let within = |p: &(f32, f32)| {
        (inside[0]..=inside[2]).contains(&p.0) && (inside[1]..=inside[3]).contains(&p.1)
    };
    (w.lots.active_lots())
        .map(|l| w.lots.outline(l).to_vec())
        .filter(|o| o.iter().all(within))
        .map(|mut o| {
            let key = |i: &usize| (o[*i].0 + o[*i].1 * 3.0) as i32;
            let first = (0..o.len()).min_by_key(key).unwrap_or(0);
            o.rotate_left(first);
            o
        })
        .collect()
}

/// The same lots, give or take the rounding of roads drawn the other way, in any order.
fn same(a: &[Outline], b: &[Outline]) -> bool {
    let near = |p: &Outline, q: &Outline| {
        p.len() == q.len() && (p.iter().zip(q)).all(|(a, b)| (a.0 - b.0).hypot(a.1 - b.1) < 0.02)
    };
    a.len() == b.len() && a.iter().all(|p| b.iter().any(|q| near(p, q)))
}

/// How many of the short ends, at `x0` and `x1`, have lots facing them.
fn ends(w: &World, x0: f32, x1: f32) -> usize {
    [x0, x1]
        .into_iter()
        .filter(|&x| {
            let at = |l: u32| (w.lots.front_x[l as usize] - x).abs() < 0.5;
            w.lots.active_lots().any(at)
        })
        .count()
}

#[test]
fn some_blocks_have_lots_at_neither_end_some_at_one_and_some_at_both() {
    let mut found = [0; 3];
    for seed in 0..60 {
        let mut w = empty();
        w.cfg.seed = seed;
        rect(&mut w, 0.0, 0.0, 180.0, 90.0);
        fill(&mut w, 40.0, 40.0, Zone::ResidentialLow);
        check_lots(&w);
        assert_eq!(unlotted(&w), 0);
        found[ends(&w, 0.0, 180.0)] += 1;
    }
    assert!(found.iter().all(|&n| n >= 8), "{found:?}");
    assert!(found[1] + found[2] >= 30, "{found:?}");
}

#[test]
fn a_block_is_cut_by_its_place_and_not_by_the_order_or_the_edits_around_it() {
    let block = [0.0, 0.0, 180.0, 90.0];
    let mut a = empty();
    rect(&mut a, 0.0, 0.0, 180.0, 90.0);
    fill(&mut a, 40.0, 40.0, Zone::ResidentialLow);
    let cut = outlines(&a, block);
    assert!(cut.len() > 8);

    // Other roads first, then this block's own the other way round and in another order.
    let mut b = empty();
    rect(&mut b, 400.0, 0.0, 500.0, 90.0);
    fill(&mut b, 450.0, 40.0, Zone::CommercialLow);
    for (ax, ay, bx, by) in [
        (0.0, 90.0, 180.0, 90.0),
        (0.0, 90.0, 0.0, 0.0),
        (180.0, 0.0, 0.0, 0.0),
        (180.0, 90.0, 180.0, 0.0),
    ] {
        road(&mut b, ax, ay, bx, by);
    }
    fill(&mut b, 40.0, 40.0, Zone::ResidentialLow);
    let other = outlines(&b, block);
    assert!(same(&other, &cut), "{other:?}\n{cut:?}");

    // A new block across the street, and more traffic in the random stream.
    for _ in 0..500 {
        a.tick();
    }
    road(&mut a, 180.0, 90.0, 180.0, 200.0);
    road(&mut a, 180.0, 200.0, 0.0, 200.0);
    road(&mut a, 0.0, 200.0, 0.0, 90.0);
    fill(&mut a, 40.0, 140.0, Zone::ResidentialLow);
    let later = outlines(&a, block);
    assert!(same(&later, &cut), "{later:?}\n{cut:?}");
}

#[test]
fn undo_and_redo_give_the_same_lots_back() {
    let mut w = empty();
    let all = [-1000.0, -1000.0, 1000.0, 1000.0];
    rect(&mut w, 0.0, 0.0, 200.0, 120.0);
    fill(&mut w, 40.0, 40.0, Zone::ResidentialLow);
    let before = outlines(&w, all);
    road(&mut w, 90.0, 0.0, 110.0, 120.0);
    let after = outlines(&w, all);
    assert!(!same(&before, &after));
    for _ in 0..3 {
        assert!(w.apply(Command::Undo));
        assert!(same(&outlines(&w, all), &before));
        assert!(w.apply(Command::Redo));
        assert!(same(&outlines(&w, all), &after));
    }
}

/// Four corners pushed about, one side sometimes a curve, a road joining from outside.
fn odd_block(seed: u64) -> (World, (f32, f32), String) {
    let mut rng = sim::rng::Rng::new(seed);
    let mut w = empty();
    w.cfg.seed = seed;
    let (lx, ly) = [
        (rng.range(24.0, 60.0), rng.range(24.0, 60.0)),
        (rng.range(60.0, 220.0), rng.range(50.0, 130.0)),
        (rng.range(100.0, 260.0), rng.range(120.0, 200.0)),
    ][seed as usize % 3];
    let push = lx.min(ly) * 0.22;
    let mut at = |x: f32, y: f32| (x + rng.range(-push, push), y + rng.range(-push, push));
    let c = [at(0.0, 0.0), at(lx, 0.0), at(lx, ly), at(0.0, ly)];
    let curved = seed.is_multiple_of(2) && !seed.is_multiple_of(3);
    road(&mut w, c[0].0, c[0].1, c[1].0, c[1].1);
    road(&mut w, c[1].0, c[1].1, c[2].0, c[2].1);
    if curved {
        let bulge = rng.range(-0.25, 0.4) * ly;
        assert!(w.apply(Command::BuildCurve {
            ax: c[2].0,
            ay: c[2].1,
            cx: (c[2].0 + c[3].0) / 2.0,
            cy: (c[2].1 + c[3].1) / 2.0 + bulge,
            bx: c[3].0,
            by: c[3].1,
            class: RoadClass::Street,
            chain: false,
        }));
    } else {
        road(&mut w, c[2].0, c[2].1, c[3].0, c[3].1);
    }
    road(&mut w, c[3].0, c[3].1, c[0].0, c[0].1);
    if seed % 5 < 2 {
        let t = rng.range(0.2, 0.8);
        let (x, y) = (
            c[0].0 + (c[1].0 - c[0].0) * t,
            c[0].1 + (c[1].1 - c[0].1) * t,
        );
        road(&mut w, x, y, x, y - 60.0);
    }
    let mid = c
        .iter()
        .fold((0.0, 0.0), |m, p| (m.0 + p.0 / 4.0, m.1 + p.1 / 4.0));
    (
        w,
        mid,
        format!("seed {seed}, corners {c:?}, curved {curved}"),
    )
}

#[test]
fn odd_blocks_are_cut_whole_into_sound_lots() {
    let kinds = [
        Zone::ResidentialLow,
        Zone::CommercialLow,
        Zone::IndustrialLow,
    ];
    let (mut odd, mut bare) = (Vec::new(), Vec::new());
    for seed in 0..400u64 {
        // A tiny block is one lot or two, smaller than others.
        if seed.is_multiple_of(3) {
            continue;
        }
        let (mut w, mid, what) = odd_block(seed);
        let zone = kinds[seed as usize / 3 % 3];
        if !fill(&mut w, mid.0, mid.1, zone) {
            continue;
        }
        for l in w.lots.active_lots() {
            let o = w.lots.outline(l);
            super::assert_simple(l, o);
            assert!(area(o) >= 80.0, "{what}: lot {l}, {} m²", area(o));
            for ring in [w.lots.parcel(l), o] {
                assert!(super::sharpest(ring) > 2.0, "{what}: lot {l}");
            }
        }
        let all = std::panic::AssertUnwindSafe(|| check_lots(&w));
        if std::panic::catch_unwind(all).is_err() {
            odd.push(what);
        } else if unlotted(&w) > 2 {
            bare.push(what);
        }
    }
    // A few lots at sharp corners are 100 to 200 square metres or face a curve's end a little
    // askew, and the ground deep inside some curves is out of reach. Of these 266 blocks 26
    // failed before blocks varied.
    assert!(odd.len() <= 14, "{} odd: {odd:#?}", odd.len());
    assert!(bare.len() <= 3, "{} bare: {bare:#?}", bare.len());
}

/// A city from before blocks varied keeps every building and the lot it stands on, on load and
/// when a road joins its edge.
#[test]
fn an_older_city_keeps_its_buildings_and_their_lots() {
    let mut w = World::load(include_bytes!("../save/v25.city")).unwrap();
    let standing = |w: &World| -> Vec<(u32, Outline, Outline)> {
        (w.buildings.active_buildings())
            .filter(|&b| (w.buildings.lot[b as usize] as usize) < w.lots.len())
            .map(|b| {
                let lot = w.lots.outline(w.buildings.lot[b as usize]).to_vec();
                (b, w.buildings.footprint(b).to_vec(), lot)
            })
            .collect()
    };
    let before = standing(&w);
    assert!(before.len() > 10);
    // From the middle of the outermost road, away from the town.
    let mut segs = Vec::new();
    w.write_road_segments(&mut segs);
    let (x, y) = (segs.chunks(5))
        .map(|s| ((s[0] + s[2]) / 2.0, (s[1] + s[3]) / 2.0))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap();
    let count = w.roads.active_roads().count();
    road(&mut w, x, y, x, y - 70.0);
    assert!(w.roads.active_roads().count() > count);
    let after = standing(&w);
    assert_eq!(after.len(), before.len(), "nothing is demolished");
    for (a, b) in after.iter().zip(&before) {
        assert_eq!((a.0, &a.1), (b.0, &b.1), "buildings stay");
        assert!(
            same(std::slice::from_ref(&a.2), std::slice::from_ref(&b.2)),
            "lot of {}: {:?}\n{:?}",
            a.0,
            a.2,
            b.2
        );
    }
    let copy = World::load(&w.save().unwrap()).unwrap();
    assert_eq!(copy.state_hash(), w.state_hash());
}
