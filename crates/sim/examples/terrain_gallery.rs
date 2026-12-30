//! Pictures and measurements of the land the generator makes (ADR 0103), for tuning it.
//!   cargo run --release -p sim --example terrain_gallery -- <folder> [map …]
#![allow(clippy::disallowed_methods, clippy::print_stdout)]
use std::time::Instant;

use sim::land::{CLIFF_GRADE, Land, MapKind, MapSettings, Source};
use sim::{Config, World};

const SEEDS: [u64; 4] = [3, 7, 11, 42];
/// Streets each way the game's map is made for, which makes it 8 km wide.
const SIZE: u32 = 60;
const MAPS: [&str; 10] = [
    "rolling",
    "coast",
    "alpine",
    "desert",
    "mix",
    "low",
    "highest",
    "cliffs",
    "mesa-coast",
    "river",
];

fn source(name: &str, seed: u64) -> Source {
    let custom = |[
        water,
        shoreline,
        lakes,
        relief,
        cliffs,
        forest,
        warmth,
        lushness,
    ]: [u8; 8]| {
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
        Source::Custom { settings, seed }
    };
    match name {
        "rolling" => Source::Kind {
            kind: MapKind::Hills,
            seed,
        },
        "coast" => Source::Kind {
            kind: MapKind::HillyCoast,
            seed,
        },
        "river" => Source::Kind {
            kind: MapKind::River,
            seed,
        },
        // The New Town screen's presets, then mixes and extremes.
        "alpine" => custom([35, 0, 60, 90, 70, 85, 12, 70]),
        "desert" => custom([22, 0, 15, 60, 80, 5, 92, 8]),
        "mix" => custom([40, 30, 40, 55, 40, 50, 60, 35]),
        "low" => custom([20, 0, 0, 10, 0, 50, 50, 60]),
        "highest" => custom([0, 0, 0, 100, 0, 50, 50, 60]),
        "cliffs" => custom([50, 90, 0, 100, 100, 50, 30, 60]),
        _ => custom([30, 50, 20, 40, 60, 10, 80, 20]),
    }
}

fn made(source: Source, rough: bool) -> Land {
    World::land_for(source, Config::default(), SIZE, SIZE, rough)
}

struct Facts {
    dry: usize,
    buildable: f32,
    gentle: f32,
    start: f32,
    median: f32,
    steep: f32,
    top: f32,
    pits: usize,
}

/// Every 16 m of the map, asked as the game asks: is it dry, and how steep.
fn measure(land: &Land) -> Facts {
    let e = land.edges();
    let (c, r) = (
        ((e[2] - e[0]) / 16.0) as usize,
        ((e[3] - e[1]) / 16.0) as usize,
    );
    let at = |k: usize| {
        (
            e[0] + 16.0 * (k % c) as f32 + 8.0,
            e[1] + 16.0 * (k / c) as f32 + 8.0,
        )
    };
    // Both triangles of a cell.
    let slope = |k: usize| {
        let (x, y) = at(k);
        land.slope((x + 3.0, y - 3.0))
            .max(land.slope((x - 3.0, y + 3.0)))
    };
    let dry: Vec<bool> = (0..c * r).map(|k| !land.in_river(at(k))).collect();
    let mut slopes: Vec<f32> = (0..c * r).filter(|&k| dry[k]).map(slope).collect();
    let ok: Vec<bool> = (0..c * r)
        .map(|k| dry[k] && slope(k) < CLIFF_GRADE)
        .collect();
    let mut seen = vec![false; c * r];
    let mut open = vec![r / 2 * c + c / 2];
    let mut start = 0;
    while let Some(k) = open.pop() {
        if seen[k] || !ok[k] {
            continue;
        }
        seen[k] = true;
        start += 1;
        let (i, j) = (k % c, k / c);
        open.extend(
            [
                (i > 0, k.wrapping_sub(1)),
                (i + 1 < c, k + 1),
                (j > 0, k.wrapping_sub(c)),
                (j + 1 < r, k + c),
            ]
            .iter()
            .filter(|(on, _)| *on)
            .map(|(_, k)| *k),
        );
    }
    slopes.sort_by(f32::total_cmp);
    let n = slopes.len();
    // Empty on a level map.
    let h = land.heights();
    let w = c + 1;
    let pits = (1..if h.is_empty() { 1 } else { r })
        .flat_map(|j| (1..c).map(move |i| j * w + i))
        .filter(|&k| {
            h[k] > 0
                && [1, w, w + 1, w - 1]
                    .iter()
                    .all(|d| h[k - d] > h[k] && h[k + d] > h[k])
        })
        .count();
    Facts {
        dry: n,
        buildable: ok.iter().filter(|o| **o).count() as f32 / n as f32,
        gentle: slopes.iter().filter(|s| **s < 0.12).count() as f32 / n as f32,
        start: start as f32 * 256.0 / 1e6,
        median: slopes[n / 2],
        steep: slopes[n * 95 / 100],
        top: h.iter().copied().max().unwrap_or(0) as f32 / 100.0,
        pits,
    }
}

type Rgb = [f32; 3];

