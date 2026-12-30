//! Dynamic map generator driven by `MapSettings` (ADR 0102): rivers, coasts, lakes, hills and cliffs.
//! Only adds, multiplies, divides and takes square roots, so every machine builds the same map.

use super::canvas::{Canvas, Pull, dist, smooth};
use super::climate::MapSettings;
use super::{BRINK, EDGE, LAND_CELL, check, coasts, courses, river, slopes};
use crate::block::Rect;
use crate::geometry::Point;
use crate::rng::{Rng, mix};

const SITE_RADIUS: f32 = 250.0;
const LAKE_SITE_CLEAR: f32 = 640.0;
/// Land between a lake and the sea, metres.
const LAKE_SEA_CLEAR: f32 = 100.0;

/// Heights in centimetres on a `cols` × `rows` grid for a custom map.
/// Returns empty only when the map has no water, no shoreline, no lakes, no relief and no cliffs.
pub(super) fn heights(
    settings: MapSettings,
    seed: u64,
    bounds: Rect,
    cols: u32,
    rows: u32,
) -> Vec<i16> {
    let s = settings.clamped();
    let has_water = s.water > 0 || s.shoreline > 0 || s.lakes > 0;
    let has_relief = s.relief > 0 || s.cliffs > 0;
    if !has_water && !has_relief {
        return Vec::new();
    }

    let mut heights = if !has_water {
        vec![0i16; cols as usize * rows as usize]
    } else {
        carve_water(s, seed, bounds, cols, rows)
    };

    if has_relief {
        slopes::raise_custom(seed, &mut heights, cols, rows, s.relief, s.cliffs);
    }
    heights
}

fn carve_water(s: MapSettings, seed: u64, bounds: Rect, cols: u32, rows: u32) -> Vec<i16> {
    let tries = 8u32;
    for k in 0..tries {
        let stream = 0x6375_7374_6f6d + (u64::from(k) << 40);
        let mut rng = Rng::new(mix(seed, stream));
        let loose = 1.0 - k as f32 / (tries - 1) as f32;
        let (out, whole) = attempt_water(s, &mut rng, loose, bounds, cols, rows);
        if k + 1 == tries || (whole && site_dry(&out, cols as usize, rows as usize)) {
            return out;
        }
    }
    unreachable!("the last try returns")
}

/// The heights, and whether the coast, if there is one, is what `check` asks of any map.
fn attempt_water(
    s: MapSettings,
    rng: &mut Rng,
    loose: f32,
    bounds: Rect,
    cols: u32,
    rows: u32,
) -> (Vec<i16>, bool) {
    let mut canvas = Canvas::new(bounds, cols, rows, rng.below(8));
    let mut whole = true;

    // 1. Shoreline / sea (deep bed).
    if s.shoreline > 0 {
        let plan = if s.shoreline <= 35 {
            coasts::open(rng, loose)
        } else if s.shoreline <= 70 {
            if s.water >= 25 {
                coasts::bay(rng, loose)
            } else {
                coasts::cove(rng, loose)
            }
        } else {
            coasts::peninsula(rng, loose)
        };
        let scale = 0.65 + (f32::from(s.water) / 100.0) * 0.7;
        let pieces = canvas.draw(&plan, rng, loose, (s.water >= 20).then_some(scale));
        whole = check::playable(&canvas.heights(), cols, rows, pieces).is_ok();
    } else if s.water > 0 {
        // 2. Landlocked rivers scaled by water %.
        if s.water < 32 {
            // Single meandering river.
            let mut out = river::heights(
                mix(rng.next_u64(), 0x7269_7665),
                bounds,
                cols,
                rows,
                &river::PLAIN,
            );
            // If lakes are also requested, merge them into a canvas below.
            if s.lakes == 0 {
                return (out, whole);
            }
            // Otherwise carve lakes directly into `out`.
            let lake_heights = carve_lakes_only(s, rng, bounds, cols, rows);
            for (h, lh) in out.iter_mut().zip(lake_heights) {
                *h = (*h).min(lh);
            }
            return (out, whole);
        }
        let plan = if s.water < 58 {
            if rng.below(2) == 0 {
                courses::confluence(rng, loose)
            } else {
                courses::bend(rng, loose)
            }
        } else {
            courses::delta(rng, loose)
        };
        let scale = 0.65 + (f32::from(s.water) / 100.0) * 0.65;
        for course in &plan.rivers {
            let scaled: Vec<Pull> = course.iter().map(|&(p, w)| (p, w * scale)).collect();
            canvas.river(&scaled);
        }
        for island in &plan.islands {
            canvas.island(island);
        }
    }

    // 3. Inland freshwater lakes.
    if s.lakes > 0 {
        place_lakes(&mut canvas, s, rng, bounds);
    }

    (canvas.heights(), whole)
}

