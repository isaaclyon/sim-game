//! What the land is made of and where it rises: the part of the recipe a map maker chooses. The
//! rivers of `flow` make the rest.

use super::super::river::ease;
use super::frame::{Bent, Frame, dist, noise, rough};
use crate::geometry::Point;
use crate::rng::mix;

/// How hard the rock is, and how steep it stands.
#[derive(Clone, Copy, Debug)]
pub enum Rock {
    /// The same all through, standing at this slope at most.
    Even(f32),
    /// Level beds this thick in metres, a hard one on top of each: rivers cut the land as if it
    /// were even, letting through this share of all wear, and `beds` then makes mesas of it.
    Beds { soft: f32, thick: f32 },
}

impl Rock {
    /// Square metres that must drain through a point before water cuts there: rills would saw a
    /// mesa's cliff into teeth.
    pub(super) fn dry(&self) -> f32 {
        match self {
            Self::Even(_) => 0.0,
            Self::Beds { .. } => 30_000.0,
        }
    }

    /// How fast rivers cut rock, and the slope it stands at.
    pub(super) fn wears(&self) -> (f32, f32) {
        match *self {
            Self::Even(steepest) => (1.0, steepest),
            Self::Beds { soft, .. } => (soft, 0.3),
        }
    }

    /// The height worn land really has: level beds stand out as cliffs with scree below and a
    /// bench on top. Never turns a slope round, so water still runs where it did.
    pub(super) fn beds(&self, h: f32) -> f32 {
        // Up to this share of a bed, how high the land is as a share of it.
        const CUT: [(f32, f32); 5] = [
            (0.0, 0.0),
            (0.35, 0.08),
            (0.72, 0.40),
            (0.87, 0.95),
            (1.0, 1.0),
        ];
        let Self::Beds { thick, .. } = *self else {
            return h;
        };
        let n = (h.max(0.0) / thick).floor();
        let part = h.max(0.0) / thick - n;
        let k = (1..CUT.len())
            .find(|&k| part <= CUT[k].0)
            .unwrap_or(CUT.len() - 1);
        let (a, b) = (CUT[k - 1], CUT[k]);
        thick * (n + a.1 + (b.1 - a.1) * (part - a.0) / (b.0 - a.0))
    }
}

/// How one kind of landscape is made. All of it could follow from the New Town sliders.
#[derive(Clone, Copy, Debug)]
pub struct Recipe {
    pub name: &'static str,
    /// Metres to about the highest top on the map.
    pub peak: f32,
    /// Metres between ranges of hills, and where the noise that places them starts and is full.
    pub range: f32,
    pub cover: (f32, f32),
    /// What rises between them, as a share.
    pub lowland: f32,
    /// Soil creep: square metres a step.
    pub creep: f32,
    /// The same once at the end, streams and all: square metres.
    pub soften: f32,
    pub rock: Rock,
    /// Level ground beside water ends this far from it at the least and most, metres.
    pub valley: (f32, f32),
    /// Half the width of a side valley's floor, metres per square root of a square metre it drains.
    pub floor: f32,
    /// How much higher it rises far from the map.
    pub beyond: f32,
    /// Starts as a plateau that rivers cut into, instead of rising as they cut.
    pub plateau: bool,
    /// Drops of rain that finish the surface, and none for none.
    pub drops: u32,
}

/// The first streets' ground is level this far from the middle, and the land is itself again from
/// the second, metres.
pub(super) const SITE: (f32, f32) = (260.0, 1000.0);

impl Recipe {
    pub const ROLLING: Self = Self {
        name: "rolling",
        peak: 100.0,
        range: 2600.0,
        cover: (0.22, 0.75),
        lowland: 0.14,
        creep: 6000.0,
        soften: 450.0,
        rock: Rock::Even(0.45),
        valley: (90.0, 700.0),
        floor: 0.06,
        beyond: 2.6,
        plateau: false,
        drops: 0,
    };
    pub const ALPINE: Self = Self {
        name: "alpine",
        peak: 195.0,
        range: 4200.0,
        cover: (0.32, 0.62),
        lowland: 0.05,
        creep: 3000.0,
        soften: 220.0,
        rock: Rock::Even(0.75),
        valley: (90.0, 800.0),
        floor: 0.10,
        beyond: 1.2,
        plateau: false,
        drops: 200_000,
    };
    pub const DESERT: Self = Self {
        name: "desert",
        peak: 110.0,
        range: 2300.0,
        cover: (0.42, 0.54),
        lowland: 0.0,
        creep: 120.0,
        soften: 40.0,
        rock: Rock::Beds {
            soft: 0.012,
            thick: 36.0,
        },
        valley: (60.0, 420.0),
        floor: 0.06,
        beyond: 1.0,
        plateau: true,
        drops: 0,
    };
    pub const COAST: Self = Self {
        name: "coast",
        peak: 95.0,
        range: 2600.0,
        cover: (0.28, 0.70),
        lowland: 0.08,
        creep: 5000.0,
        soften: 420.0,
        rock: Rock::Even(0.6),
        valley: (40.0, 520.0),
        floor: 0.05,
        beyond: 2.2,
        plateau: false,
        drops: 0,
    };

    /// How much of its rise the land has at a point, `away` metres from water.
    fn rise(&self, seed: u64, map: &Frame, p: Point, away: f32) -> f32 {
        // Neither the valley floor nor the town's ground ends in a smooth line.
        let ragged = rough(mix(seed, 1), p, 900.0);
        let site = dist(p, map.middle()) * (0.75 + 0.5 * ragged);
        let shore = away * (0.5 + ragged);
        let room = ease(shore, self.valley.0, self.valley.1) * ease(site, SITE.0, SITE.1);
        let ranges = ease(
            rough(mix(seed, 2), p, self.range),
            self.cover.0,
            self.cover.1,
        );
        let far = map.far();
        let out = (map.x0 - p.0)
            .max(p.0 - far.0)
            .max(map.y0 - p.1)
            .max(p.1 - far.1);
        let more = 1.0 + self.beyond * ease(out, 0.0, 14_000.0);
        let some = self.lowland + (1.0 - self.lowland) * ranges;
        room * more * some * (0.6 + 0.8 * noise(mix(seed, 3), p, self.range * 0.4))
    }

    /// `rise` for every point of `f`, whose distances from water are `away`.
    pub(super) fn uplift(&self, seed: u64, map: &Frame, f: &Bent, away: &[f32]) -> Vec<f32> {
        (0..away.len())
            .map(|k| self.rise(seed, map, f.at(k), away[k]))
            .collect()
    }
}

/// Metres from each point to the nearest where `wet`, near enough.
pub(super) fn away(f: &Frame, wet: &[bool]) -> Vec<f32> {
    let mut out: Vec<f32> = wet.iter().map(|&w| if w { 0.0 } else { 1e9 }).collect();
    let (c, n) = (f.cols, f.len());
    let across = f.cell * 2f32.sqrt();
    for back in [false, true] {
        for k in 0..n {
            let i = k % c;
            let at = |k: usize| if back { n - 1 - k } else { k };
            let mut least = out[at(k)];
            if i > 0 {
                least = least.min(out[at(k - 1)] + f.cell);
            }
            if k >= c {
                least = least.min(out[at(k - c)] + f.cell);
                if i > 0 {
                    least = least.min(out[at(k - c - 1)] + across);
                }
                if i + 1 < c {
                    least = least.min(out[at(k - c + 1)] + across);
                }
            }
            out[at(k)] = least;
        }
    }
    out
}
