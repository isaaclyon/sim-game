//! The railway (ADR 0118): one line across the map that was here before the town, with a small
//! station. It is laid from the map's seed and saved as it lies. Nobody in town can move it. This
//! file knows where the track is and what may stand near it; the trains are in `world/rail/`.

mod rules;
pub(crate) use rules::FROM_PLATFORM;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::block::Rect;
use crate::check::{Check, ensure};
use crate::geometry::{Point, dist, lerp, project};
use crate::poly::Ring;
use crate::power::Footprint;

/// Half the ground the two tracks take, metres.
pub(crate) const HALF: f32 = 6.0;
/// Half the length of the platforms, and how much wider than the tracks they make the line there.
pub(crate) const PLATFORM: f32 = 46.0;
pub(crate) const PLATFORM_WIDE: f32 = 4.0;
/// Half the station building's side, metres.
pub(crate) const BUILDING: f32 = 8.0;
/// No lot takes the ground this far before the building, metres.
pub(crate) const FORECOURT: f32 = 24.0;
/// Side of a square of the index, metres.
const SQUARE: f32 = 64.0;

/// Where trains stop.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Station {
    /// Metres along the line of its middle.
    pub at: f32,
    /// Whether its building stands to the left of the line.
    pub left: bool,
}

/// Empty for towns without one: those from before there were any, and tests.
#[derive(Clone, Debug, Default)]
pub struct Rail {
    /// From end to end, both past the map, in pieces of some metres.
    line: Vec<Point>,
    station: Option<Station>,
    /// Those the town added (ADR 0120), which `world/rail/` keeps and saves.
    town: Vec<Station>,
    /// How far along each point of `line` is, metres.
    along: Vec<f32>,
    /// The pieces near each square of the land.
    near: BTreeMap<(i32, i32), Vec<u32>>,
}

/// What a save holds of it.
#[derive(Default, Serialize, Deserialize)]
pub(crate) struct SavedRail {
    line: Vec<Point>,
    station: Option<Station>,
}

/// The point of the line nearest to some place.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Nearest {
    /// Metres away, and metres along the line.
    pub away: f32,
    pub at: f32,
}

fn square(p: Point) -> (i32, i32) {
    ((p.0 / SQUARE).floor() as i32, (p.1 / SQUARE).floor() as i32)
}

impl Rail {
    pub(crate) fn new(line: Vec<Point>, station: Option<Station>) -> Self {
        let mut along = vec![0.0; line.len()];
        let mut near: BTreeMap<_, Vec<u32>> = BTreeMap::new();
        for i in 1..line.len() {
            let (a, b) = (line[i - 1], line[i]);
            along[i] = along[i - 1] + dist(a, b);
            let (p, q) = (
                square((a.0.min(b.0) - SQUARE, a.1.min(b.1) - SQUARE)),
                square((a.0.max(b.0) + SQUARE, a.1.max(b.1) + SQUARE)),
            );
            for x in p.0..=q.0 {
                for y in p.1..=q.1 {
                    near.entry((x, y)).or_default().push(i as u32 - 1);
                }
            }
        }
        Self {
            line,
            station,
            town: Vec::new(),
            along,
            near,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.line.is_empty()
    }

    /// Metres from end to end.
    pub(crate) fn length(&self) -> f32 {
        self.along.last().copied().unwrap_or(0.0)
    }

    pub(crate) fn station(&self) -> Option<Station> {
        self.station
    }

    /// The state's station, then those of the town.
    pub(crate) fn stations(&self) -> impl Iterator<Item = Station> + '_ {
        self.station.iter().chain(&self.town).copied()
    }

    pub(crate) fn set_town(&mut self, town: Vec<Station>) {
        self.town = town;
    }

    /// `[x, y]` per point of the line.
    pub fn write_line(&self, out: &mut Vec<f32>) {
        out.clear();
        out.extend(self.line.iter().flat_map(|p| [p.0, p.1]));
    }

    /// The point `at` metres along, and the unit direction of the line there.
    pub(crate) fn point(&self, at: f32) -> (Point, Point) {
        let i = self.along.partition_point(|&m| m <= at);
        let i = i.clamp(1, self.line.len() - 1);
        let (a, b) = (self.line[i - 1], self.line[i]);
        let length = (self.along[i] - self.along[i - 1]).max(1e-3);
        let p = lerp(a, b, (at - self.along[i - 1]) / length);
        (p, ((b.0 - a.0) / length, (b.1 - a.1) / length))
    }

    /// The nearest point of the line, if it is within `SQUARE` metres.
    pub(crate) fn nearest(&self, p: Point) -> Option<Nearest> {
        let pieces = self.near.get(&square(p))?;
        let on = |&i: &u32| {
            let i = i as usize;
            let (a, b) = (self.line[i], self.line[i + 1]);
            let t = project(a, b, p);
            Nearest {
                away: dist(lerp(a, b, t), p),
                at: self.along[i] + t * (self.along[i + 1] - self.along[i]),
            }
        };
        (pieces.iter().map(on))
            .filter(|n| n.away <= SQUARE)
            .min_by(|a, b| a.away.total_cmp(&b.away))
    }

    /// How far its ground reaches to each side `at` metres along.
    fn reach(&self, at: f32) -> f32 {
        let platform = self.stations().any(|s| (s.at - at).abs() < PLATFORM);
        if platform { HALF + PLATFORM_WIDE } else { HALF }
    }

    /// Metres from `p` to the railway's ground; below 0 on it, None far off.
    pub(crate) fn gap(&self, p: Point) -> Option<f32> {
        self.nearest(p).map(|n| n.away - self.reach(n.at))
    }