fn carve_lakes_only(s: MapSettings, rng: &mut Rng, bounds: Rect, cols: u32, rows: u32) -> Vec<i16> {
    let mut canvas = Canvas::new(bounds, cols, rows, rng.below(8));
    place_lakes(&mut canvas, s, rng, bounds);
    canvas.heights()
}

/// Carve 1 to 6 organic freshwater lakes away from the central starting site.
fn place_lakes(canvas: &mut Canvas, s: MapSettings, rng: &mut Rng, bounds: Rect) {
    let half_w = (bounds[2] - bounds[0]) * 0.5;
    let half_h = (bounds[3] - bounds[1]) * 0.5;
    let reach = half_w.min(half_h) - 420.0;
    if reach <= LAKE_SITE_CLEAR {
        return;
    }
    let count = 1 + (usize::from(s.lakes) * 5) / 100;
    let size_mul = 0.7 + (f32::from(s.lakes) / 100.0) * 0.65 + (f32::from(s.water) / 100.0) * 0.35;
    let mut centres: Vec<(Point, f32)> = Vec::with_capacity(count);

    for _ in 0..count {
        for _ in 0..16 {
            let x = rng.range(-reach, reach);
            let y = rng.range(-reach, reach);
            let r = rng.range(120.0, 240.0) * size_mul;
            let p = (x, y);
            // Keep the central starting site clear of lakes.
            if dist(p, (0.0, 0.0)) < LAKE_SITE_CLEAR + r {
                continue;
            }
            // Keep lakes from stacking completely on top of each other.
            if centres.iter().any(|&(c, cr)| dist(p, c) < (r + cr) * 0.75) {
                continue;
            }
            // Nor so near the sea, anywhere along them, that only a strip of land is left between.
            let lake = organic_lake(rng, p, r);
            let by_sea = |&(p, half): &Pull| canvas.sea_within(p, half + LAKE_SEA_CLEAR);
            if smooth(&lake).iter().step_by(3).any(by_sea) {
                continue;
            }
            centres.push((p, r));
            canvas.river(&lake);
            // Large lakes occasionally get a small wooded island.
            if r > 260.0 && rng.below(3) == 0 {
                let ir = r * rng.range(0.24, 0.34);
                let island = vec![
                    ((p.0 - ir * 0.4, p.1 - ir * 0.2), ir * 0.7),
                    ((p.0 + ir * 0.4, p.1 + ir * 0.2), ir * 0.7),
                ];
                canvas.island(&island);
            }
            break;
        }
    }
}

/// An organic 3-point lake lobe around `centre` with approximate radius `r`.
fn organic_lake(rng: &mut Rng, centre: Point, r: f32) -> Vec<Pull> {
    let tilt = rng.range(-2.0, 2.0);
    let norm = (1.0 + tilt * tilt).sqrt();
    let (dx, dy) = if rng.below(2) == 0 {
        (1.0 / norm, tilt / norm)
    } else {
        (tilt / norm, 1.0 / norm)
    };
    let (px, py) = (-dy, dx);
    let len = r * rng.range(0.55, 1.15);
    let mid = r * rng.range(0.65, 0.95);
    let end_a = mid * rng.range(0.55, 0.85);
    let end_b = mid * rng.range(0.55, 0.85);
    let bend = rng.range(-r * 0.35, r * 0.35);
    vec![
        (
            (
                centre.0 - dx * len + px * bend,
                centre.1 - dy * len + py * bend,
            ),
            end_a,
        ),
        (
            (centre.0 - px * bend * 0.35, centre.1 - py * bend * 0.35),
            mid,
        ),
        (
            (
                centre.0 + dx * len + px * bend,
                centre.1 + dy * len + py * bend,
            ),
            end_b,
        ),
    ]
}

/// Check that the central starting site is dry and that at least 10% of the map is dry land,
/// which a peninsula has to spare.
fn site_dry(heights: &[i16], cols: usize, rows: usize) -> bool {
    let (ci, cj) = (cols / 2, rows / 2);
    let r = (SITE_RADIUS / LAND_CELL) as usize;
    if ci < r || cj < r {
        return true;
    }
    let centre_ok =
        (cj - r..=cj + r).all(|j| (ci - r..=ci + r).all(|i| heights[j * cols + i] >= BRINK));
    if !centre_ok {
        return false;
    }
    let dry = heights.iter().filter(|&&h| h >= EDGE).count();
    dry * 10 >= heights.len()
}
