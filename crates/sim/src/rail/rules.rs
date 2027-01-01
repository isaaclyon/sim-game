//! What may stand near the track: roads only cross it on the level, well away from junctions.

use super::{HALF, PLATFORM, Rail};
use crate::frontage::taken;
use crate::geometry::{Point, Shape, dist, lerp};
use crate::road::RoadClass;

/// The sine of the sharpest angle a road may cross the track at.
const SQUARE_ENOUGH: f32 = 0.7;
/// A crossing keeps this far from the ends of its road, metres: a car that waits at the junction
/// beyond must be clear of the trains.
pub(crate) const FROM_ENDS: f32 = 32.0;
/// And this far from the platforms.
const FROM_PLATFORM: f32 = 12.0;

impl Rail {
    /// Whether a road along `leg` gets in the way of the trains. Every road keeps as far off as a
    /// main road has to, so that it may become one.
    pub(crate) fn bars(&self, leg: Shape) -> bool {
        if self.is_empty() {
            return false;
        }
        let half = taken(RoadClass::Main);
        let lengths = leg.lengths();
        let whole = lengths.last().copied().unwrap_or(0.0);
        let mut crossings = Vec::new();
        for (i, (_, a, _, b)) in leg.segments().enumerate() {
            for (t, at, sine) in self.crossings(a, b) {
                let on = lengths[i] + t * dist(a, b);
                let platform = (self.station())
                    .is_some_and(|s| (s.at - at).abs() < PLATFORM + FROM_PLATFORM + half);
                if sine < SQUARE_ENOUGH || on.min(whole - on) < FROM_ENDS || platform {
                    return true;
                }
                crossings.push((on, (half + HALF) / sine + 6.0));
            }
        }
        let mut before = 0.0;
        for (_, a, _, b) in leg.segments() {
            let length = dist(a, b);
            let steps = (length / 4.0).ceil().max(1.0);
            for k in 0..=steps as u32 {
                let t = k as f32 / steps;
                let p = lerp(a, b, t);
                let on = before + t * length;
                let near = self.gap(p).is_some_and(|gap| gap < half);
                if near && !crossings.iter().any(|&(c, room)| (c - on).abs() <= room) {
                    return true;
                }
            }
            before += length;
        }
        false
    }

    /// Whether a junction at `p` on the road along `leg` would be too near its level crossing.
    pub(crate) fn crossed_near(&self, leg: Shape, p: Point) -> bool {
        leg.segments().any(|(_, a, _, b)| {
            (self.crossings(a, b).iter()).any(|&(t, ..)| dist(lerp(a, b, t), p) < FROM_ENDS)
        })
    }

    /// Whether the area in `ring` overlaps the railway.
    pub(crate) fn touches(&self, ring: &[Point]) -> bool {
        if self.is_empty() || ring.is_empty() {
            return false;
        }
        (0..ring.len()).any(|i| {
            let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
            let steps = (dist(a, b) / 2.0).ceil().max(1.0);
            !self.crossings(a, b).is_empty()
                || (0..=steps as u32).any(|k| {
                    let p = lerp(a, b, k as f32 / steps);
                    self.gap(p).is_some_and(|gap| gap < -0.05)
                })
        }) || self.building().is_some_and(|b| b.hits_ring(ring))
    }
}
