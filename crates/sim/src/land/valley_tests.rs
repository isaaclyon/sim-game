//! What ADR 0105 promises: rivers lie in valleys, streams run down into them, and there is room to build.

use super::*;
use crate::geometry::{dist, lerp, project};
use crate::rng::Rng;
use crate::{Config, World};

const SEEDS: std::ops::Range<u64> = 1..9;

fn world(kind: MapKind, seed: u64) -> World {
    let cfg = Config {
        seed,
        ..Config::default()
    };
    World::on_map(kind, cfg, 60, 60)
}

fn custom(v: [u8; 8], seed: u64) -> World {
    let [
        water,
        shoreline,
        lakes,
        relief,
        cliffs,
        forest,
        warmth,
        lushness,
    ] = v;
    let settings = MapSettings {
        water,
        shoreline,
        lakes,
        relief,
        cliffs,
        forest,
        warmth,
        lushness,
    };
    let cfg = Config {
        seed,
        ..Config::default()
    };
    World::on_custom(settings, cfg, 60, 60)
}

/// `[x, y, half]` per point of each stream.
fn streams(land: &Land) -> Vec<Vec<[f32; 3]>> {
    let mut data = Vec::new();
    land.write_streams(&mut data);
    let mut out = Vec::new();
    let mut k = 0;
    while k < data.len() {
        let n = data[k] as usize;
        let points = &data[k + 1..=k + 3 * n];
        out.push(points.chunks(3).map(|p| [p[0], p[1], p[2]]).collect());
        k += 3 * n + 1;
    }
    out
}

fn on_map(land: &Land, p: Point) -> bool {
    let e = land.edges();
    p.0 > e[0] + 20.0 && p.1 > e[1] + 20.0 && p.0 < e[2] - 20.0 && p.1 < e[3] - 20.0
}

#[test]
fn the_river_runs_through_the_low_ground() {
    let mut lower = 0;
    for seed in SEEDS {
        let world = world(MapKind::Hills, seed);
        let land = &world.land;
        let e = land.edges();
        let (mut all, mut near) = ((0.0, 0), (0.0, 0));
        for j in 1..70 {
            for i in 1..70 {
                let p = (
                    e[0] + (e[2] - e[0]) * i as f32 / 70.0,
                    e[1] + (e[3] - e[1]) * j as f32 / 70.0,
                );
                let h = land.height(p);
                all = (all.0 + h, all.1 + 1);
                let wet = |r: f32| {
                    [(r, 0.0), (-r, 0.0), (0.0, r), (0.0, -r)]
                        .iter()
                        .any(|d| land.in_river((p.0 + d.0, p.1 + d.1)))
                };
                if wet(120.0) {
                    assert!(h < 25.0, "seed {seed}: {h} m beside the river at {p:?}");
                }
                if wet(500.0) {
                    near = (near.0 + h, near.1 + 1);
                }
            }
        }
        lower += usize::from(near.0 / near.1 as f32 <= 0.5 * all.0 / all.1 as f32);
    }
    assert!(lower >= 7, "in a valley of its own on {lower} of 8");
}

#[test]
fn streams_run_downhill_into_water() {
    let mut all = 0;
    for seed in SEEDS.take(4) {
        for world in [
            world(MapKind::Hills, seed),
            world(MapKind::HillyCoast, seed),
            custom([35, 0, 60, 90, 70, 85, 12, 70], seed),
        ] {
            let land = &world.land;
            let lines = streams(land);
            for line in &lines {
                let on: Vec<&[f32; 3]> =
                    line.iter().filter(|p| on_map(land, (p[0], p[1]))).collect();
                if on.len() < line.len() {
                    continue;
                }
                all += 1;
                let mut least = f32::INFINITY;
                for p in on {
                    // It winds a little beside the bottom it was found at, which is a cell wide.
                    let h = land.height((p[0], p[1]));
                    assert!(
                        h < least + 6.0,
                        "seed {seed}: up from {least} to {h} at {p:?}"
                    );
                    least = least.min(h);
                }
                let end = line[line.len() - 1];
                let joins = lines.iter().filter(|o| !std::ptr::eq(*o, line)).any(|o| {
                    o.windows(2).any(|w| {
                        let (a, b) = ((w[0][0], w[0][1]), (w[1][0], w[1][1]));
                        {
                            let q = lerp(a, b, project(a, b, (end[0], end[1])));
                            (q.0 - end[0]).abs() + (q.1 - end[1]).abs() < 50.0
                        }
                    })
                });
                let wet = (-2..=2).any(|i| {
                    (-2..=2).any(|j| {
                        land.in_river((end[0] + i as f32 * 12.0, end[1] + j as f32 * 12.0))
                    })
                });
                assert!(wet || joins, "seed {seed}: ends on dry land at {end:?}");
            }
        }
    }
    assert!(all > 60, "{all} streams");
}

#[test]
fn hills_leave_room_to_build() {
    let gentle = |world: &World| {
        let land = &world.land;
        let e = land.edges();
        let mut rng = Rng::new(3);
        let (mut good, mut all) = (0, 0);
        while all < 4000 {
            let p = (rng.range(e[0], e[2]), rng.range(e[1], e[3]));
            if land.in_river(p) || !on_map(land, p) {
                continue;
            }
            let at = |x: f32, y: f32| land.height((p.0 + x, p.1 + y));
            let (x, y) = (
                at(16.0, 0.0) - at(-16.0, 0.0),
                at(0.0, 16.0) - at(0.0, -16.0),
            );
            good += usize::from((x * x + y * y).sqrt() < 0.12 * 32.0);
            all += 1;
        }
        good as f32 / all as f32
    };
    for (kind, least) in [(MapKind::Hills, 0.86), (MapKind::HillyCoast, 0.80)] {
        let all: Vec<f32> = SEEDS.map(|seed| gentle(&world(kind, seed))).collect();
        let mean = all.iter().sum::<f32>() / all.len() as f32;
        assert!(mean > least, "{kind:?}: {all:?}");
        assert!(all.iter().all(|&g| g > 0.70), "{kind:?}: {all:?}");
    }
    let level = world(MapKind::River, 5);
    assert_eq!(level.land.heights().len(), 0);
}

#[test]
fn a_flat_map_has_no_streams_and_a_river_map_does() {
    assert!(streams(&world(MapKind::Flat, 1).land).is_empty());
    assert!(!streams(&world(MapKind::River, 1).land).is_empty());
}

/// Where one leaves its grid the next may have none: it narrows to nothing there, and so do all where
/// they rise (ADR 0105).
#[test]
fn no_stream_stops_short() {
    for world in [
        custom([22, 0, 15, 60, 80, 5, 92, 8], 7),
        world(MapKind::Hills, 7),
    ] {
        let land = &world.land;
        let lines = streams(land);
        let edges = land.edges();
        for (n, line) in lines.iter().enumerate() {
            let end = line[line.len() - 1];
            let past = [edges[0] - end[0], end[0] - edges[2]].into_iter();
            let past = past.chain([edges[1] - end[1], end[1] - edges[3]]);
            // The page draws none farther out.
            if past.fold(0.0, f32::max) > 1500.0 || end[2] < 0.3 {
                continue;
            }
            let p = (end[0], end[1]);
            let joins = (lines.iter().enumerate()).any(|(k, o)| {
                k != n
                    && o.windows(2).any(|w| {
                        let (a, b) = ((w[0][0], w[0][1]), (w[1][0], w[1][1]));
                        dist(lerp(a, b, project(a, b, p)), p) < 5.0
                    })
            });
            assert!(joins || land.wet_anywhere(p, 40.0), "ends at {end:?}");
        }
    }
}
