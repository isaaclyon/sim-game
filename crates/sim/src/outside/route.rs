//! Choosing the way of the road from outside over the land: either crossing near an edge of the
//! map or coming in and ending near one, with dry, level ground ahead for a first town.

use super::grid::{Ground, MOVES, share};
use super::{dist, past, smooth};
use crate::block::Rect;
use crate::geometry::{Point, Shape, lerp};
use crate::land::Land;
use crate::rng::mix;

/// The grid's cells, metres: finer ones where the first find no easy way.
const CELLS: [f32; 3] = [64.0, 32.0, 20.0];
/// A first town wants this much of the ground about its first street to be dry and no steeper.
const ROOM: f32 = 0.85;
const LEVEL: f32 = 0.1;
/// A crossing no steeper than this in all is kept, as `smooth::steep` counts.
const SLIGHT: f32 = 120.0;
/// Where a road that comes in ends, metres inside the map's edge.
const END: (f32, f32) = (450.0, 900.0);
/// How far inside the map's edge one that crosses the map passes, metres.
const PASS: (f32, f32) = (450.0, 1100.0);
/// Minimum sum of distances from the two nearest edges, so corner crossings stay well on the map.
const CORNER: f32 = 1800.0;
/// A crossing that costs more than this per metre is not worth it over coming in and ending.
const DEAR: f32 = 5.0;

/// The way from outside to the end, or to outside again, and whether it is the latter.
pub(super) fn find(land: &Land, bounds: Rect, seed: u64) -> Option<(Vec<Shape>, bool)> {
    let seed = mix(seed, 0x6f75_7473_6964_6572);
    let far_steep = |legs: &[Shape]| {
        legs.iter()
            .map(|&leg| smooth::steep(land, leg))
            .sum::<f32>()
    };
    let mut best: Option<(f32, (Vec<Shape>, bool))> = None;
    for cell in CELLS {
        let ground = Ground::new(land, bounds, seed, cell, 10.0 * CELLS[0])?;
        let crosses = mix(seed, 1).is_multiple_of(2);
        for across in [true, false] {
            if across && !crosses {
                continue;
            }
            let way = if across {
                crossing(&ground)
            } else {
                connector(&ground)
            };
            let Some(way) = way else { continue };
            let legs = smooth::legs(land, &ground.simple(&way));
            let short = (ROOM - room(land, bounds, &legs)).max(0.0);
            let steep = far_steep(&legs) + SLIGHT * 20.0 * short;
            if steep < SLIGHT {
                return Some((legs, across));
            }
            if best.as_ref().is_none_or(|(least, _)| steep < *least) {
                best = Some((steep, (legs, across)));
            }
        }
    }
    best.map(|(_, road)| road)
}

/// How much of the ground where the first street would lead is dry and level enough for a first
/// town, `0..1`. None off the map.
fn room(land: &Land, bounds: Rect, legs: &[Shape]) -> f32 {
    /// How far the first street leads, and the ground looked at round its end, metres.
    const ON: f32 = 160.0;
    const STEP: f32 = 50.0;
    let middle = ((bounds[0] + bounds[2]) / 2.0, (bounds[1] + bounds[3]) / 2.0);
    let near = (legs.iter())
        .flat_map(|leg| (0..=32).map(|k| leg.point(k as f32 / 32.0)))
        .min_by(|&a, &b| dist(a, middle).total_cmp(&dist(b, middle)));
    let Some(near) = near.filter(|&p| dist(p, middle) > 1.0 && past(bounds, p) == 0.0) else {
        return 0.0;
    };
    let end = lerp(near, middle, (ON / dist(near, middle)).min(1.0));
    let (mut good, mut all) = (0.0, 0.0);
    for (i, j) in (-5..=5).flat_map(|i| (-5..=5).map(move |j| (i, j))) {
        if i * i + j * j > 25 {
            continue;
        }
        let at = |i: f32, j: f32| (end.0 + i * STEP, end.1 + j * STEP);
        let (i, j) = (i as f32, j as f32);
        let h = |i, j| land.height_anywhere(at(i, j));
        let rise = (h(i + 0.5, j) - h(i - 0.5, j), h(i, j + 0.5) - h(i, j - 0.5));
        all += 1.0;
        if !land.wet_anywhere(at(i, j), 0.0) && dist((0.0, 0.0), rise) < LEVEL * STEP {
            good += 1.0;
        }
    }
    good / all
}

