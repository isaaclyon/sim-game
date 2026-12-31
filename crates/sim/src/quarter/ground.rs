//! The ground a quarter may take: the player's outline without water, cliffs, the road from outside
//! and parts too narrow for a block.

use std::collections::VecDeque;

use super::draft::Draft;
use super::ring::{self, area, off, simplified_ring, towards};
use super::{MAX_AREA, MAX_CORNERS, MIN_AREA, QuarterRefusal};
use crate::block::{Blocks, Rect};
use crate::geometry::{Point, dist, lerp};
use crate::poly::{self, Ring};
use crate::road::RoadClass;

/// Side of the squares the ground is looked at in, metres.
const CELL: f32 = 8.0;
/// Room for a road and its bank between a quarter and water or a cliff, metres.
const BANK: f32 = 15.0;
/// How far a quarter keeps from the road from outside, which nothing may face.
const HIGHWAY: f32 = 42.0;
/// Ground nowhere this far from its edge is too narrow for a block between two streets.
const WAIST: f32 = 30.0;
/// Corners sharper than this cosine (about 65°) are cut off where the ground is `BLUNT` metres wide.
const SHARP_COS: f32 = 0.42;
const BLUNT: f32 = 52.0;
/// The least ground a street goes round, square metres.
const LEAST: f32 = MIN_AREA * 0.8;

/// The outline as one counter-clockwise ring, if the sim takes it. Where it crosses itself, the
/// outer edge counts.
pub(super) fn outline(points: &[Point]) -> Result<Vec<Point>, QuarterRefusal> {
    let on_map = |p: &Point| {
        p.0.is_finite() && p.1.is_finite() && p.0.abs() <= 100_000.0 && p.1.abs() <= 100_000.0
    };
    if !(3..=MAX_CORNERS).contains(&points.len()) || !points.iter().all(on_map) {
        return Err(QuarterRefusal::Outline);
    }
    let mut ring = poly::ring(points.iter().copied());
    if poly::area(&ring) < 0.0 {
        ring.reverse();
    }
    let Some(ring) = largest(poly::union(&[ring], &[])) else {
        return Err(QuarterRefusal::Small);
    };
    match area(&ring) {
        a if a < MIN_AREA => Err(QuarterRefusal::Small),
        a if a > MAX_AREA => Err(QuarterRefusal::Large),
        _ => Ok(ring),
    }
}

/// The outsides of some areas, the largest first.
fn outsides(areas: Vec<poly::Area>) -> Vec<Vec<Point>> {
    let mut out: Vec<Vec<Point>> = (areas.into_iter())
        .map(|a| a[0].iter().map(|&p| poly::to_point(p)).collect())
        .collect();
    out.sort_by(|a, b| area(b).total_cmp(&area(a)));
    out
}

fn largest(areas: Vec<poly::Area>) -> Option<Vec<Point>> {
    outsides(areas).into_iter().next()
}

/// `[x0, y0, x1, y1]` per run of `on` in a row of cells, as rings.
fn runs(on: &[bool], cols: usize, at: impl Fn(usize, usize) -> Point) -> Vec<Ring> {
    let mut out = Vec::new();
    for (r, row) in on.chunks(cols).enumerate() {
        let mut from = None;
        for c in 0..=cols {
            match (from, row.get(c) == Some(&true)) {
                (None, true) => from = Some(c),
                (Some(f), false) => {
                    let (a, b) = (at(f, r), at(c, r + 1));
                    out.push(poly::ring([a, (b.0, a.1), b, (a.0, b.1)]));
                    from = None;
                }
                _ => {}
            }
        }
    }
    out
}

/// Metres, in steps of a cell, from each cell to the nearest `on`; diagonals count as 1.4.
fn reach(on: &[bool], cols: usize) -> Vec<f32> {
    let rows = on.len() / cols;
    let mut d: Vec<f32> = on.iter().map(|&o| if o { 0.0 } else { f32::MAX }).collect();
    let mut pass = |cells: &mut dyn Iterator<Item = (usize, usize)>, way: [(isize, isize); 4]| {
        for (r, c) in cells {
            for (dr, dc) in way {
                let (nr, nc) = (r as isize + dr, c as isize + dc);
                if nr < 0 || nc < 0 || nr >= rows as isize || nc >= cols as isize {
                    continue;
                }
                let step = if dr != 0 && dc != 0 { 1.4 } else { 1.0 } * CELL;
                let from = d[nr as usize * cols + nc as usize];
                let cell = &mut d[r * cols + c];
                *cell = cell.min(from + step);
            }
        }
    };
    let ahead = (0..rows).flat_map(|r| (0..cols).map(move |c| (r, c)));
    let back = (0..rows)
        .rev()
        .flat_map(|r| (0..cols).rev().map(move |c| (r, c)));
    pass(&mut { ahead }, [(0, -1), (-1, 0), (-1, -1), (-1, 1)]);
    pass(&mut { back }, [(0, 1), (1, 0), (1, 1), (1, -1)]);
    d
}

