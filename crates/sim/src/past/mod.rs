//! What a map was before there was a town (ADR 0113): a few farm lanes, the edges of fields, and an old
//! way over the river. They are laid once from the seed over the finished land and the road from
//! outside, then saved as they are. Roads along them cost less and land along them fills first. Only
//! adds, multiplies, divides and takes square roots, so every machine lays the same.

mod crossing;
mod farms;
mod lanes;
#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

use crate::block::Rect;
use crate::check::{Check, ensure, finite};
use crate::geometry::{Point, Shape};
use crate::land::Land;
use crate::rng::{Rng, mix};
use farms::Farm;
use lanes::Lanes;

/// A road runs along an old line no farther from it than this, metres, and no more aslant than this
/// (the sine of the angle between them).
const BESIDE: f32 = 12.0;
const ASLANT: f32 = 0.3;
/// How often a road is compared with the old lines, metres.
const STEP: f32 = 8.0;
/// How far off the town's first farm lies from the end of the suggested first street, the next ones,
/// and the one over the river from there, metres.
const HOME: (f32, f32) = (230.0, 460.0);
const NEIGHBOURS: (f32, f32) = (450.0, 1400.0);
const OVER: (f32, f32) = (230.0, 700.0);
/// How many farms lie near the first street, and how many anywhere else.
const NEAR: usize = 4;
const AFAR: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum Old {
    Lane = 0,
    /// The edge of a field.
    Edge = 1,
    /// Where carts crossed the river.
    Crossing = 2,
}

impl Old {
    /// The share of a road's price saved along it: a lane is trodden ground, an edge only cleared. At a
    /// crossing that goes for the bridge too, as its piers have something to stand on.
    fn saves(self) -> f64 {
        match self {
            Self::Lane | Self::Crossing => 0.5,
            Self::Edge => 0.25,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Line {
    kind: Old,
    points: Vec<Point>,
}

/// Empty for towns from before maps had a past, and those without a road from outside.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Past {
    lines: Vec<Line>,
    /// The corners of each field, counter-clockwise, for looks only: its edges are in `lines`.
    pub(crate) fields: Vec<[Point; 4]>,
}

/// What a road saves for the old lines it runs along.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Saving {
    /// A share of its price, `0..1`.
    pub share: f64,
    /// Metres of bridge that cost nothing.
    pub bridge_m: f64,
}

impl Past {
    /// The past of this land. `road` is the road from outside from end to end and `street` the first
    /// street to suggest, which follows the lane into the nearest farm.
    pub(crate) fn lay(
        land: &Land,
        bounds: Rect,
        seed: u64,
        road: &[Point],
        street: [Point; 2],
        agriculture: Option<u8>,
    ) -> Self {
        let seed = mix(seed, 0x7061_7374);
        let rng = &mut Rng::new(seed);
        let start = street[1];
        let over = crossing::find(land, bounds, road, street);
        let mut farms: Vec<Farm> = Vec::new();
        let streams: Vec<Vec<Point>> = (land.streams())
            .map(|line| line.iter().map(|&(p, _)| p).collect())
            .collect();
        let side = (bounds[2] - bounds[0]).max(bounds[3] - bounds[1]);
        let count = agriculture.map_or(NEAR + AFAR + 1, |a| (usize::from(a) * 32).div_ceil(100));
        let places = std::iter::once((start, HOME))
            .chain(over.map(|[_, far]| (far, OVER)))
            .chain(std::iter::repeat_n((start, NEIGHBOURS), NEAR - 1))
            .chain(std::iter::repeat_n(
                (start, (1400.0, side)),
                agriculture.map_or(AFAR, |_| count),
            ))
            .take(count);
        for (from, range) in places {
            let clear = |p: Point, near: f32| {
                farms::open(land, bounds, p)
                    && !near_line(road, p, near)
                    && !near_line(&street, p, near)
                    && !streams.iter().any(|s| near_line(s, p, near))
                    && !over.is_some_and(|o| near_line(&o, p, near))
            };
            farms.extend(farms::find(rng, from, range, &farms, clear));
        }
        let mut lanes = Lanes::new(land, bounds, seed, &farms);
        lanes.join_road(road);
        let mut past = Self::default();
        let mut keep = |kind, points: Vec<Point>| past.lines.push(Line { kind, points });
        lanes.join_lane(&street);
        keep(Old::Lane, street.to_vec());
        if let Some(over) = over {
            let ways: Vec<Vec<Point>> = over.iter().filter_map(|&end| lanes.link(end)).collect();
            if !ways.is_empty() {
                lanes.join_lane(&over);
                keep(Old::Crossing, over.to_vec());
            }
            ways.into_iter().for_each(|way| keep(Old::Lane, way));
        }
        farms.retain(|farm| {
            let gate = farm.gate(start);
            let Some(way) = lanes.link(gate) else {
                return false;
            };
            keep(Old::Lane, way);
            for edge in &farm.edges {
                keep(Old::Edge, edge.clone());
            }
            true
        });
        past.fields = farms.into_iter().flat_map(|f| f.fields).collect();
        past
    }

    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// Every straight piece of every line.
    fn pieces(&self) -> impl Iterator<Item = (Old, Point, Point)> + '_ {
        (self.lines.iter()).flat_map(|l| l.points.windows(2).map(|w| (l.kind, w[0], w[1])))
    }

    /// What a road that passes `p` in direction `way` runs along there: what saves most.
    pub(crate) fn under(&self, p: Point, way: Point) -> Option<Old> {
        (self.pieces())
            .filter(|&(_, a, b)| aslant(way, minus(b, a)) < ASLANT && off(a, b, p) < BESIDE)
            .map(|(kind, ..)| kind)
            .max_by(|a, b| a.saves().total_cmp(&b.saves()))
    }

