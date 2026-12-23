//! What each kind of plant is, gives and does to its neighbours (ADR 0041, 0073). When to build
//! which, and the numbers behind it, are in ADR 0073 and checked by `tests/power_balance`.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[repr(u8)]
pub enum PlantKind {
    /// Steady and strong, with the worst air.
    Coal = 0,
    /// Follows the day clock; nothing at night.
    Solar = 1,
    /// Follows a smooth, seeded wind signal.
    Wind = 2,
    /// Makes only what the rest of its grid cannot, and pays for that fuel.
    Gas = 3,
    /// Steady, clean and quiet; dear for what it gives.
    Geothermal = 4,
    /// The most power of all, clean and very dear.
    Nuclear = 5,
    /// Makes nothing: keeps its grid's spare power for later.
    Battery = 6,
}

impl PlantKind {
    pub const ALL: [Self; 7] = [
        Self::Coal,
        Self::Solar,
        Self::Wind,
        Self::Gas,
        Self::Geothermal,
        Self::Nuclear,
        Self::Battery,
    ];

    pub fn from_u8(v: u8) -> Option<Self> {
        Self::ALL.get(v as usize).copied()
    }

    /// Half the side of the square footprint, metres.
    pub fn half_size(self) -> f32 {
        match self {
            Self::Coal => 22.0,
            Self::Solar => 16.0,
            Self::Wind => 5.0,
            Self::Gas => 14.0,
            Self::Geothermal => 12.0,
            Self::Nuclear => 40.0,
            Self::Battery => 6.0,
        }
    }

    /// Whether it must stand beside a road, and so snaps to one (ADR 0042).
    pub fn beside_road(self) -> bool {
        matches!(self, Self::Coal | Self::Gas | Self::Nuclear | Self::Battery)
    }

    /// Industrial jobs it adds to demand (ADR 0025). Nobody is assigned to them yet.
    pub fn jobs(self) -> u32 {
        match self {
            Self::Coal => 40,
            Self::Gas => 10,
            Self::Nuclear => 80,
            _ => 0,
        }
    }

    /// The most it ever gives, in the units of a building's power demand. 0 for a battery,
    /// which gives whatever it holds.
    pub fn peak(self) -> u32 {
        match self {
            Self::Coal => 36_000,
            Self::Solar => 8_000,
            Self::Wind => 4_000,
            Self::Gas => 12_000,
            Self::Geothermal => 6_000,
            Self::Nuclear => 80_000,
            Self::Battery => 0,
        }
    }

    /// What it can always give, day or night, whatever the wind.
    pub fn least(self) -> u32 {
        match self {
            Self::Solar => 0,
            Self::Wind => self.peak() / 5,
            _ => self.peak(),
        }
    }

    /// What it can be counted on for with enough batteries.
    pub fn with_batteries(self) -> u32 {
        match self {
            // Just below its mean of a third, so that batteries run down still refill.
            Self::Solar => self.peak() * 8 / 25,
            // Below its mean of 3/5: at the mean, calm spells would empty any battery in time.
            Self::Wind => self.peak() / 2,
            _ => self.peak(),
        }
    }

    /// What it stores when full, in units for one output step.
    pub fn capacity(self) -> u32 {
        if self == Self::Battery { 192_000 } else { 0 }
    }

    /// Fuel for one unit for one clock hour, cents. Paid only for what it makes.
    pub fn fuel_cents(self) -> i64 {
        if self == Self::Gas { 2 } else { 0 }
    }

    /// Air and noise pollution, in a factory's units (ADR 0044). Neither follows output.
    pub fn emission(self) -> (f32, f32) {
        match self {
            Self::Coal => (4.0, 1.0),
            Self::Gas => (0.6, 0.6),
            _ => (0.0, 0.0),
        }
    }

    /// What it gives unasked at `clock_secs` (see `clock::clock_seconds`): 0 for gas, which
    /// waits for a shortfall, and batteries. Integer math, so every target agrees.
    pub fn output(self, seed: u64, clock_secs: u64) -> u32 {
        let peak = u64::from(self.peak());
        let permille = match self {
            Self::Coal | Self::Geothermal | Self::Nuclear => 1000,
            Self::Gas | Self::Battery => 0,
            Self::Solar => {
                // A parabola from 06:00 to 18:00, full at noon.
                let s = clock_secs % 86_400;
                if !(6 * 3600..18 * 3600).contains(&s) {
                    0
                } else {
                    let t = (s - 6 * 3600) * 1000 / (12 * 3600);
                    4 * t * (1000 - t) / 1000
                }
            }
            Self::Wind => {
                let hour = clock_secs / 3600;
                let f = (clock_secs % 3600) * 1000 / 3600;
                let ease = f * f * (3000 - 2 * f) / 1_000_000;
                let (a, b) = (wind(seed, hour), wind(seed, hour + 1));
                (a * (1000 - ease) + b * ease) / 1000
            }
        };
        (peak * permille / 1000) as u32
    }
}

/// Wind strength for an hour, 200–1000 per mille, from the seed alone (SplitMix64).
fn wind(seed: u64, hour: u64) -> u64 {
    let mut z = (seed ^ 0x771d_5eed).wrapping_add(hour.wrapping_mul(0x9E37_79B9_7F4A_7C15));
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    200 + (z ^ (z >> 31)) % 801
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::power::OUTPUT_STEP_S;

    #[test]
    fn solar_follows_the_sun() {
        let at = |h: u64| PlantKind::Solar.output(1, h * 3600);
        assert_eq!(at(3), 0);
        assert_eq!(at(12), 8_000);
        assert!(at(8) > 0 && at(8) < at(10));
        assert_eq!(at(20), 0);
        assert_eq!(PlantKind::Solar.output(1, 86_400 + 12 * 3600), 8_000);
    }

    #[test]
    fn wind_varies_smoothly_and_never_stops() {
        let mut last = PlantKind::Wind.output(7, 0);
        let mut seen = std::collections::BTreeSet::new();
        for step in 1..=(48 * 6) {
            let out = PlantKind::Wind.output(7, step * OUTPUT_STEP_S);
            assert!((800..=4000).contains(&out));
            assert!(out.abs_diff(last) <= 800, "jumped from {last} to {out}");
            seen.insert(out / 400);
            last = out;
        }
        assert!(seen.len() > 3, "wind should change over two days");
        assert_ne!(
            PlantKind::Wind.output(7, 5 * 3600),
            PlantKind::Wind.output(8, 5 * 3600)
        );
    }

    #[test]
    fn coal_is_steady() {
        assert_eq!(PlantKind::Coal.output(1, 0), 36_000);
        assert_eq!(PlantKind::Coal.output(1, 3 * 3600), 36_000);
    }
}
