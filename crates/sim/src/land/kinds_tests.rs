//! Every kind of map over many seeds (ADR 0080).
use std::collections::BTreeSet;

use super::kind::{TRIES, attempt};
use super::*;
use crate::geometry::dist;

const MAP: Rect = [-480.0, -480.0, 7560.0, 7560.0];
/// The kinds that are drawn, checked and tried again.
const DRAWN: [MapKind; 7] = [
    MapKind::Delta,
    MapKind::Confluence,
    MapKind::RiverBend,
    MapKind::Coast,
    MapKind::Bay,
    MapKind::HillyCoast,
    MapKind::Peninsula,
];
const COASTS: [MapKind; 4] = [
    MapKind::Coast,
    MapKind::Bay,
    MapKind::HillyCoast,
    MapKind::Peninsula,
];

fn passes(kind: MapKind, seed: u64, k: u32) -> Result<(), &'static str> {
    let [cols, rows] = grid_size(MAP);
    let (heights, pieces) = attempt(kind, seed, k, MAP, cols, rows);
    check::playable(&heights, cols, rows, pieces)
}

/// What a player is promised of every map: `check::playable` says what.
#[test]
fn every_seed_makes_land_worth_playing_on() {
    for kind in DRAWN {
        for seed in 0..60 {
            let last = (0..TRIES).find(|&k| passes(kind, seed, k).is_ok());
            assert!(last.is_some_and(|k| k <= 3), "{kind:?} {seed}: {last:?}");
        }
    }
    let [cols, rows] = grid_size(MAP);
    for seed in 0..60 {
        let land = Land::new(MapKind::WideRiver, seed, MAP);
        let found = check::playable(&land.heights, cols, rows, 2);
        assert_eq!(found, Ok(()), "wide river {seed}");
    }
}

/// Seeds that fail end at the plain shape of their kind, which always passes.
#[test]
fn the_last_try_never_fails() {
    for kind in DRAWN {
        for seed in 0..40 {
            assert_eq!(passes(kind, seed, TRIES - 1), Ok(()), "{kind:?} {seed}");
        }
    }
}

/// `cargo test -p sim --release --lib many_seeds -- --ignored`, after changing a generator.
#[test]
#[ignore = "minutes in a debug build"]
fn many_seeds() {
    for kind in DRAWN {
        let tries: Vec<u32> = (0..3000)
            .map(|seed| (0..TRIES).find(|&k| passes(kind, seed, k).is_ok()).unwrap())
            .collect();
        let again = tries.iter().filter(|&&k| k > 0).count();
        let most = tries.iter().max();
        assert!(
            again < 150,
            "{kind:?}: {again} tried again, at most {most:?}"
        );
    }
}

/// Banks neither cross nor pinch: two places on them close together are close along them too.
#[test]
fn shores_are_whole_and_smooth() {
    for kind in MapKind::ALL.into_iter().skip(1) {
        for seed in 0..12 {
            let land = Land::new(kind, seed, MAP);
            // Every few points of each ring, with how far along it they are.
            let mut places: Vec<(usize, f32, f32, Point)> = Vec::new();
            for (r, ring) in land.rings.iter().enumerate() {
                let round: f32 = (0..ring.len())
                    .map(|i| dist(ring[i], ring[(i + 1) % ring.len()]))
                    .sum();
                let (mut along, mut last) = (0.0, f32::MIN);
                for (i, &p) in ring.iter().enumerate() {
                    if along - last > 12.0 {
                        places.push((r, along, round, p));
                        last = along;
                    }
                    along += dist(p, ring[(i + 1) % ring.len()]);
                }
            }
            places.sort_by(|a, b| a.3.0.total_cmp(&b.3.0));
            for (i, a) in places.iter().enumerate() {
                for b in places[i + 1..].iter().take_while(|b| b.3.0 - a.3.0 < 40.0) {
                    let gap = (a.1 - b.1).abs();
                    let near = a.0 == b.0 && gap.min(a.2 - gap) < 160.0;
                    assert!(
                        near || dist(a.3, b.3) > 40.0,
                        "{kind:?} {seed}: a pinch at {:?}",
                        a.3
                    );
                }
            }
        }
    }
}

