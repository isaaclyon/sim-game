//! What makes one kind of land differ from another: where it rises, how hard its rock is and how
//! fast its soil creeps. Every number follows from the map's settings, and changes evenly with them.

use super::super::canvas::dist;
use super::super::climate::MapSettings;
use super::super::kind::MapKind;
use super::super::river::ease;
use super::frame::{Bent, Frame, noise, rough};
use super::peaks::{self, Peak};
use crate::geometry::Point;
use crate::rng::mix;

/// Up to this share of a bed of rock, how high the land is as a share of it.
const CUT: [(f32, f32); 5] = [
    (0.0, 0.0),
    (0.35, 0.08),
    (0.72, 0.40),
    (0.87, 0.95),
    (1.0, 1.0),
];
/// Metres of rock in a bed.
const THICK: f32 = 36.0;

/// What the land is made of.
#[derive(Clone, Copy, Debug)]
pub(super) struct Rock {
    /// How much of it lies in level beds, 0 to 1: hard ones stand out as cliffs with a bench on
    /// top, and water hardly cuts them.
    pub beds: f32,
    /// The slope it stands at.
    pub steepest: f32,
}

impl Rock {
    /// Square metres that must drain through a point before water cuts there: rills would saw a
    /// mesa's cliff into teeth.
    pub fn dry(&self) -> f32 {
        30_000.0 * self.beds
    }

    /// How fast rivers cut it.
    pub fn soft(&self) -> f32 {
        1.0 / (1.0 + 82.0 * self.beds * self.beds * self.beds)
    }

    /// The height worn land really has. Never turns a slope round, so water still runs where it did.
    pub fn stand(&self, h: f32) -> f32 {
        if self.beds <= 0.0 {
            return h;
        }
        let n = (h.max(0.0) / THICK).floor();
        let part = h.max(0.0) / THICK - n;
        let k = (1..CUT.len())
            .find(|&k| part <= CUT[k].0)
            .unwrap_or(CUT.len() - 1);
        let (a, b) = (CUT[k - 1], CUT[k]);
        let bed = THICK * (n + a.1 + (b.1 - a.1) * (part - a.0) / (b.0 - a.0));
        h + (bed - h) * self.beds
    }
}

/// How one map's land is made.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Recipe {
    /// Metres to about the highest top on the map.
    pub(super) peak: f32,
    /// Where the noise that places ranges of hills starts and is full.
    cover: (f32, f32),
    /// What rises between them, as a share.
    lowland: f32,
    /// Soil creep: square metres a step.
    pub(super) creep: f32,
    /// The same once at the end, streams and all: square metres.
    pub(super) soften: f32,
    pub(super) rock: Rock,
    /// The steepest between two neighbouring points of the finished land. Both ways at once a slope can
    /// be 1.42 times that; without cliffs asked for, still less than
    /// `CLIFF_GRADE`, so a road can go anywhere.
    pub(super) limit: f32,
    /// Level ground beside water ends this far from it at the least and most, metres.
    valley: (f32, f32),
    /// Half the width of a side valley's floor, metres per square root of a square metre it drains.
    pub(super) floor: f32,
    /// Drops of rain that finish the surface.
    pub(super) drops: u32,
    /// How much faster than hills the tops that stand out rise, on the map, and how far their feet
    /// reach, metres.
    pub(super) tops: [f32; 4],
    pub(super) foot: f32,
    /// The same past the map.
    pub(super) skyline: [f32; 3],
    /// How much higher mountains past the map stand than its own.
    beyond: f32,
    /// Square metres that must drain through a point before a stream shows.
    pub(super) spring: f32,
    /// The map itself stays level, and hills start some way past it.
    pub(in crate::land) level: bool,
}

/// Metres between ranges of hills.
const RANGE: f32 = 3300.0;

/// Where hills rise, 0 to 1, whatever the settings: rivers are laid through its low ground (`valley.rs`).
/// `seed` is what `raise` makes of the map's.
pub(in crate::land) fn ranges(seed: u64, p: Point) -> f32 {
    rough(mix(seed, 2), p, RANGE)
}

/// The first streets' ground is level this far from the middle, and the land is itself again from
/// the second, metres.
const SITE: (f32, f32) = (260.0, 1000.0);
/// Past a level map the land starts to rise here and is itself from the second, metres.
pub(super) const LEVEL: (f32, f32) = (3200.0, 7000.0);

