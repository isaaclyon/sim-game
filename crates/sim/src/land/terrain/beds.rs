//! The level beds of rock a mesa is made of: no two as thick or as hard, so that a hill among them does
//! not look like a contour map. A few hard ones stand out as cliffs wherever they are cut; the soft ones
//! between them make low ledges that come and go, and run into one another.

use super::super::river::ease;
use super::frame::noise;
use crate::geometry::Point;
use crate::rng::mix;

/// Up to this share of a hard bed, how high the land is as a share of it.
const CUT: [(f32, f32); 5] = [
    (0.0, 0.0),
    (0.35, 0.08),
    (0.72, 0.40),
    (0.87, 0.95),
    (1.0, 1.0),
];
/// Metres of rock in a hard bed and in a soft one, at the least and most.
const HARD: (f32, f32) = (32.0, 58.0);
const SOFT: (f32, f32) = (9.0, 25.0);
/// At most this many soft ones lie between two hard ones.
const BETWEEN: usize = 2;
/// The beds go on as they are above the highest.
const COUNT: usize = 40;
/// Metres between places where beds are thicker and where they are thinner.
const BROAD: f32 = 2300.0;

#[derive(Clone, Copy)]
struct Bed {
    /// Its top, metres, and how that rises and falls from place to place.
    top: f32,
    sway: [f32; 2],
    hard: bool,
    /// How hard it is, and how that changes from place to place.
    hardness: f32,
    fades: [f32; 2],
}

pub(super) struct Beds {
    seed: u64,
    /// How much of the rock lies in beds, 0 to 1.
    much: f32,
    all: Vec<Bed>,
}

impl Beds {
    pub fn new(seed: u64, much: f32) -> Self {
        let mut all = Vec::new();
        let mut top = 0.0;
        // The lowest is hard or the one above it is: that is what most mesas stand on.
        let mut soft = BETWEEN - 1;
        for n in 0..if much > 0.0 { COUNT } else { 0 } {
            let dice = mix(mix(seed, 90), n as u64);
            let roll = |n: u32| (dice >> (10 * n) & 0x3ff) as f32 / 1023.0;
            let hard = soft >= BETWEEN || roll(0) < 0.42;
            soft = if hard { 0 } else { soft + 1 };
            let range = if hard { HARD } else { SOFT };
            let thick = range.0 + (range.1 - range.0) * roll(1);
            top += thick;
            let either = |v: f32| 2.0 * v - 1.0;
            // A soft bed's top moves by more than it is thick, so in places nothing is left of it.
            let sway = [either(roll(2)), either(roll(3))].map(|v| v * 22.0);
            all.push(Bed {
                top,
                sway,
                hard,
                hardness: if hard { 1.0 } else { 0.25 + 0.6 * roll(4) },
                fades: [either(roll(5)), either(roll(2))],
            });
        }
        Self { seed, much, all }
    }

    /// The height land worn down to `h` at `p` really has.
    pub fn stand(&self, h: f32, p: Point) -> f32 {
        if self.much <= 0.0 || h <= 0.0 {
            return h;
        }
        let at = [0, 1].map(|n| noise(mix(self.seed, 92 + n), p, BROAD) - 0.5);
        let sum = |by: [f32; 2]| by[0] * at[0] + by[1] * at[1];
        let mut foot = 0.0f32;
        for bed in &self.all {
            // Nothing is worn away under what lies on it.
            let top = (bed.top + sum(bed.sway)).max(foot);
            if h > top {
                foot = top;
                continue;
            }
            let thick = top - foot;
            if thick <= 0.0 {
                return h;
            }
            let part = (h - foot) / thick;
            let k = (1..CUT.len())
                .find(|&k| part <= CUT[k].0)
                .unwrap_or(CUT.len() - 1);
            let (a, b) = (CUT[k - 1], CUT[k]);
            let cut = foot + thick * (a.1 + (b.1 - a.1) * (part - a.0) / (b.0 - a.0));
            let here = ease(0.5 + 1.8 * sum(bed.fades), 0.1, 0.9);
            let firm = if bed.hard { 0.75 + 0.25 * here } else { here };
            return h + (cut - h) * self.much * bed.hardness * firm;
        }
        h
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn beds_differ_in_thickness_and_hardness() {
        for seed in 1..9 {
            let beds = Beds::new(seed, 1.0);
            let mut foot = 0.0;
            let thick: Vec<f32> = (beds.all.iter())
                .map(|b| b.top - std::mem::replace(&mut foot, b.top))
                .collect();
            let of = |v: f32, by: fn(f32, f32) -> f32| thick.iter().copied().fold(v, by);
            assert!(of(0.0, f32::max) > 3.0 * of(f32::MAX, f32::min), "{seed}");
            // A few strong ones, and never a stack of them alone.
            let hard = beds.all.iter().filter(|b| b.hard).count();
            assert!(
                (COUNT / 3..COUNT * 7 / 10).contains(&hard),
                "{seed}: {hard}"
            );
        }
    }

    #[test]
    fn higher_land_stays_higher_and_plain_rock_stays_as_it_is() {
        let (cut, plain) = (Beds::new(3, 1.0), Beds::new(3, 0.0));
        for place in 0..200 {
            let p = (place as f32 * 97.0, place as f32 * -61.0);
            let mut last = 0.0;
            for n in 0..600 {
                let h = n as f32 * 0.5;
                let stands = cut.stand(h, p);
                assert!(stands >= last - 0.01, "{h} at {p:?}: {stands} under {last}");
                last = stands;
                assert_eq!(plain.stand(h, p), h);
            }
        }
    }
}
