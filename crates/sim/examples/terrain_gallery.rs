//! PROTOTYPE pictures and measurements for docs/explorations/realistic-terrain.md: today's land
//! beside land worn by rivers, from the same water and seed.
//!   cargo run --release -p sim --example terrain_gallery -- /tmp/terrain-realism [variant …]
#![allow(clippy::disallowed_methods, clippy::print_stdout)]
use std::time::Instant;

use sim::land::prototype::{Made, Recipe, raise};
use sim::land::{CLIFF_GRADE, Land, MapKind, MapSettings};
use sim::{Config, World};

/// Chosen before any picture was made.
const SEEDS: [u64; 4] = [3, 7, 11, 42];
/// Streets each way the game's map is made for, which makes it 8 km wide.
const SIZE: u32 = 60;

fn settings(water: u8, lakes: u8, relief: u8, cliffs: u8, climate: [u8; 3]) -> MapSettings {
    let [forest, warmth, lushness] = climate;
    MapSettings {
        water,
        shoreline: 0,
        lakes,
        relief,
        cliffs,
        forest,
        warmth,
        lushness,
    }
}

/// Today's world of each sort, as the New Town screen's presets make it.
fn old(name: &str, seed: u64) -> World {
    let cfg = Config {
        seed,
        ..Config::default()
    };
    match name {
        "rolling" => World::on_map(MapKind::Hills, cfg, SIZE, SIZE),
        "coast" => World::on_map(MapKind::HillyCoast, cfg, SIZE, SIZE),
        "alpine" => World::on_custom(settings(35, 60, 90, 70, [85, 12, 70]), cfg, SIZE, SIZE),
        _ => World::on_custom(settings(22, 15, 60, 80, [5, 92, 8]), cfg, SIZE, SIZE),
    }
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
    let h = land.heights();
    let w = c + 1;
    let pits = (1..r)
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
        "desert" => ([0.86, 0.73, 0.52], [0.80, 0.56, 0.38], [0.62, 0.36, 0.24]),
        "alpine" => ([0.55, 0.64, 0.46], [0.66, 0.68, 0.62], [0.50, 0.49, 0.48]),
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
    for r in 0..hgt {
        for c in 0..w {
            let p = (
                part[0] + (c as f32 + 0.5) * px,
                part[1] + (r as f32 + 0.5) * px,
            );
            let rgb = if land.in_river(p) {
                [0.36, 0.56, 0.70]
            } else {
                let at = |dx: f32, dy: f32| land.height((p.0 + dx, p.1 + dy));
                let (gx, gy) = (
                    (at(8.0, 0.0) - at(-8.0, 0.0)) / 16.0,
                    (at(0.0, 8.0) - at(0.0, -8.0)) / 16.0,
                );
                let (gx, gy) = (gx * 2.2, gy * 2.2);
                let l = (gx * 0.6 - gy * 0.6 + 0.62) / (1.0 + gx * gx + gy * gy).sqrt();
                let light = 0.35 + 1.05 * l.max(0.0);
                tint(name, at(0.0, 0.0), land.slope(p)).map(|v| v * light)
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

fn save(dir: &str, file: &str, name: &str, land: &Land) {
    let e = land.edges();
    bmp(
        &format!("{dir}/{file}.bmp"),
        shade(name, land, [e[0], e[1], e[2], e[3]], 16.0),
    );
}

fn row(name: &str, seed: u64, which: &str, ms: f64, land: &Land) {
    let f = measure(land);
    println!(
        "{name},{seed},{which},{ms:.0},{:.1},{:.1},{:.2},{:.3},{:.2},{:.0},{},{}",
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
    let dir = args.first().map_or("/tmp/terrain-realism", String::as_str);
    let only: Vec<&str> = args.iter().skip(1).map(String::as_str).collect();
    std::fs::create_dir_all(dir).expect("make folder");
    println!(
        "map,seed,which,ms,buildable%,gentle%,start_km2,median_slope,p95_slope,top_m,pits,dry_cells"
    );
    for recipe in [
        Recipe::ROLLING,
        Recipe::ALPINE,
        Recipe::DESERT,
        Recipe::COAST,
    ] {
        let name = recipe.name;
        if !only.is_empty() && !only.contains(&name) {
            continue;
        }
        for seed in SEEDS {
            let (world, ms) = time(|| old(name, seed));
            row(name, seed, "old", ms, &world.land);
            save(dir, &format!("{name}-{seed}-old"), name, &world.land);
            let (made, ms): (Made, f64) = time(|| raise(&world.land, seed, &recipe, 5));
            row(name, seed, "new", ms, &made.land);
            save(dir, &format!("{name}-{seed}-new"), name, &made.land);
            save(
                dir,
                &format!("{name}-{seed}-wide"),
                name,
                &made.wide(5000.0),
            );
            // The same land without soil creep, and with rain on top.
            let bare = Recipe {
                creep: 0.0,
                soften: 0.0,
                ..recipe
            };
            let rained = Recipe {
                drops: 200_000,
                ..recipe
            };
            for (which, recipe) in [("bare", bare), ("rain", rained)] {
                let (made, ms) = time(|| raise(&world.land, seed, &recipe, 5));
                row(name, seed, which, ms, &made.land);
                save(dir, &format!("{name}-{seed}-{which}"), name, &made.land);
            }
            let (_, ms) = time(|| raise(&world.land, seed, &recipe, 3));
            println!("# preview of {name} {seed}: {ms:.0} ms");
        }
    }
}