fn mixed(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// `mixed` for what works as one over it.
fn blend(a: f32, b: f32, t: f32) -> f32 {
    1.0 / mixed(1.0 / a, 1.0 / b, t)
}

fn ramp(v: f32, from: f32, to: f32) -> f32 {
    ((v - from) / (to - from)).clamp(0.0, 1.0)
}

impl Recipe {
    pub fn of_kind(kind: MapKind) -> Self {
        let relief = match kind {
            MapKind::Hills | MapKind::HillyCoast => 0.55,
            _ => 0.0,
        };
        let made = Self::new(relief, 0.0, 0.0, 0.6, kind == MapKind::HillyCoast);
        made.dry_if(kind == MapKind::Flat)
    }

    pub fn of_settings(s: &MapSettings) -> Self {
        let share = |v: u8| f32::from(v) / 100.0;
        let dry = ramp(share(s.lushness), 0.40, 0.15) * ramp(share(s.warmth), 0.45, 0.75);
        Self::new(
            share(s.relief),
            share(s.cliffs),
            dry,
            share(s.lushness),
            s.shoreline > 0,
        )
        .dry_if(s.water == 0 && s.shoreline == 0 && s.lakes == 0)
    }

    /// A flat map without water promises that nothing is in the way: it has no streams.
    fn dry_if(mut self, no_water: bool) -> Self {
        if self.level && no_water {
            self.spring = f32::INFINITY;
        }
        self
    }

    /// Hills `relief` high, more or less `cliffs`, 0 to 1. On `dry` land those are mesas, and
    /// the less `lush` it is, the fewer its streams.
    fn new(relief: f32, cliffs: f32, dry: f32, lush: f32, sea: bool) -> Self {
        let high = relief.max(0.45 * cliffs);
        let level = high <= 0.0;
        let beds = dry * ramp(cliffs, 0.1, 0.6);
        let crag = ramp(cliffs, 0.0, 0.7) * (1.0 - beds);
        // Rolling land, then craggy, then in beds.
        let of =
            |rolling: f32, craggy: f32, bed: f32| mixed(mixed(rolling, craggy, crag), bed, beds);
        // In step with `Rock::soft`, or land with a few beds in it would be sharper than any other.
        let hard = beds * beds * beds;
        let per =
            |rolling: f32, craggy: f32, bed: f32| blend(blend(rolling, craggy, crag), bed, hard);
        let shore = if sea { 0.5 } else { 1.0 };
        let peak = if level {
            60.0
        } else {
            (18.0 + 150.0 * high + 40.0 * high * crag + 15.0 * high * beds).min(420.0 * high)
        };
        Self {
            peak,
            cover: (of(0.24, 0.32, 0.42), of(0.76, 0.62, 0.54)),
            lowland: of(0.16, 0.05, 0.0),
            creep: per(9000.0, 3000.0, 120.0),
            soften: per(450.0, 220.0, 40.0),
            rock: Rock {
                beds,
                steepest: of(0.45, 0.75, 0.3),
            },
            limit: of(0.245, 1.5, 1.5),
            valley: (
                of(90.0, 60.0, 60.0) * shore,
                of(700.0, 700.0, 420.0) * (0.5 + 0.5 * shore),
            ),
            floor: of(0.06, 0.10, 0.06),
            drops: (200_000.0 * crag) as u32,
            tops: [1.0, 0.6, crag, 0.7 * crag].map(|t| t * of(1.9, 1.6, 0.6)),
            foot: of(1900.0, 1500.0, 1300.0),
            skyline: [1.0, 0.8, 0.65].map(|t| t * of(3000.0, 2600.0, 1800.0) / peak),
            beyond: of(1000.0, 700.0, 700.0) / peak,
            spring: 1.3e6 * 0.36 / (lush * lush).max(0.0036),
            level,
        }
    }

    /// How much of its rise the land has at a point, `away` metres from water.
    fn rise(&self, seed: u64, map: &Frame, peaks: &[Peak], p: Point, away: f32) -> f32 {
        // Neither the valley floor nor the town's ground ends in a smooth line.
        let ragged = rough(mix(seed, 1), p, 900.0);
        let past = map.past(p);
        let shore = away * (0.5 + ragged);
        let open = if self.level {
            ease(past * (0.6 + 0.8 * ragged), LEVEL.0, LEVEL.1)
        } else {
            let site = dist(p, map.middle()) * (0.75 + 0.5 * ragged);
            ease(site, SITE.0, SITE.1)
        };
        let high = ranges(seed, p);
        // Between ranges a valley is broad, and where it cuts through one, narrow.
        let wide = self.valley.1 * (1.7 - 1.1 * high);
        let room = ease(shore, self.valley.0, wide.max(self.valley.0 + 150.0)) * open;
        let ranges = ease(high, self.cover.0, self.cover.1);
        let some = self.lowland + (1.0 - self.lowland) * ranges;
        // Mountains stand on the skyline, some near and some far, with gaps between them.
        let far = ease(noise(mix(seed, 4), p, 7500.0), 0.34, 0.72);
        let near = 2500.0 + 5000.0 * noise(mix(seed, 5), p, 6000.0);
        let more = self.beyond * far * (0.12 + 0.88 * ranges) * ease(past, near, near + 8000.0);
        let top = peaks::rise(seed, peaks, p);
        room * (some * (0.55 + 0.9 * noise(mix(seed, 3), p, RANGE * 0.45)) + more + top)
    }

    /// `rise` for every point of `f`, whose distances from water are `away`.
    pub(super) fn uplift(
        &self,
        seed: u64,
        map: &Frame,
        peaks: &[Peak],
        f: &Bent,
        away: &[f32],
    ) -> Vec<f32> {
        (0..away.len())
            .map(|k| self.rise(seed, map, peaks, f.at(k), away[k]))
            .collect()
    }

    /// How loose the soil is at every point: broad smooth hills in one place, narrow ones in another.
    pub(super) fn loose(&self, seed: u64, f: &Bent) -> Vec<f32> {
        (0..f.frame.len())
            .map(|k| {
                let n = rough(mix(seed, 6), f.at(k), 2400.0);
                0.35 + 4.8 * n * n * n
            })
            .collect()
    }
}

/// Lowers each value of `out` to the least of any other plus `rate` a metre on the way from it, near
/// enough.
pub(super) fn spread(f: &Frame, out: &mut [f32], rate: f32) {
    let (c, n) = (f.cols, f.len());
    let along = f.cell * rate;
    let across = along * 2f32.sqrt();
    for back in [false, true] {
        for k in 0..n {
            let i = k % c;
            let at = |k: usize| if back { n - 1 - k } else { k };
            let mut least = out[at(k)];
            if i > 0 {
                least = least.min(out[at(k - 1)] + along);
            }
            if k >= c {
                least = least.min(out[at(k - c)] + along);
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
}
