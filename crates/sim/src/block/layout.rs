//! Where a block's strips of land lie along its streets, varied from block to block so a town
//! looks as if it grew (ADR 0090). Everything is drawn from the city's seed and the block's own
//! corners, so a block is always cut the same way, whatever is built elsewhere.

use super::lots::STRAIGHT_COS;
use super::{Blocks, ROAD_HALF_WIDTH, contains_rect, cross, sub, unit, west_first};
use crate::geometry::{Point, lerp};
use crate::rng::{Rng, mix};
use crate::road::LaneId;

// How varied blocks are. Metres are from the centre line of the road unless they are widths.

/// Of 100 four-sided blocks, those with lots facing neither short end, as every block once had,
/// and those with lots facing one of the two. The rest have them at both.
const NO_END: u32 = 25;
const ONE_END: u32 = 35;
/// Of 100 such ends, those whose lots take the corners too. At the rest, the corner lots face
/// the long sides and the end's own lots lie between them.
const END_TAKES_CORNERS: u32 = 45;
/// How deep the lots at an end are.
const END_DEPTH: (f32, f32) = (32.0, 46.0);
/// How deep a corner lot on a long side is where an end's lots lie behind it.
const CORNER_DEPTH: (f32, f32) = (28.0, 38.0);
/// A strip is about as wide as three townhouses or four, so rows of them divide it evenly.
const STRIP_WIDTHS: [f32; 2] = [16.8, 22.4];
/// Of 100 strips, the wider ones.
const WIDE: u32 = 45;
/// Each strip's width is up to this share more or less than one of those two.
const JITTER: f32 = 0.08;

/// The least kerb left to each long side between two ends, and to an end between two corner lots.
const MIN_BETWEEN: f32 = 24.0;
const MIN_END: f32 = 15.0;
/// No strip is narrower where its street has room: more than any townhouse lot (ADR 0076).
pub(super) const MIN_STRIP: f32 = 12.5;
/// Where strips on the outside of a corner or a bend would be drawn narrower than this share of
/// what they were meant to be, there is one fewer.
const LEAST_SCALE: f32 = 0.8;

/// One strip to cut along a lane.
pub(super) struct Stretch {
    pub lane: LaneId,
    /// The road it fronts, metres from the road's start.
    pub span: (f32, f32),
    /// The road its land may lie along: past `span` at a corner, for what is left there.
    pub reach: (f32, f32),
    /// Its land, where that does not follow from the roads around it.
    pub land: Option<Vec<Point>>,
    /// Which part of its street side it is in: corner lots do not join the deeper ones beyond.
    pub part: usize,
    /// Its own random number, for how it joins its neighbours.
    pub roll: u64,
}

/// A four-sided block's sides in order round it, and which pair (`flank`, `flank + 2`) is the
/// shorter.
pub(super) struct Frame {
    pub sides: [Vec<LaneId>; 4],
    pub flank: usize,
}

/// Lots facing a short end.
#[derive(Clone, Copy)]
struct End {
    depth: f32,
    /// How deep the corner lots at the end's start and finish are, which face the long sides.
    corners: Option<(f32, f32)>,
}

/// A run of lanes round the block without a corner.
struct Side<'a> {
    lanes: &'a [LaneId],
    /// Where each lane starts, metres along the side, and where the last one ends.
    at: Vec<f32>,
}

fn place(seed: u64, points: &[Point]) -> u64 {
    points.iter().fold(seed, |h, p| {
        let bits = |v: f32| u64::from((v * 10.0).round() as i32 as u32);
        mix(h, (bits(p.0) << 32 | bits(p.1)).wrapping_add(1))
    })
}

/// Splits `len` metres of kerb into strips: the metres where each but the last ends.
fn divide(len: f32, rng: &mut Rng) -> Vec<f32> {
    let mut widths: Vec<f32> = Vec::new();
    let mut sum = 0.0;
    while sum < len {
        let w = STRIP_WIDTHS[usize::from(rng.below(100) < WIDE)];
        let w = w * rng.range(1.0 - JITTER, 1.0 + JITTER);
        widths.push(w);
        sum += w;
    }
    if let [rest @ .., last] = &widths[..]
        && !rest.is_empty()
        && (len / sum < LEAST_SCALE || len / (sum - last) < sum / len)
    {
        sum -= last;
        widths.pop();
    }
    widths.pop();
    let mut at = 0.0;
    widths
        .into_iter()
        .map(|w| {
            at += w * len / sum;
            at
        })
        .collect()
}