#[test]
fn each_kind_looks_like_itself() {
    let middle = ((MAP[0] + MAP[2]) / 2.0, (MAP[1] + MAP[3]) / 2.0);
    for seed in 0..8 {
        let islands = |kind| Land::new(kind, seed, MAP).rings.len() - 1;
        assert_eq!(islands(MapKind::WideRiver), 0);
        assert_eq!(islands(MapKind::Confluence), 0);
        assert!((1..=2).contains(&islands(MapKind::RiverBend)), "{seed}");
        // The start is an island; the pieces past it reach the edge of the map.
        assert_eq!(islands(MapKind::Delta), 1, "{seed}");
        // From the middle, the river is this many of the four ways within `reach` metres.
        let ways = |kind, reach: f32| {
            let land = Land::new(kind, seed, MAP);
            [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)]
                .into_iter()
                .filter(|(x, y)| {
                    let far = (middle.0 + x * reach, middle.1 + y * reach);
                    !land.bridges(middle, far).is_empty()
                })
                .count()
        };
        assert_eq!(ways(MapKind::RiverBend, 1000.0), 3, "{seed}: a peninsula");
        assert_eq!(ways(MapKind::Confluence, 1000.0), 3, "{seed}: a point");
        assert!(ways(MapKind::Delta, 1000.0) >= 2, "{seed}");
        assert_eq!(ways(MapKind::WideRiver, 600.0), 1, "{seed}");
    }
}

#[test]
fn seeds_and_kinds_make_their_own_land_every_time() {
    let mut seen = BTreeSet::new();
    for kind in MapKind::ALL {
        for seed in 0..3 {
            let hash = |land: &Land| {
                let mut h = 0u64;
                land.hash_into(&mut |v| h = (h ^ v).wrapping_mul(0x0000_0100_0000_01b3));
                h
            };
            let land = Land::new(kind, seed, MAP);
            assert_eq!(hash(&land), hash(&Land::new(kind, seed, MAP)));
            assert_eq!(land.is_flat(), kind == MapKind::Flat);
            assert_eq!(seen.insert(hash(&land)), kind != MapKind::Flat || seed == 0);
        }
    }
    for kind in MapKind::ALL {
        assert_eq!(MapKind::from_u8(kind as u8), Some(kind));
    }
    assert_eq!(MapKind::from_u8(11), None);
}

/// The sea is near the town on every coast, a river is never taken for it, and only its shore
/// counts as seaside.
#[test]
fn only_coasts_have_a_sea() {
    let middle = ((MAP[0] + MAP[2]) / 2.0, (MAP[1] + MAP[3]) / 2.0);
    for kind in MapKind::ALL.into_iter().skip(1) {
        for seed in 0..12 {
            let land = Land::new(kind, seed, MAP);
            let coast = COASTS.contains(&kind);
            assert_eq!(land.by_the_sea(middle, 1100.0), coast, "{kind:?} {seed}");
            assert!(!land.by_the_sea(middle, 250.0), "{kind:?} {seed}");
            assert_eq!(
                land.has_hills(),
                matches!(kind, MapKind::Hills | MapKind::HillyCoast)
            );
        }
    }
}

/// Shoreline maps vary genuinely in shape and island placement across seeds.
#[test]
fn coast_shorelines_vary_across_seeds() {
    let middle = ((MAP[0] + MAP[2]) / 2.0, (MAP[1] + MAP[3]) / 2.0);
    for kind in COASTS {
        let mut nearest = Vec::new();
        let mut land_shares = Vec::new();
        for seed in 0..24 {
            let land = Land::new(kind, seed, MAP);
            let on = land.seashore(middle, 1100.0, 20.0).expect("seashore").0;
            nearest.push(dist(middle, on));
            let dry = land.heights.iter().filter(|&&h| h >= EDGE).count();
            land_shares.push(dry as f32 / land.heights.len() as f32);
        }
        let span = |vs: &[f32]| {
            vs.iter().copied().fold(f32::NEG_INFINITY, f32::max)
                - vs.iter().copied().fold(f32::INFINITY, f32::min)
        };
        assert!(
            span(&nearest) > 250.0,
            "{kind:?}: shore distance barely varies ({})",
            span(&nearest)
        );
        let mean = land_shares.iter().sum::<f32>() / land_shares.len() as f32;
        assert!(
            span(&land_shares) / mean > 0.08,
            "{kind:?}: land area barely varies ({} / {mean})",
            span(&land_shares)
        );
    }
}

