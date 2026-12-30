//! What a rugged coast is and is not (ADR 0101), over many seeds.
use super::kind::{TRIES, attempt};
use super::*;
use crate::geometry::dist;

const MAP: Rect = [-480.0, -480.0, 7560.0, 7560.0];
const COASTS: [MapKind; 4] = [
    MapKind::Coast,
    MapKind::Bay,
    MapKind::HillyCoast,
    MapKind::Peninsula,
];
/// The shorelines of New Town's sliders: a long shore, a bay and a peninsula.
const SHORELINES: [u8; 3] = [25, 55, 85];

fn custom(shoreline: u8, lakes: u8, seed: u64) -> Land {
    let settings = MapSettings {
        water: 45,
        shoreline,
        lakes,
        relief: 0,
        cliffs: 0,
        forest: 45,
        warmth: 50,
        lushness: 60,
    };
    Land::custom(settings, seed, MAP)
}

/// How much longer the shore is than a straight line, for every 600 m of the longest one.
fn windings(land: &Land) -> Vec<f32> {
    let (x1, y1) = (
        land.x0 + (land.cols - 1) as f32 * LAND_CELL,
        land.y0 + (land.rows - 1) as f32 * LAND_CELL,
    );
    let rim = |p: Point| p.0 <= land.x0 || p.1 <= land.y0 || p.0 >= x1 || p.1 >= y1;
    // The outline of the sea, without the edge of the map.
    let ring = (land.rings.iter()).max_by_key(|r| r.len()).unwrap();
    let start = ring.iter().position(|&p| rim(p)).unwrap();
    let mut out = Vec::new();
    let (mut from, mut last, mut along) = (ring[start], ring[start], 0.0);
    for k in 1..ring.len() {
        let p = ring[(start + k) % ring.len()];
        if rim(p) {
            (from, last, along) = (p, p, 0.0);
            continue;
        }
        along += dist(last, p);
        last = p;
        if along >= 600.0 {
            out.push(along / dist(from, p).max(1.0));
            (from, along) = (p, 0.0);
        }
    }
    out
}

/// Every coast has rugged stretches and smooth ones, in the sliders' maps too.
#[test]
fn coasts_are_rugged_in_places_and_smooth_in_others() {
    let mut found = Vec::new();
    let mut mixed = |land: &Land, what: &str| {
        let all = windings(land);
        let rugged = all.iter().filter(|&&w| w > 1.15).count();
        let smooth = all.iter().filter(|&&w| w < 1.06).count();
        assert!(rugged >= 2 && smooth >= 2, "{what}: {all:?}");
        found.push(rugged);
    };
    for seed in 0..20 {
        for kind in COASTS {
            mixed(&Land::new(kind, seed, MAP), &format!("{kind:?} {seed}"));
        }
        for shoreline in SHORELINES {
            let what = format!("shoreline {shoreline}, {seed}");
            mixed(&custom(shoreline, 0, seed), &what);
        }
    }
    // Before the shore had any detail, most coasts had none and no more than three.
    assert!(found.iter().sum::<usize>() > 5 * found.len(), "{found:?}");
}

/// Points and inlets are wide enough: a pump there finds salt water, a beach is by the sea, and
/// the page draws surf. Only rivers and the lakes of a custom map have other banks.
#[test]
fn the_whole_shore_of_the_sea_is_seashore() {
    let wrong = |land: &Land| -> Vec<Point> {
        (land.rings.iter())
            .flat_map(|r| r.iter().zip(r.iter().cycle().skip(1)))
            .map(|(a, b)| ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0))
            .filter(|&p| !land.sea_within(p, 60.0))
            .collect()
    };
    for seed in 0..40 {
        for kind in [MapKind::Coast, MapKind::HillyCoast, MapKind::Peninsula] {
            let bad = wrong(&Land::new(kind, seed, MAP));
            assert!(bad.is_empty(), "{kind:?} {seed}: {bad:?}");
        }
        for shoreline in [25, 85] {
            let bad = wrong(&custom(shoreline, 0, seed));
            assert!(bad.is_empty(), "shoreline {shoreline}, {seed}: {bad:?}");
        }
    }
}