fn tint(name: &str, h: f32, slope: f32) -> Rgb {
    let mix = |a: Rgb, b: Rgb, t: f32| [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t.clamp(0.0, 1.0));
    let (low, high, rock) = match name {
        "desert" | "mesa-coast" => ([0.86, 0.73, 0.52], [0.80, 0.56, 0.38], [0.62, 0.36, 0.24]),
        "alpine" | "cliffs" => ([0.55, 0.64, 0.46], [0.66, 0.68, 0.62], [0.50, 0.49, 0.48]),
        _ => ([0.60, 0.70, 0.45], [0.70, 0.70, 0.52], [0.55, 0.52, 0.46]),
    };
    let mut c = mix(low, high, h / 110.0);
    if name == "alpine" {
        c = mix(c, [0.96, 0.97, 1.0], (h - 85.0) / 35.0);
    }
    if slope >= CLIFF_GRADE {
        mix(c, rock, 0.75)
    } else {
        c
    }
}

/// Shaded relief lit from the upper left, `zoom` pixels a grid point, north up.
fn shade(name: &str, land: &Land, part: [f32; 4], px: f32) -> (usize, usize, Vec<u8>) {
    let (w, hgt) = (
        ((part[2] - part[0]) / px) as usize,
        ((part[3] - part[1]) / px) as usize,
    );
    let mut out = Vec::with_capacity(w * hgt * 3);
    let edges = land.edges();
    for r in 0..hgt {
        for c in 0..w {
            let p = (
                part[0] + (c as f32 + 0.5) * px,
                part[1] + (r as f32 + 0.5) * px,
            );
            let on_map = p.0 >= edges[0] && p.1 >= edges[1] && p.0 <= edges[2] && p.1 <= edges[3];
            let wet = if on_map {
                land.in_river(p)
            } else {
                land.height_anywhere(p) <= 0.0
            };
            let rgb = if wet {
                [0.36, 0.56, 0.70]
            } else {
                let at = |dx: f32, dy: f32| land.height_anywhere((p.0 + dx, p.1 + dy));
                let (gx, gy) = (
                    (at(8.0, 0.0) - at(-8.0, 0.0)) / 16.0,
                    (at(0.0, 8.0) - at(0.0, -8.0)) / 16.0,
                );
                let (gx, gy) = (gx * 2.2, gy * 2.2);
                let l = (gx * 0.6 - gy * 0.6 + 0.62) / (1.0 + gx * gx + gy * gy).sqrt();
                let light = 0.35 + 1.05 * l.max(0.0);
                tint(name, at(0.0, 0.0), (gx * gx + gy * gy).sqrt() / 2.2).map(|v| v * light)
            };
            // BMP wants blue first; its rows go up, as the sim's y does.
            out.extend([2, 1, 0].map(|i| (rgb[i] * 255.0).clamp(0.0, 255.0) as u8));
        }
    }
    (w, hgt, out)
}

fn bmp(path: &str, (w, h, rgb): (usize, usize, Vec<u8>)) {
    let pad = (4 - w * 3 % 4) % 4;
    let size = 54 + (w * 3 + pad) * h;
    let mut out = b"BM".to_vec();
    for v in [
        size as u32,
        0,
        54,
        40,
        w as u32,
        h as u32,
        0x18_0001,
        0,
        0,
        0,
        0,
        0,
        0,
    ] {
        out.extend(v.to_le_bytes());
    }
    for row in rgb.chunks_exact(w * 3) {
        out.extend(row);
        out.extend(std::iter::repeat_n(0, pad));
    }
    std::fs::write(path, out).expect("write picture");
}

fn row(name: &str, seed: u64, ms: f64, rough: f64, land: &Land) {
    let f = measure(land);
    println!(
        "{name},{seed},{ms:.0},{rough:.0},{:.1},{:.1},{:.2},{:.3},{:.2},{:.0},{},{}",
        f.buildable * 100.0,
        f.gentle * 100.0,
        f.start,
        f.median,
        f.steep,
        f.top,
        f.pits,
        f.dry
    );
}

fn time<T>(make: impl Fn() -> T) -> (T, f64) {
    let start = Instant::now();
    let out = make();
    (out, start.elapsed().as_secs_f64() * 1000.0)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let dir = args.first().map_or("/tmp/terrain", String::as_str);
    std::fs::create_dir_all(dir).expect("make folder");
    println!(
        "map,seed,ms,rough_ms,buildable%,gentle%,start_km2,median_slope,p95_slope,top_m,pits,dry_cells"
    );
    for name in MAPS {
        if args.len() > 1 && !args[1..].iter().any(|a| a == name) {
            continue;
        }
        for seed in SEEDS {
            let source = source(name, seed);
            let (land, ms) = time(|| made(source, false));

            let (sketch, rough) = time(|| made(source, true));
            row(name, seed, ms, rough, &land);
            let e = land.edges();
            let part = [e[0], e[1], e[2], e[3]];
            bmp(
                &format!("{dir}/{name}-{seed}.bmp"),
                shade(name, &land, part, 16.0),
            );
            bmp(
                &format!("{dir}/{name}-{seed}-rough.bmp"),
                shade(name, &sketch, part, 16.0),
            );
            let wide = [e[0] - 9000.0, e[1] - 9000.0, e[2] + 9000.0, e[3] + 9000.0];
            bmp(
                &format!("{dir}/{name}-{seed}-wide.bmp"),
                shade(name, &land, wide, 32.0),
            );
        }
    }
}