/// The parts of `on` whose cells touch, but those of fewer than `least`.
fn parts(on: &[bool], cols: usize, least: usize) -> Vec<Vec<bool>> {
    let mut part = vec![0u32; on.len()];
    let mut large = Vec::new();
    let mut parts = 0;
    for start in 0..on.len() {
        if !on[start] || part[start] != 0 {
            continue;
        }
        parts += 1;
        part[start] = parts;
        let (mut size, mut todo) = (0, VecDeque::from([start]));
        while let Some(i) = todo.pop_front() {
            size += 1;
            let c = i % cols;
            let near = [
                (c > 0).then(|| i - 1),
                (c + 1 < cols).then_some(i + 1),
                i.checked_sub(cols),
                (i + cols < on.len()).then_some(i + cols),
            ];
            for n in near.into_iter().flatten() {
                if on[n] && part[n] == 0 {
                    part[n] = parts;
                    todo.push_back(n);
                }
            }
        }
        if size >= least {
            large.push(parts);
        }
    }
    (large.into_iter())
        .map(|k| part.iter().map(|&p| p == k).collect())
        .collect()
}

/// The parts of `outline` new streets can go round, the largest first: without `without`, water, cliffs
/// and the ground beside the road from outside, `apart` metres from every other road, and without
/// necks too narrow for a block.
pub(super) fn open_ground(
    d: &Draft,
    outline: &[Point],
    without: &[Vec<Point>],
    apart: f32,
) -> Vec<Vec<Point>> {
    let mut off_limits: Vec<Ring> = without
        .iter()
        .map(|r| poly::ring(r.iter().copied()))
        .collect();
    for r in d.net.active_roads() {
        if d.net.road_class(r) != RoadClass::Outside {
            continue;
        }
        for (_, a, _, b) in d.net.shape(r).segments() {
            let along = towards(a, b);
            let side = ring::left(along);
            let (a, b) = (off(a, along, -HIGHWAY), off(b, along, HIGHWAY));
            off_limits.push(poly::ring([
                off(a, side, -HIGHWAY),
                off(b, side, -HIGHWAY),
                off(b, side, HIGHWAY),
                off(a, side, HIGHWAY),
            ]));
        }
    }
    let [x0, y0, x1, y1]: Rect = outline
        .iter()
        .fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |r, p| {
            [r[0].min(p.0), r[1].min(p.1), r[2].max(p.0), r[3].max(p.1)]
        });
    let margin = apart + 2.0 * CELL;
    let (x0, y0) = (x0 - margin, y0 - margin);
    let cols = ((x1 + margin - x0) / CELL) as usize + 1;
    let rows = ((y1 + margin - y0) / CELL) as usize + 1;
    let at = |c: usize, r: usize| (x0 + c as f32 * CELL, y0 + r as f32 * CELL);
    let land = d.site.land;
    if !land.is_flat() || outline.iter().any(|&p| land.off_map(p)) {
        let bad: Vec<bool> = (0..rows * cols)
            .map(|i| {
                let (x, y) = at(i % cols, i / cols);
                let (x, y) = (x + CELL / 2.0, y + CELL / 2.0);
                let near = [
                    (0.0, 0.0),
                    (BANK, 0.0),
                    (-BANK, 0.0),
                    (0.0, BANK),
                    (0.0, -BANK),
                ];
                near.into_iter()
                    .any(|(u, v)| land.unbuildable((x + u, y + v)) || land.off_map((x + u, y + v)))
            })
            .collect();
        off_limits.extend(runs(&bad, cols, at));
    }
    if apart > 0.0 {
        let mut road = vec![false; rows * cols];
        for r in d.net.active_roads() {
            for w in d.line(r).windows(2) {
                let steps = (dist(w[0], w[1]) / CELL * 2.0).ceil().max(1.0);
                for k in 0..=steps as u32 {
                    let (x, y) = lerp(w[0], w[1], k as f32 / steps);
                    let (c, r) = ((x - x0) / CELL, (y - y0) / CELL);
                    if c >= 0.0 && r >= 0.0 && (c as usize) < cols && (r as usize) < rows {
                        road[r as usize * cols + c as usize] = true;
                    }
                }
            }
        }
        if road.contains(&true) {
            let near: Vec<bool> = reach(&road, cols).iter().map(|&d| d <= apart).collect();
            off_limits.extend(runs(&near, cols, at));
        }
    }
    let whole = poly::ring(outline.iter().copied());
    let mut out: Vec<Vec<Point>> = Vec::new();
    for left in outsides(poly::subtract(std::slice::from_ref(&whole), &off_limits)) {
        if area(&left) < LEAST {
            break;
        }
        // Opened up: shrunk by the waist, then grown back, each part by itself.
        let inside: Vec<bool> = (0..rows * cols)
            .map(|i| {
                let (x, y) = at(i % cols, i / cols);
                poly::contains(&left, (x + CELL / 2.0, y + CELL / 2.0))
            })
            .collect();
        let outside: Vec<bool> = inside.iter().map(|i| !i).collect();
        let core: Vec<bool> = reach(&outside, cols).iter().map(|&d| d >= WAIST).collect();
        for core in parts(&core, cols, 3) {
            let grown: Vec<bool> = reach(&core, cols)
                .iter()
                .map(|&d| d <= WAIST + CELL)
                .collect();
            let lost = (inside.iter().zip(&grown))
                .filter(|&(&i, &g)| i && !g)
                .count();
            let kept = if lost > 6 {
                largest(poly::intersect(
                    &[poly::ring(left.iter().copied())],
                    &poly::union(&runs(&grown, cols, at), &[]).concat(),
                ))
            } else {
                Some(left.clone())
            };
            out.extend(
                kept.map(|k| blunted(&spaced(simplified_ring(&k, 7.0), 26.0)))
                    .filter(|r| r.len() >= 3 && area(r) >= LEAST),
            );
        }
    }
    out.sort_by(|a, b| area(b).total_cmp(&area(a)));
    out
}