/// A map smaller than the game's still gets land, whatever the promises are worth there.
#[test]
fn small_maps_do_not_fail() {
    for kind in DRAWN {
        assert!(!Land::new(kind, 1, [0.0, 0.0, 700.0, 500.0]).is_flat());
    }
}

/// Hills are hills, leave the river and the first streets alone, and are never too steep to build on.
#[test]
fn hills_rise_from_a_level_valley() {
    let [cols, rows] = grid_size(MAP);
    for seed in 0..40 {
        let hills = Land::new(MapKind::Hills, seed, MAP);
        let at = |i: u32, j: u32| f32::from(hills.heights[(j * cols + i) as usize].max(0)) / 100.0;
        let (mut top, mut steepest, mut level, mut gentle) = (0f32, 0f32, 0, 0);
        for j in 1..rows {
            for i in 1..cols {
                let h = at(i, j);
                top = top.max(h);
                let (dx, dy) = (h - at(i - 1, j), h - at(i, j - 1));
                steepest = steepest.max(dx.hypot(dy) / LAND_CELL);
                level += u32::from(h < 1.0);
                gentle += u32::from(dx.hypot(dy) / LAND_CELL < 0.12);
                let (x, y) = (i.abs_diff(cols / 2), j.abs_diff(rows / 2));
                let start = at(cols / 2, rows / 2);
                assert!(
                    x.max(y) > 10 || (h - start).abs() < 1.0,
                    "{seed}: a hill on the site"
                );
            }
        }
        let share = level as f32 / (cols * rows) as f32;
        // Level ground is little more than the valley floor, but most hills can be built up as they lie.
        assert!(share > 0.04, "{seed}: {share} level");
        let gentle = gentle as f32 / (cols * rows) as f32;
        assert!(gentle > 0.65, "{seed}: {gentle} gentle");
        assert!(top > 45.0, "{seed}: only {top} m high");
        assert!(steepest < 0.36, "{seed}: {steepest}");
    }
}

#[test]
fn a_road_uphill_is_slower_and_dearer_and_a_flat_map_has_neither() {
    let hills = Land::new(MapKind::Hills, 3, MAP);
    let line = |a, b| Shape {
        a,
        b,
        control: None,
    };
    let (mut low, mut high) = ((0.0, 0.0), (0.0, 0.0));
    for i in 0..200 {
        let p = (-400.0 + 39.0 * i as f32, 1200.0);
        if hills.height(p) > hills.height(high) {
            high = p;
        }
        if hills.height(p) < hills.height(low) {
            low = p;
        }
    }
    let rise = hills.height(high) - hills.height(low);
    let (up, down) = hills.climb(line(low, high));
    assert!(
        rise > 10.0 && (up - down - rise).abs() < 0.1,
        "{up} {down} {rise}"
    );
    assert!((hills.climb(line(high, low)).1 - up).abs() < 0.01);
    assert!(hills.slope_m(line(low, high)) >= 6.0 * f64::from(rise) - 0.1);
    let flat = Land::new(MapKind::River, 3, MAP);
    assert_eq!(flat.climb(line(low, high)), (0.0, 0.0));
    assert!(!flat.has_hills() && flat.heights().is_empty());
}

/// Without a river to drain to, water stands on the level ground in the middle and fills it.
#[test]
fn a_town_on_dry_mountains_can_leave_its_first_streets() {
    let [cols, rows] = grid_size(MAP);
    let settings = MapSettings {
        water: 0,
        shoreline: 0,
        lakes: 0,
        relief: 100,
        cliffs: 0,
        forest: 50,
        warmth: 50,
        lushness: 60,
    };
    for seed in [7, 11, 42] {
        let land = Land::made(Source::Custom { settings, seed }, MAP, false);
        let near = |k: u32, n: u32| k.abs_diff(n / 2) < 30;
        for j in (1..rows).filter(|j| near(*j, rows)) {
            for i in (1..cols).filter(|i| near(*i, cols)) {
                let at = |i: u32, j: u32| f32::from(land.heights[(j * cols + i) as usize]) / 100.0;
                let step = (at(i, j) - at(i - 1, j)).hypot(at(i, j) - at(i, j - 1));
                assert!(
                    step / LAND_CELL < CLIFF_GRADE,
                    "{seed}: a cliff at {i}, {j}"
                );
            }
        }
    }
}
