//! Tops that stand out (ADR 0105): a few on the map, where there is room for them away from water and
//! the first streets, and a few greater ones on the skyline past it. Each is only land that rises
//! faster, so rivers cut its ridges and valleys as they do any other's.

use super::super::canvas::dist;
use super::super::river::ease;
use super::frame::{Frame, noise};
use super::shape::{Recipe, ranges};
use crate::geometry::Point;
use crate::rng::mix;

/// One top: where, how far its foot reaches and how much more the land rises in its middle.
#[derive(Clone, Copy, Debug)]
pub(super) struct Peak {
    at: Point,
    reach: f32,
    much: f32,
}

/// Places tried for each.
const TRIES: u64 = 70;
/// How far from the middle of the map its own tops stand, and at least from its edge, metres.
const NEAR: f32 = 1900.0;
const RIM: f32 = 500.0;
/// How far past the edge those on the skyline stand, metres.
const FAR: (f32, f32) = (1900.0, 5200.0);
/// Water this near leaves no room for one, on the map and past it, metres.
const SHORE: (f32, f32) = (750.0, 1500.0);

/// Chooses them. `away` has the metres from water at every point of `f`.
pub(super) fn place(seed: u64, map: &Frame, recipe: &Recipe, f: &Frame, away: &[f32]) -> Vec<Peak> {
    let middle = map.middle();
    let far = map.far();
    let half = ((far.0 - map.x0) / 2.0, (far.1 - map.y0) / 2.0);
    let mut out: Vec<Peak> = Vec::new();
    let near = recipe.tops.iter().map(|&much| (false, recipe.foot, much));
    let skyline = recipe.skyline.iter().map(|&much| (true, 3600.0, much));
    for (n, (past, reach, much)) in near.chain(skyline).enumerate() {
        if much <= 0.0 {
            continue;
        }
        let mut best: Option<(f32, Point)> = None;
        for k in 0..TRIES {
            let dice = mix(mix(seed, 60 + n as u64), k);
            let roll = |n: u32| (dice >> (16 * n) & 0xffff) as f32 / 65_536.0;
            let more = if past { FAR.1 } else { -RIM };
            let p = (
                middle.0 + (2.0 * roll(0) - 1.0) * (half.0 + more),
                middle.1 + (2.0 * roll(1) - 1.0) * (half.1 + more),
            );
            let shore = away[f.nearest(p)];
            let (room, fits) = if past {
                (SHORE.1, map.past(p) > FAR.0 && map.past(p) < FAR.1)
            } else {
                (SHORE.0, dist(p, middle) > NEAR)
            };
            // Apart from each other, and in another direction as seen from the town.
            let clear = out.iter().all(|o| {
                let (a, b) = (dist(o.at, middle), dist(p, middle));
                let (x, y) = (
                    (o.at.0 - middle.0) / a - (p.0 - middle.0) / b,
                    (o.at.1 - middle.1) / a - (p.1 - middle.1) / b,
                );
                dist(o.at, p) > 0.8 * (o.reach + reach) && x * x + y * y > 0.35
            });
            if !fits || !clear || shore < room {
                continue;
            }
            // Where hills are anyway, but not so far that it is lost behind them.
            let score = ranges(seed, p) + 0.25 * roll(2) + 0.15 * (shore / 2500.0).min(1.0)
                - 0.10 * dist(p, middle) / half.0;
            if best.is_none_or(|(most, _)| score > most) {
                best = Some((score, p));
            }
        }
        if let Some((_, at)) = best {
            out.push(Peak { at, reach, much });
        }
    }
    out
}

/// How much more the land rises at `p` for the tops near it.
pub(super) fn rise(seed: u64, peaks: &[Peak], p: Point) -> f32 {
    let mut out = 0.0;
    for (n, peak) in peaks.iter().enumerate() {
        if (p.0 - peak.at.0).abs() > 1.4 * peak.reach || (p.1 - peak.at.1).abs() > 1.4 * peak.reach
        {
            continue;
        }
        // No foot is round.
        let bent = 0.65 + 0.7 * noise(mix(seed, 50 + n as u64), p, peak.reach * 0.55);
        let t = (1.0 - dist(p, peak.at) / (peak.reach * bent)).max(0.0);
        out += peak.much * (0.35 * ease(t, 0.0, 1.0) + 0.65 * t * t);
    }
    out
}