/// `ring` without corners nearer than `least` to the one before.
fn spaced(mut ring: Vec<Point>, least: f32) -> Vec<Point> {
    let mut i = 0;
    while ring.len() > 4 && i < ring.len() {
        let next = (i + 1) % ring.len();
        if dist(ring[i], ring[next]) < least {
            ring[i] = lerp(ring[i], ring[next], 0.5);
            ring.remove(next);
        } else {
            i += 1;
        }
    }
    ring
}

/// `ring` with its sharp corners cut off, so that streets meet there at an angle cars can take.
fn blunted(ring: &[Point]) -> Vec<Point> {
    let n = ring.len();
    let mut out = Vec::new();
    for i in 0..n {
        let (a, p, b) = (ring[(i + n - 1) % n], ring[i], ring[(i + 1) % n]);
        let (u, v) = (towards(p, a), towards(p, b));
        let cos = ring::dot(u, v);
        if cos < SHARP_COS {
            out.push(p);
            continue;
        }
        // The cut is `BLUNT` wide where both sides are this far from the corner.
        let half_sin = ((1.0 - cos) / 2.0).sqrt().max(0.1);
        let t = BLUNT / 2.0 / half_sin;
        let on = |far: Point| lerp(p, far, (t / dist(p, far).max(1.0)).min(0.45));
        out.extend([on(a), on(b)]);
    }
    out
}

/// The share of `ring` inside `outline`.
pub(super) fn overlap(ring: &[Point], outline: &[Point]) -> f32 {
    let ring = [poly::ring(ring.iter().copied())];
    let outline = [poly::ring(outline.iter().copied())];
    let shared = poly::total(&poly::intersect(&ring, &outline));
    shared / poly::area(&ring[0]).max(1.0)
}

/// Whether anything stands on a lot in block `b`.
pub(super) fn lived_in(blocks: &Blocks, b: usize, fronts: &[Point]) -> bool {
    let near = |p: Point| {
        let [x0, y0, x1, y1] = blocks.rect(b);
        p.0 > x0 && p.1 > y0 && p.0 < x1 && p.1 < y1
    };
    fronts.iter().any(|&p| near(p) && blocks.contains(b, p))
}