    /// What a new road of this shape saves.
    pub(crate) fn saving(&self, land: &Land, leg: Shape) -> Saving {
        if self.lines.is_empty() {
            return Saving::default();
        }
        let (mut all, mut saved, mut bridge_m) = (0.0, 0.0, 0.0);
        for (_, a, _, b) in leg.segments() {
            let length = dist(a, b);
            let n = (length / STEP).ceil().max(1.0);
            let each = f64::from(length / n);
            for k in 0..n as u32 {
                let p = crate::geometry::lerp(a, b, (k as f32 + 0.5) / n);
                all += each;
                let Some(old) = self.under(p, minus(b, a)) else {
                    continue;
                };
                saved += each * old.saves();
                if old == Old::Crossing && land.needs_bridge(p) {
                    bridge_m += each * old.saves();
                }
            }
        }
        Saving {
            share: if all > 0.0 { saved / all } else { 0.0 },
            bridge_m: bridge_m.min(land.bridge_m(leg)),
        }
    }

    /// The corner or end of a line nearest to `p`, within `reach` metres.
    pub(crate) fn corner(&self, p: Point, reach: f32) -> Option<Point> {
        (self.lines.iter().flat_map(|l| &l.points))
            .map(|&q| (dist(p, q), q))
            .filter(|&(d, _)| d <= reach)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, q)| q)
    }

    /// The straight piece nearest to `p`, within `reach` metres of it, and how far off it is.
    pub(crate) fn piece(&self, p: Point, reach: f32) -> Option<([Point; 2], f32)> {
        (self.pieces())
            .map(|(_, a, b)| ([a, b], off(a, b, p)))
            .filter(|&(_, d)| d <= reach)
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// How far `p` has to slide along the unit direction `slide` to come to a line that runs more or less
    /// across it, if no farther than `most` metres either way. That is how grids bend.
    pub(crate) fn slide(&self, p: Point, slide: Point, most: f32) -> Option<f32> {
        /// The cosine of the angle between the two must be no more than this: 30° off square.
        const SQUARE: f32 = 0.5;
        (self.pieces())
            .filter_map(|(_, a, b)| {
                let e = minus(b, a);
                let length = dist(a, b);
                let along = e.0 * slide.0 + e.1 * slide.1;
                if length < 1.0 || along.abs() > SQUARE * length {
                    return None;
                }
                let det = e.0 * slide.1 - e.1 * slide.0;
                let (x, y) = minus(p, a);
                let on = (x * slide.1 - y * slide.0) / det;
                let by = (x * e.1 - y * e.0) / det;
                ((0.0..=1.0).contains(&on) && by.abs() <= most).then_some(by)
            })
            .min_by(|a, b| a.abs().total_cmp(&b.abs()))
    }

    /// `[kind, n, x0, y0, …]` per line, kinds as `Old`.
    pub fn write_lines(&self, out: &mut Vec<f32>) {
        out.clear();
        for line in &self.lines {
            out.extend([f32::from(line.kind as u8), line.points.len() as f32]);
            out.extend(line.points.iter().flat_map(|p| [p.0, p.1]));
        }
    }

    /// `[x, y]` per corner of each field, four to a field.
    pub fn write_fields(&self, out: &mut Vec<f32>) {
        out.clear();
        out.extend(self.fields.iter().flatten().flat_map(|p| [p.0, p.1]));
    }

    pub(crate) fn check(&self, [x0, y0, x1, y1]: Rect) -> Check {
        /// More than any map is given.
        const MOST: usize = 16384;
        let points =
            || (self.lines.iter().flat_map(|l| &l.points)).chain(self.fields.iter().flatten());
        ensure(points().count() <= MOST, "old lines")?;
        finite(points().flat_map(|p| [&p.0, &p.1]), "old lines")?;
        ensure(self.lines.iter().all(|l| l.points.len() > 1), "old lines")?;
        // The highway, where lanes begin, may lie right at the edge.
        ensure(
            points().all(|p| p.0 >= x0 && p.0 <= x1 && p.1 >= y0 && p.1 <= y1),
            "old lines off the map",
        )
    }

    /// Nothing for a town without a past, so those keep their hashes.
    pub(crate) fn hash_into(&self, mix: &mut impl FnMut(u64)) {
        for line in &self.lines {
            mix(line.kind as u64);
            for p in &line.points {
                mix(u64::from(p.0.to_bits()) << 32 | u64::from(p.1.to_bits()));
            }
        }
    }
}

fn minus(a: Point, b: Point) -> Point {
    (a.0 - b.0, a.1 - b.1)
}

/// As `geometry::dist`, but the same on every machine.
fn dist(a: Point, b: Point) -> f32 {
    let (dx, dy) = minus(b, a);
    (dx * dx + dy * dy).sqrt()
}

/// The sine of the angle between two lines, whichever way each runs.
fn aslant(a: Point, b: Point) -> f32 {
    let size = dist((0.0, 0.0), a) * dist((0.0, 0.0), b);
    (a.0 * b.1 - a.1 * b.0).abs() / size.max(1e-6)
}

/// Metres from `p` to the straight piece from `a` to `b`.
fn off(a: Point, b: Point, p: Point) -> f32 {
    let (e, v) = (minus(b, a), minus(p, a));
    let t = (v.0 * e.0 + v.1 * e.1) / (e.0 * e.0 + e.1 * e.1).max(1e-6);
    dist(p, crate::geometry::lerp(a, b, t.clamp(0.0, 1.0)))
}

fn near_line(line: &[Point], p: Point, near: f32) -> bool {
    line.windows(2).any(|w| off(w[0], w[1], p) < near)
}
