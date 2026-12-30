//! Which shore of the sea is rock and which is sand (ADR 0107): points, islets and steep ground by the
//! water are rock, coves and smooth stretches sand. Read from the finished outline, so it holds for
//! towns of any age and is no part of a save. Only adds, multiplies, divides and takes square roots.

use super::Land;
use super::river::ease;
use crate::geometry::{Point, dist, lerp};

/// How far a point of the shore stands out past the line between the places this many metres along it
/// both ways, as a share of that: from the second it begins to be rock, from the third all of it is.
const POINTS: [(f32, f32, f32); 2] = [(70.0, 0.17, 0.36), (170.0, 0.2, 0.42)];
/// The same the other way round: a cove is sand however steep the land behind it.
const COVE: (f32, f32) = (0.04, 0.16);
/// How steep the land behind is, over this many metres, when it begins to be rock and when all of it is.
const BEHIND: f32 = 45.0;
const STEEP: (f32, f32) = (0.1, 0.19);
/// It is evened out over this many metres both ways, and what is left in between is mostly one or the other.
const EVEN: f32 = 45.0;
const SPLIT: (f32, f32) = (0.3, 0.6);
/// Shores leave the map as sand, this far from its edge, metres.
const EDGE: (f32, f32) = (90.0, 220.0);
/// A beach needs shore with less rock than this, of 255.
const BEACH: u8 = 60;

/// A closed line, asked for points along it.
struct Round<'a> {
    ring: &'a [Point],
    along: Vec<f32>,
    length: f32,
}

impl<'a> Round<'a> {
    fn new(ring: &'a [Point]) -> Self {
        let mut along = Vec::with_capacity(ring.len());
        let mut length = 0.0;
        for (k, &p) in ring.iter().enumerate() {
            along.push(length);
            length += dist(p, ring[(k + 1) % ring.len()]);
        }
        Self {
            ring,
            along,
            length,
        }
    }

    /// The piece `at` metres along is on, and how far along that piece.
    fn piece(&self, at: f32) -> (usize, f32) {
        let mut at = at % self.length;
        if at < 0.0 {
            at += self.length;
        }
        let k = self.along.partition_point(|&a| a <= at).max(1) - 1;
        let end = self.along.get(k + 1).copied().unwrap_or(self.length);
        let long = (end - self.along[k]).max(1e-3);
        (k, ((at - self.along[k]) / long).min(1.0))
    }

    fn point(&self, at: f32) -> Point {
        let (k, t) = self.piece(at);
        lerp(self.ring[k], self.ring[(k + 1) % self.ring.len()], t)
    }

    /// How far point `k` stands out to sea past the line between the places `reach` metres along both
    /// ways, as a share of `reach`; negative in a cove.
    fn out(&self, k: usize, reach: f32) -> f32 {
        // Half way round an islet is as far as two places can be apart.
        let reach = reach.min(self.length / 4.0);
        let (at, p) = (self.along[k], self.ring[k]);
        let (a, b) = (self.point(at - reach), self.point(at + reach));
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let long = (dx * dx + dy * dy).sqrt().max(1.0);
        // The sea is on the left.
        ((p.1 - a.1) * dx - (p.0 - a.0) * dy) / long / reach
    }
}

impl Land {
    /// How much of the shore at each point of each ring is rock, 0 to 255; 0 off the sea.
    pub(crate) fn rocky(&self) -> &[Vec<u8>] {
        self.rocky.get_or_init(|| {
            let sea = self.heights.iter().any(|&h| h < super::BED);
            (self.rings.iter())
                .map(|ring| match sea {
                    true => self.rocky_ring(ring),
                    false => vec![0; ring.len()],
                })
                .collect()
        })
    }

    /// `rocky`, one ring after the other, in the order of `write_river`.
    pub fn write_rocky(&self, out: &mut Vec<u8>) {
        out.clear();
        out.extend(self.rocky().iter().flatten());
    }

    fn rocky_ring(&self, ring: &[Point]) -> Vec<u8> {
        let round = Round::new(ring);
        let edges = self.edges();
        let raw: Vec<f32> = (0..ring.len())
            .map(|k| {
                let p = ring[k];
                let rim = (p.0 - edges[0])
                    .min(p.1 - edges[1])
                    .min(edges[2] - p.0)
                    .min(edges[3] - p.1);
                let inside = ease(rim, EDGE.0, EDGE.1);
                if inside <= 0.0 {
                    return 0.0;
                }
                let mut rock = 0.0f32;
                let mut cove = 0.0f32;
                for (reach, from, to) in POINTS {
                    let out = round.out(k, reach);
                    rock = rock.max(ease(out, from, to));
                    cove = cove.max(ease(-out, COVE.0, COVE.1));
                }
                let (a, b) = (
                    round.point(round.along[k] - 30.0),
                    round.point(round.along[k] + 30.0),
                );
                let long = dist(a, b).max(1.0);
                let back = (
                    p.0 + (b.1 - a.1) / long * BEHIND,
                    p.1 - (b.0 - a.0) / long * BEHIND,
                );
                let steep = ease(self.height(back) / BEHIND, STEEP.0, STEEP.1);
                let rock = rock.max(steep) * (1.0 - cove) * inside;
                if rock > 0.0 && self.sea_within(p, super::shore::OFFSHORE_M) {
                    rock
                } else {
                    0.0
                }
            })
            .collect();
        (0..ring.len())
            .map(|k| {
                let mut sum = 0.0;
                for step in -4..=4 {
                    let (i, t) = round.piece(round.along[k] + step as f32 * EVEN / 4.0);
                    let next = raw[(i + 1) % raw.len()];
                    sum += raw[i] + (next - raw[i]) * t;
                }
                (ease(sum / 9.0, SPLIT.0, SPLIT.1) * 255.0) as u8
            })
            .collect()
    }

    /// Whether the piece of shore from point `k` of ring `r` is sand enough for a beach.
    pub(super) fn sandy(&self, r: usize, k: usize) -> bool {
        let rocky = &self.rocky()[r];
        rocky[k].max(rocky[(k + 1) % rocky.len()]) < BEACH
    }
}