/// A way that comes in and ends near the map's edge.
fn connector(g: &Ground<'_>) -> Option<Vec<Point>> {
    let find = |far: f32, dry: bool| -> Vec<usize> {
        let (band, corner) = ((END.0 * g.scale)..far, CORNER * 0.75 * g.scale);
        (0..g.wet.len())
            .filter(|&k| {
                let p = g.at(k);
                let (dx, dy) = g.margins(p);
                !g.wet[k]
                    && (!dry || g.shore[k] <= 1.0)
                    && band.contains(&dx.min(dy))
                    && dx + dy >= corner
                    && g.open_inward(p)
            })
            .collect()
    };
    let ends = [(END.1 * g.scale, true), (g.half, true), (g.half, false)]
        .into_iter()
        .map(|(far, dry)| find(far, dry))
        .find(|e| !e.is_empty())?;
    let (cost, via) = g.spread(&ends, &[]);
    let far = |k: usize| {
        let (x, y) = g.at(k);
        let [x0, y0, x1, y1] = g.bounds;
        // From another side on each map, unless that is much harder.
        let side = [x < x0, x > x1, y < y0, y > y1].iter().position(|&s| s);
        cost[k] * (1.0 + share(g.seed, 10 + side.unwrap_or(4) as u64))
    };
    let gate = g.cheapest(far)?;
    Some(g.trace(&via, gate))
}

/// A way across the map that stays near one of its edges.
fn crossing(g: &Ground<'_>) -> Option<Vec<Point>> {
    let first = mix(g.seed, 2) as usize % MOVES.len();
    let [x0, y0, x1, y1] = g.bounds;
    let hit = |u: f32, lo: f32, hi: f32, m: f32| {
        if u.abs() > 1e-4 {
            (if u > 0.0 { hi - m } else { m - lo }) / u.abs()
        } else {
            f32::INFINITY
        }
    };
    let mut tried = 0;
    for n in 0..MOVES.len() {
        let (i, j) = MOVES[(first + 5 * n) % MOVES.len()];
        let long = ((i * i + j * j) as f32).sqrt();
        let u = (i as f32 / long, j as f32 / long);
        let (tx, ty) = (hit(u.0, x0, x1, g.middle.0), hit(u.1, y0, y1, g.middle.1));
        let (edge_d, axis) = if tx < ty {
            (tx, u.0.abs())
        } else {
            (ty, u.1.abs())
        };
        let margin = (PASS.0 + (PASS.1 - PASS.0) * share(g.seed, 20 + n as u64)) * g.scale;
        let corner_far = ((x1 - x0 + y1 - y0) / 2.0 - CORNER * g.scale) / (u.0.abs() + u.1.abs());
        let far = (edge_d - margin / axis).min(corner_far).max(0.0);
        let near = |v: f32, v0: f32| ((v - v0) / g.cell).round() as i32;
        let (i, j) = (
            near(g.middle.0 + u.0 * far, g.x0),
            near(g.middle.1 + u.1 * far, g.y0),
        );
        let start = (j * g.cols + i) as usize;
        if g.shore[start] > 1.0 || !g.open_inward(g.at(start)) {
            continue;
        }
        tried += 1;
        if let Some(way) = across(g, start, u) {
            return Some(way);
        }
        if tried >= 6 {
            break;
        }
    }
    None
}

/// The way across near `start`, which lies from the middle in direction `u`: its ends are the
/// best to either side of there, and it passes near the edge where that is cheapest.
fn across(g: &Ground<'_>, start: usize, u: Point) -> Option<Vec<Point>> {
    let p = g.at(start);
    let (cost, _) = g.spread(&[start], &[]);
    let gate = |sense: f32| {
        let along = (-u.1 * sense, u.0 * sense);
        g.cheapest(|k| {
            let q = g.at(k);
            let d = dist(p, q);
            let ahead = ((q.0 - p.0) * along.0 + (q.1 - p.1) * along.1) / d;
            if ahead < 0.6 || cost[k] > DEAR * d {
                f32::INFINITY
            } else {
                cost[k] * (2.0 - ahead)
            }
        })
    };
    let gates = [gate(1.0)?, gate(-1.0)?];
    let costs = gates.map(|gate| g.spread(&[gate], &[]).0);
    let (band, corner) = ((PASS.0 * g.scale)..(PASS.1 * g.scale), CORNER * g.scale);
    let (_, near) = (0..g.wet.len())
        .filter(|&k| {
            let q = g.at(k);
            let (dx, dy) = g.margins(q);
            let v = (q.0 - g.middle.0, q.1 - g.middle.1);
            let d = dist(q, g.middle);
            band.contains(&dx.min(dy))
                && dx + dy >= corner
                && v.0 * u.0 + v.1 * u.1 > 0.6 * d
                && g.shore[k] <= 1.0
                && g.open_inward(q)
        })
        .map(|k| (costs[0][k] + costs[1][k], k))
        .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))?;
    let (_, via) = g.spread(&[near], &[]);
    let one = g.trace(&via, gates[0]);
    // The other way out keeps clear of the first.
    let p = g.at(near);
    let avoid: Vec<bool> = (0..g.wet.len())
        .map(|k| {
            let q = g.at(k);
            dist(p, q) > 4.0 * g.cell && one.iter().any(|&o| dist(o, q) < 4.0 * g.cell)
        })
        .collect();
    let (cost, via) = g.spread(&[near], &avoid);
    if !cost[gates[1]].is_finite() {
        return None;
    }
    let mut other = g.trace(&via, gates[1]);
    other.reverse();
    Some(one.into_iter().chain(other.into_iter().skip(1)).collect())
}
