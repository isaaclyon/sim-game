//! Making a river from a seed (ADR 0074). Only adds, multiplies, divides and takes square roots,
//! so every machine makes the same one.
//!
//! The river's middle line is `across = f(along)`, where `along` runs from one side of the map to
//! the other. Near the middle of the map it keeps its distance; away from there it wanders.

use super::{BED, EDGE, FALL, LAND_CELL};
use crate::block::Rect;
use crate::geometry::{Point, lerp, project};
use crate::rng::{Rng, mix};

/// How far the river's middle line is from the middle of the map where it passes it, metres.
const AWAY: (f32, f32) = (300.0, 350.0);
/// It keeps that distance this far up and down the river, and wanders freely from the second.
const STEADY: (f32, f32) = (350.0, 1400.0);
/// How far it wanders, and over what length: long bends, then short ones on top.
const LONG: (f32, f32) = (420.0, 1250.0);
const SHORT: (f32, f32) = (55.0, 430.0);
/// Half its width, how much that varies, and over what length.
const HALF_WIDTH: (f32, f32, f32) = (50.0, 8.0, 520.0);
/// The middle line is drawn with pieces this long.
const PIECE: f32 = 8.0;
/// Ground farther than this from the middle line is flat.
const REACH: f32 = 90.0;

/// From 0 at `lo` to 1 at `hi`, with no corner at either end or in its bend.
fn ease(v: f32, lo: f32, hi: f32) -> f32 {
    let t = ((v - lo) / (hi - lo)).clamp(0.0, 1.0);
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

/// Smooth noise along a line, -1 to 1.
fn wander(seed: u64, v: f32) -> f32 {
    let i = v.floor();
    let at = |i: f32| (mix(seed, i as i64 as u64) >> 40) as f32 / (1u64 << 23) as f32 - 1.0;
    let (a, b) = (at(i), at(i + 1.0));
    a + (b - a) * ease(v - i, 0.0, 1.0)
}

struct River {
    long: u64,
    short: u64,
    width: u64,
    away: f32,
    /// The long bends' reach, less on a map too small for it.
    bend: f32,
    middle: Point,
}

impl River {
    /// Where the middle line is at `along`.
    fn across(&self, along: f32) -> f32 {
        let v = along - self.middle.1;
        let free = ease(v.abs(), STEADY.0, STEADY.1);
        self.middle.0
            + self.away
            + self.bend * free * wander(self.long, v / LONG.1)
            + SHORT.0 * (0.3 + 0.7 * free) * wander(self.short, v / SHORT.1)
    }

    fn half_width(&self, along: f32) -> f32 {
        let (half, more, over) = HALF_WIDTH;
        half + more * wander(self.width, along / over)
    }
}

/// Heights in centimetres on a `cols` × `rows` grid from the corner of `bounds`.
pub(super) fn heights(seed: u64, bounds: Rect, cols: u32, rows: u32) -> Vec<i16> {
    // A stream of its own: the land must not shift what the seed does in the town.
    let mut rng = Rng::new(mix(seed, 0x7269_7665_7273));
    let east_west = rng.below(2) == 1;
    let side = if rng.below(2) == 1 { 1.0 } else { -1.0 };
    let middle = ((bounds[0] + bounds[2]) / 2.0, (bounds[1] + bounds[3]) / 2.0);
    let turn = |p: Point| if east_west { (p.1, p.0) } else { p };
    let (across0, along0) = turn((bounds[0], bounds[1]));
    let (across1, along1) = turn((bounds[2], bounds[3]));
    let away = rng.range(AWAY.0, AWAY.1);
    let river = River {
        long: rng.next_u64(),
        short: rng.next_u64(),
        width: rng.next_u64(),
        away: side * away,
        bend: LONG
            .0
            .min((across1 - across0) / 2.0 - away - 2.0 * REACH)
            .max(0.0),
        middle: turn(middle),
    };
    // Past both ends, so the distance is right at the map's edge too.
    let first = along0 - 2.0 * REACH;
    let pieces = ((along1 - first + 2.0 * REACH) / PIECE).ceil() as usize;
    let line: Vec<Point> = (0..=pieces)
        .map(|k| {
            let along = first + k as f32 * PIECE;
            (river.across(along), along)
        })
        .collect();
    let mut out = vec![0; cols as usize * rows as usize];
    let (wide, long) = if east_west {
        (rows, cols)
    } else {
        (cols, rows)
    };
    for j in 0..long {
        let along = along0 + j as f32 * LAND_CELL;
        let near = |v: f32| (((v - first) / PIECE).max(0.0) as usize).min(pieces);
        let window = &line[near(along - 2.0 * REACH)..=near(along + 2.0 * REACH)];
        for i in 0..wide {
            let p = (across0 + i as f32 * LAND_CELL, along);
            if (p.0 - river.across(along)).abs() > 2.0 * REACH {
                continue;
            }
            let mut best = (f32::MAX, along);
            for w in window.windows(2) {
                let q = lerp(w[0], w[1], project(w[0], w[1], p));
                let d = (q.0 - p.0) * (q.0 - p.0) + (q.1 - p.1) * (q.1 - p.1);
                if d < best.0 {
                    best = (d, q.1);
                }
            }
            let from_edge = best.0.sqrt() - river.half_width(best.1);
            let height = f32::from(EDGE) + from_edge * FALL;
            let (c, r) = if east_west { (j, i) } else { (i, j) };
            out[(r * cols + c) as usize] = height.round().clamp(f32::from(BED), 0.0) as i16;
        }
    }
    out
}