/// The plain shape is for seeds that never pass, not what a slider's map looks like.
#[test]
fn custom_coasts_stay_varied_and_keep_their_promises() {
    let [cols, rows] = grid_size(MAP);
    for shoreline in SHORELINES {
        let mut dry = Vec::new();
        for seed in 0..24 {
            let land = custom(shoreline, 0, seed);
            let pieces = (land.heights.iter().map(|&h| h >= BRINK)).collect::<Vec<_>>();
            assert!(pieces[(rows / 2 * cols + cols / 2) as usize]);
            dry.push(pieces.iter().filter(|&&d| d).count());
            let middle = (3540.0, 3540.0);
            assert!(land.by_the_sea(middle, 1150.0), "{shoreline} {seed}");
            assert!(!land.by_the_sea(middle, 250.0), "{shoreline} {seed}");
        }
        dry.sort_unstable();
        dry.dedup();
        assert!(dry.len() > 20, "shoreline {shoreline}: {dry:?}");
    }
}

/// A coast with rugged stretches still passes at the first try or soon after.
#[test]
fn rugged_coasts_seldom_need_another_try() {
    let [cols, rows] = grid_size(MAP);
    for kind in COASTS {
        let first = |seed: &u64| {
            let (heights, pieces) = attempt(kind, *seed, 0, MAP, cols, rows);
            check::playable(&heights, cols, rows, pieces).is_ok()
        };
        assert!((0..60).filter(first).count() >= 54, "{kind:?}");
    }
    const { assert!(TRIES > 1) };
}

/// Lakes leave the sea and its shore just as they are without them.
#[test]
fn lakes_never_break_into_the_sea() {
    let map = |water, shoreline, lakes, seed| {
        let settings = MapSettings {
            water,
            shoreline,
            lakes,
            relief: 0,
            cliffs: 0,
            forest: 45,
            warmth: 50,
            lushness: 60,
        };
        Land::custom(settings, seed, MAP)
    };
    // Points on the very edge of the map can be a hair off.
    let same = |a: &Vec<Point>, b: &Vec<Point>| {
        a.len() == b.len() && a.iter().zip(b).all(|(&p, &q)| dist(p, q) < 0.1)
    };
    let mut lakes_seen = 0;
    let seeds = (0..20)
        .map(|seed| (45, seed))
        .chain((60..80).map(|seed| (100, seed)));
    for (water, seed) in seeds {
        // A bay has a river, which lakes may join.
        for shoreline in [25, 85] {
            let sea = map(water, shoreline, 0, seed);
            for lakes in [40, 100] {
                let land = map(water, shoreline, lakes, seed);
                let what = format!("water {water}, shoreline {shoreline}, lakes {lakes}, {seed}");
                let kept = |r: &Vec<Point>| land.rings.iter().any(|l| same(r, l));
                assert!(sea.rings.iter().all(kept), "{what}");
                lakes_seen += usize::from(land.rings.len() > sea.rings.len());
            }
        }
    }
    assert!(lakes_seen > 150, "{lakes_seen} of 160 maps have lakes");
}

/// Points are rock and coves sand (ADR 0107), with room for beaches on every coast; other banks have none.
#[test]
fn coasts_have_rock_on_their_points_and_sand_for_beaches() {
    for seed in 0..20 {
        for kind in COASTS {
            let land = Land::new(kind, seed, MAP);
            let (mut rock, mut sand) = (0.0, 0.0);
            for (ring, rocky) in land.rings.iter().zip(land.rocky()) {
                assert_eq!(ring.len(), rocky.len());
                for (k, &p) in ring.iter().enumerate() {
                    let q = ring[(k + 1) % ring.len()];
                    let edge = p.0 == q.0 && (p.0 <= land.x0 || p.0 >= MAP[2])
                        || p.1 == q.1 && (p.1 <= land.y0 || p.1 >= MAP[3]);
                    match rocky[k] {
                        0..60 if !edge => sand += dist(p, q),
                        128.. => rock += dist(p, q),
                        _ => {}
                    }
                }
            }
            assert!(rock > 400.0, "{kind:?} {seed}: {rock} m of rock");
            assert!(sand > rock * 1.5, "{kind:?} {seed}: {sand} m, {rock} m");
        }
        let land = Land::new(MapKind::WideRiver, seed, MAP);
        assert!(land.rocky().iter().flatten().all(|&r| r == 0));
    }
}