impl Blocks {
    fn side<'a>(&self, lanes: &'a [LaneId]) -> Side<'a> {
        let mut at = vec![0.0];
        for &l in lanes {
            at.push(at[at.len() - 1] + self.road_len(l / 2));
        }
        Side { lanes, at }
    }

    pub(super) fn lane_start(&self, lane: LaneId) -> Point {
        let pts = self.road_points(lane / 2);
        pts[if lane.is_multiple_of(2) {
            0
        } else {
            pts.len() - 1
        }]
    }

    /// The strips along the streets of block `i`, in an order that depends on nothing but where
    /// the streets are. `lanes` are all lanes facing the block.
    pub(super) fn stretches(
        &self,
        i: usize,
        lanes: &[LaneId],
        frame: Option<&Frame>,
        seed: u64,
    ) -> Vec<Stretch> {
        let mut out = Vec::new();
        let Some(frame) = frame else {
            let mut runs = self.runs(self.ring_lanes(i));
            for (probe, face) in &self.outer {
                if lanes.contains(&face[0]) {
                    debug_assert!(contains_rect(
                        self.rect[i],
                        [probe.0, probe.1, probe.0, probe.1],
                        0.0
                    ));
                    runs.extend(self.runs(face));
                }
            }
            runs.sort_by(|a, b| {
                let (p, q) = (self.lane_start(a[0]), self.lane_start(b[0]));
                p.0.total_cmp(&q.0)
                    .then(p.1.total_cmp(&q.1))
                    .then(a[0].cmp(&b[0]))
            });
            for run in &runs {
                let side = self.side(run);
                let len = side.at[run.len()];
                self.strips_along(&side, (0.0, len), &[], seed, &mut out);
            }
            return out;
        };

        let sides: Vec<Side> = frame.sides.iter().map(|s| self.side(s)).collect();
        let corner = |k: usize| self.lane_start(sides[k % 4].lanes[0]);
        // Named from the first corner, so it does not matter where the block's outline starts.
        let first = (1..4).fold(0, |a, b| {
            if west_first(corner(b), corner(a)) {
                b
            } else {
                a
            }
        });
        let corners: Vec<Point> = (first..first + 4).map(corner).collect();
        let mut rng = Rng::new(place(seed, &corners));
        let ends = self.ends(&sides, frame.flank, first, &mut rng);
        let fronts = [first, first + 1, first + 2, first + 3].map(|k| k % 4);
        for k in fronts {
            if let Some(end) = ends[k] {
                self.end_strips(&sides, k, end, seed, &mut out);
            }
        }
        for k in fronts.into_iter().filter(|k| k % 2 != frame.flank) {
            let len = sides[k].at[sides[k].lanes.len()];
            let (sin0, sin1) = (self.sin_at(&sides, k), self.sin_at(&sides, k + 1));
            let mut kerb = (ROAD_HALF_WIDTH / sin0, len - ROAD_HALF_WIDTH / sin1);
            let mut breaks = Vec::new();
            if let Some(e) = ends[(k + 3) % 4] {
                breaks.push(e.depth / sin0);
                if e.corners.is_none() {
                    kerb.0 = e.depth / sin0;
                }
            }
            if let Some(e) = ends[(k + 1) % 4] {
                breaks.push(len - e.depth / sin1);
                if e.corners.is_none() {
                    kerb.1 = len - e.depth / sin1;
                }
            }
            self.strips_along(&sides[k], kerb, &breaks, seed, &mut out);
        }
        out
    }

    /// Sine of the angle at the corner where side `k` starts.
    fn sin_at(&self, sides: &[Side], k: usize) -> f32 {
        let last = sides[(k + 3) % 4].lanes;
        let back = unit(self.leaving(last[last.len() - 1] ^ 1));
        cross(unit(self.leaving(sides[k % 4].lanes[0])), back)
            .abs()
            .max(0.5)
    }

    /// Which short ends get lots, per side, and how deep.
    fn ends(&self, sides: &[Side], flank: usize, first: usize, rng: &mut Rng) -> [Option<End>; 4] {
        let mut out = [None; 4];
        let count = match rng.below(100) {
            r if r < NO_END => 0,
            r if r < NO_END + ONE_END => 1,
            _ => 2,
        };
        // The end nearer the first corner, going round.
        let one = if (first + 4 - flank).is_multiple_of(2) {
            first % 4
        } else {
            (first + 1) % 4
        };
        let order = if rng.below(2) == 0 {
            [one, (one + 2) % 4]
        } else {
            [(one + 2) % 4, one]
        };
        let length = |k: usize| sides[k % 4].at[sides[k % 4].lanes.len()];
        let mut room = length(flank + 1).min(length(flank + 3)) - 2.0 * ROAD_HALF_WIDTH;
        for k in order.into_iter().take(count) {
            let (lo, hi) = END_DEPTH;
            let most = hi.min(room - MIN_BETWEEN + ROAD_HALF_WIDTH);
            let draw = rng.unit();
            let takes = rng.below(100) < END_TAKES_CORNERS;
            let deep = [rng.unit(), rng.unit()];
            if most < lo {
                continue;
            }
            let depth = lo + (most - lo) * draw;
            room -= depth - ROAD_HALF_WIDTH;
            let (a, b) = (self.sin_at(sides, k), self.sin_at(sides, k + 1));
            let (lo, hi) = CORNER_DEPTH;
            let hi = hi.min((length(k) - MIN_END) / 2.0 * a.min(b));
            let corners =
                (!takes && hi >= lo).then(|| (lo + (hi - lo) * deep[0], lo + (hi - lo) * deep[1]));
            out[k] = Some(End { depth, corners });
        }
        out
    }

    /// The strips facing short end `k`, their sides running the way the long streets do.
    fn end_strips(&self, sides: &[Side], k: usize, end: End, seed: u64, out: &mut Vec<Stretch>) {
        let side = &sides[k];
        let len = side.at[side.lanes.len()];
        let (sin0, sin1) = (self.sin_at(sides, k), self.sin_at(sides, k + 1));
        let edge = end.corners.unwrap_or((ROAD_HALF_WIDTH, ROAD_HALF_WIDTH));
        let kerb = (edge.0 / sin0, len - edge.1 / sin1);
        let from = out.len();
        self.strips_along(side, kerb, &[], seed, out);
        let last = sides[(k + 3) % 4].lanes;
        let along = [
            unit(self.leaving(last[last.len() - 1] ^ 1)),
            unit(self.leaving(sides[(k + 1) % 4].lanes[0])),
        ];
        for s in &mut out[from..] {
            let j = side.lanes.iter().position(|&l| l == s.lane).unwrap_or(0);
            let road = s.lane / 2;
            let length = self.road_len(road);
            let flip = !s.lane.is_multiple_of(2);
            let mut at = vec![s.reach.0, s.reach.1];
            // A strip that takes a corner does so to the end of the street, but one beside a
            // corner lot stops at it.
            if end.corners.is_some() {
                at = vec![s.span.0, s.span.1];
                s.reach = s.span;
            }
            let start = self.road_start[road as usize] as usize;
            let arc = &self.arc[start..start + self.road_points(road).len()];
            let (lo, hi) = (at[0], at[1]);
            at.extend(arc.iter().filter(|&&a| a > lo && a < hi));
            at.sort_by(f32::total_cmp);
            if flip {
                at.reverse();
            }
            let mut ring: Vec<Point> = at.iter().map(|&s| self.point_at(road, s).0).collect();
            let behind = at.iter().rev().map(|&s| {
                let (p, d) = self.point_at(road, s);
                let gone = side.at[j] + if flip { length - s } else { s };
                let u = unit(lerp(along[0], along[1], gone / len));
                let deep = end.depth / cross(d, u).abs().max(0.5);
                (p.0 + u.0 * deep, p.1 + u.1 * deep)
            });
            ring.extend(behind);
            s.land = Some(ring);
        }
    }

    /// Strips along `side` from one `kerb` to the other, metres along it, with one ending at each of
    /// `breaks`. None crosses a junction, and a road joining the street from across it moves
    /// only the strips beside the junction.
    fn strips_along(
        &self,
        side: &Side,
        kerb: (f32, f32),
        breaks: &[f32],
        seed: u64,
        out: &mut Vec<Stretch>,
    ) {
        let n = side.lanes.len();
        let len = side.at[n];
        let ends = [side.lanes[0], side.lanes[n - 1] ^ 1];
        let key = place(seed, &ends.map(|l| self.lane_start(l)));
        let mut fixed = vec![kerb.0, kerb.1];
        fixed.extend(breaks.iter().filter(|&&b| b > kerb.0 && b < kerb.1));
        fixed.sort_by(f32::total_cmp);
        let mut edges: Vec<f32> = Vec::new();
        for (k, w) in fixed.windows(2).enumerate() {
            let mut rng = Rng::new(mix(key, k as u64));
            edges.extend(divide(w[1] - w[0], &mut rng).iter().map(|e| w[0] + e));
        }
        // Junctions and the ends of the kerb stay put; other edges keep off them.
        let joins = || side.at[1..n].iter().copied();
        fixed.extend(joins().filter(|&t| t > kerb.0 && t < kerb.1));
        edges.retain(|e| fixed.iter().all(|f| (e - f).abs() >= MIN_STRIP));
        edges.extend(fixed);
        edges.sort_by(f32::total_cmp);
        edges.dedup_by(|b, a| *b - *a < 1e-3);
        let hard = |s: f32| joins().any(|t| t == s) || s == kerb.0 || s == kerb.1;
        // A break too near a junction gives way to it.
        let mut k = 1;
        while k + 1 < edges.len() {
            let near = |a: f32, b: f32| b - a < MIN_STRIP && hard(a) != hard(b);
            if !hard(edges[k]) && (near(edges[k - 1], edges[k]) || near(edges[k], edges[k + 1])) {
                edges.remove(k);
            } else {
                k += 1;
            }
        }
        let last = edges.len() - 2;
        let part = |s: f32| breaks.iter().filter(|&&b| b < s).count();
        for (k, w) in edges.windows(2).enumerate() {
            let (s0, s1) = (w[0], w[1]);
            // Too little between an end's lots and a junction: it goes to a neighbour.
            let beside_end = k == 0 && breaks.contains(&s0) || k == last && breaks.contains(&s1);
            if beside_end && s1 - s0 < MIN_STRIP {
                continue;
            }
            let j = side.at[1..n].partition_point(|&t| t <= s0 + 1e-3);
            let (lane, from) = (side.lanes[j], side.at[j]);
            let length = self.road_len(lane / 2);
            // The first and last strip have what is left past the kerb's ends.
            let (r0, r1) = (
                if k == 0 { from } else { s0 },
                if k == last { len } else { s1 },
            );
            let local = |a: f32, b: f32| {
                let (a, b) = ((a - from).max(0.0), (b - from).min(length));
                if lane.is_multiple_of(2) {
                    (a, b)
                } else {
                    ((length - b).max(0.0), length - a)
                }
            };
            out.push(Stretch {
                lane,
                span: local(s0, s1),
                reach: local(r0, r1),
                land: None,
                part: part((s0 + s1) / 2.0),
                // By place, so a strip added or lost elsewhere on the street changes nothing.
                // Not quite to the nearest metre, or rounding would settle halves.
                roll: mix(key, u64::from(((s0 + s1) * 0.5 + 0.513) as u32) | 1 << 40),
            });
        }
    }

    /// The runs of lanes round `face` without a corner, where the street turns more than 30° at
    /// once, or a dead end. Without any, the street goes all the way round.
    pub(super) fn runs(&self, face: &[LaneId]) -> Vec<Vec<LaneId>> {
        let n = face.len();
        let corner = |j: usize| {
            let a = unit(self.leaving(face[(j + n - 1) % n] ^ 1));
            let b = unit(self.leaving(face[j]));
            -(a.0 * b.0 + a.1 * b.1) < STRAIGHT_COS
        };
        let first = (0..n).find(|&j| corner(j)).unwrap_or_else(|| {
            let start = |j: usize| self.lane_start(face[j]);
            (1..n).fold(0, |a, b| if west_first(start(b), start(a)) { b } else { a })
        });
        let mut out: Vec<Vec<LaneId>> = Vec::new();
        for k in 0..n {
            let j = (first + k) % n;
            match out.last_mut() {
                Some(run) if !corner(j) => run.push(face[j]),
                _ => out.push(vec![face[j]]),
            }
        }
        out
    }

    /// The lanes round block `i` itself, without those of dead ends' networks inside it.
    pub(super) fn ring_lanes(&self, i: usize) -> &[LaneId] {
        &self.lanes[self.lane_start[i] as usize..self.lane_start[i + 1] as usize]
    }

    /// Block `i` as a four-sided one: corners between 60° and 120° and straight sides. The
    /// shorter pair of opposite sides (the more north-south pair if they are about equal) are
    /// its flanks: lots face the other pair and reach back to the middle as rectangles. None
    /// for other blocks, or when lots couldn't reach across.
    pub(super) fn frame(&self, i: usize) -> Option<Frame> {
        let ring = self.ring_lanes(i);
        let dot = |a: Point, b: Point| a.0 * b.0 + a.1 * b.1;
        let runs = self.runs(ring);
        let sides: [Vec<LaneId>; 4] = runs.try_into().ok()?;
        let mut measured = Vec::with_capacity(4);
        for (k, lanes) in sides.iter().enumerate() {
            let begins = |l: LaneId| unit(self.leaving(l));
            let finishes = |l: LaneId| {
                let d = unit(self.leaving(l ^ 1));
                (-d.0, -d.1)
            };
            let (first, last) = (lanes[0], lanes[lanes.len() - 1]);
            let next = sides[(k + 1) % 4][0];
            // A side that bends, along a curve or at a junction, isn't straight.
            if dot(finishes(last), begins(next)).abs() > super::lots::RIGHT_COS
                || lanes
                    .iter()
                    .any(|&l| dot(begins(l), finishes(l)) < STRAIGHT_COS)
                || dot(begins(first), finishes(last)) < STRAIGHT_COS
            {
                return None;
            }
            let len: f32 = lanes.iter().map(|&l| self.road_len(l / 2)).sum();
            measured.push((len, sub(self.lane_start(last ^ 1), self.lane_start(first))));
        }
        // Which side comes first follows road IDs, so only what holds for a pair of sides may
        // decide, and the corner a dead heat is settled by (ADR 0090). `LEVEL` keeps rounding
        // from deciding either.
        const LEVEL: f32 = 0.1;
        let pair = |k: usize| measured[k].0 + measured[k + 2].0;
        let slant = |k: usize| {
            let steep = |k: usize| measured[k].1.1.abs() - measured[k].1.0.abs();
            steep(k) + steep(k + 2)
        };
        let (a, b, lean) = (pair(0), pair(1), slant(0) - slant(1));
        let flank = if a > b * 1.05 + LEVEL {
            1
        } else if b > a * 1.05 + LEVEL {
            0
        } else if lean.abs() > LEVEL {
            usize::from(lean < 0.0)
        } else {
            let corner = |k: usize| self.lane_start(sides[k][0]);
            (1..4).fold(0, |a, b| {
                if west_first(corner(b), corner(a)) {
                    b
                } else {
                    a
                }
            }) % 2
        };
        let reach = 2.0 * (super::LOT_REACH + ROAD_HALF_WIDTH) + LEVEL;
        if measured[flank].0 > reach || measured[flank + 2].0 > reach {
            return None;
        }
        Some(Frame { sides, flank })
    }
}