    /// Where the line from `a` to `b` crosses the railway: how far along `a`–`b`, `0..1`, metres
    /// along the line, and the sine of the angle between the two.
    pub(crate) fn crossings(&self, a: Point, b: Point) -> Vec<(f32, f32, f32)> {
        if self.line.is_empty() {
            return Vec::new();
        }
        let d = (b.0 - a.0, b.1 - a.1);
        let length = dist(a, b);
        // In steps no longer than a square, so that each one's square knows every piece it meets.
        let steps = (length / SQUARE).ceil().max(1.0);
        let mut pieces: Vec<u32> = (0..=steps as u32)
            .filter_map(|k| self.near.get(&square(lerp(a, b, k as f32 / steps))))
            .flatten()
            .copied()
            .collect();
        pieces.sort_unstable();
        pieces.dedup();
        let mut out: Vec<_> = (pieces.into_iter())
            .filter_map(|i| {
                let i = i as usize;
                let (p, q) = (self.line[i], self.line[i + 1]);
                let e = (q.0 - p.0, q.1 - p.1);
                let det = d.0 * e.1 - d.1 * e.0;
                let piece = self.along[i + 1] - self.along[i];
                if det == 0.0 || piece == 0.0 || length == 0.0 {
                    return None;
                }
                let f = (p.0 - a.0, p.1 - a.1);
                let t = (f.0 * e.1 - f.1 * e.0) / det;
                let u = (f.0 * d.1 - f.1 * d.0) / det;
                let meets = (0.0..=1.0).contains(&t) && (0.0..1.0).contains(&u);
                meets.then(|| (t, self.along[i] + u * piece, det.abs() / (length * piece)))
            })
            .collect();
        out.sort_by(|a, b| a.0.total_cmp(&b.0));
        out
    }

    pub(crate) fn buildings(&self) -> impl Iterator<Item = Footprint> + '_ {
        self.stations().map(|s| self.building_of(s))
    }

    /// A station building's ground: beside the platform, its door on the far side from the track.
    pub(crate) fn building_of(&self, s: Station) -> Footprint {
        let (p, u) = self.point(s.at);
        let side = if s.left { 1.0 } else { -1.0 };
        let front = (-u.1 * side, u.0 * side);
        let off = HALF + PLATFORM_WIDE + BUILDING;
        Footprint {
            centre: (p.0 + front.0 * off, p.1 + front.1 * off),
            front,
            half: BUILDING,
        }
    }

    /// The pieces of its ground that `rect` touches, as polygons to cut lots off with.
    pub(crate) fn rings_in(&self, rect: Rect) -> Vec<Ring> {
        let [x0, y0, x1, y1] = rect;
        let pieces = self.line.windows(2).enumerate().filter(|(_, w)| {
            let far = HALF + PLATFORM_WIDE;
            w[0].0.min(w[1].0) - far <= x1
                && w[0].0.max(w[1].0) + far >= x0
                && w[0].1.min(w[1].1) - far <= y1
                && w[0].1.max(w[1].1) + far >= y0
        });
        let mut rings: Vec<Ring> = pieces
            .map(|(i, w)| {
                let half = self.reach((self.along[i] + self.along[i + 1]) / 2.0);
                // A little longer, so that pieces at a bend leave no gap.
                let t = 0.5 / (self.along[i + 1] - self.along[i]).max(1.0);
                let (a, b) = (lerp(w[0], w[1], -t), lerp(w[0], w[1], 1.0 + t));
                crate::frontage::road_band(a, b, half, [false; 2])
            })
            .collect();
        // The building's ground, with a square before its door that reaches the street.
        rings.extend(self.buildings().map(|b| {
            let far = |m: f32| (b.centre.0 + b.front.0 * m, b.centre.1 + b.front.1 * m);
            let (back, front) = (far(-b.half), far(b.half + FORECOURT));
            crate::frontage::road_band(back, front, b.half + 3.0, [false; 2])
        }));
        rings
    }

    pub(crate) fn saved(&self) -> SavedRail {
        SavedRail {
            line: self.line.clone(),
            station: self.station,
        }
    }

    pub(crate) fn hash_into(&self, mix: &mut impl FnMut(u64)) {
        for p in &self.line {
            mix(u64::from(p.0.to_bits()) << 32 | u64::from(p.1.to_bits()));
        }
        if let Some(s) = self.station {
            mix(u64::from(s.at.to_bits()) << 1 | u64::from(s.left));
        }
    }
}

impl SavedRail {
    pub(crate) fn restore(self, [x0, y0, x1, y1]: Rect) -> Result<Rail, &'static str> {
        self.check([x0, y0, x1, y1])?;
        let rail = Rail::new(self.line, self.station);
        let fits =
            (rail.station).is_none_or(|s| s.at > PLATFORM && s.at < rail.length() - PLATFORM);
        ensure(fits, "railway station")?;
        Ok(rail)
    }

    fn check(&self, [x0, y0, x1, y1]: Rect) -> Check {
        const FAR: f32 = 5000.0;
        let on = |p: &Point| {
            (x0 - FAR..=x1 + FAR).contains(&p.0) && (y0 - FAR..=y1 + FAR).contains(&p.1)
        };
        ensure(self.line.len() != 1, "railway line")?;
        ensure(
            self.line.len() <= 10_000 && self.line.iter().all(on),
            "railway line",
        )?;
        let apart = |w: &[Point]| dist(w[0], w[1]) > 0.1;
        ensure(self.line.windows(2).all(apart), "railway line")?;
        ensure(
            (self.station).is_none_or(|s| s.at.is_finite() && !self.line.is_empty()),
            "railway station",
        )
    }
}
