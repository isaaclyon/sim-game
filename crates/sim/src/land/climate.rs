//! Climate and dynamic map settings (ADR 0102).

use serde::{Deserialize, Serialize};

use crate::clock::Season;
use crate::rng::mix;

/// Salt for beach warm-day rolls (ADR 0101).
const SEASIDE_SALT: u64 = 0x7365_6173;

/// Biome and climate parameters stored on `Land` and saved with the city.
/// Each field is `0..=100`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Climate {
    /// 0 = frigid/alpine, 50 = temperate, 100 = hot/desert.
    pub warmth: u8,
    /// 0 = arid/barren, 60 = temperate, 100 = verdant/lush.
    pub lushness: u8,
    /// 0 = treeless, 45 = temperate woods, 100 = dense forest.
    pub forest: u8,
}

impl Climate {
    /// The classic temperate climate of all cities before ADR 0102.
    pub const TEMPERATE: Self = Self {
        warmth: 50,
        lushness: 60,
        forest: 45,
    };

    pub fn clamped(self) -> Self {
        Self {
            warmth: self.warmth.min(100),
            lushness: self.lushness.min(100),
            forest: self.forest.min(100),
        }
    }

    pub fn is_temperate(self) -> bool {
        self == Self::TEMPERATE
    }

    /// Packed `[warmth, lushness, forest]` for snapshots.
    pub fn as_bytes(self) -> [u8; 3] {
        [self.warmth, self.lushness, self.forest]
    }

    /// Whether `day` is warm enough for full beach attendance, by its season (ADR 0115): on
    /// temperate land 50% of spring days, 95% in summer, 40% in autumn and none in winter.
    pub fn warm_day(self, seed: u64, day: u32) -> bool {
        // Over the year from 5% at warmth 0 through 60% at 50 up to 95% at 100.
        let warmth = i32::from(self.warmth);
        let year = if warmth < 50 {
            5 + warmth * 55 / 50
        } else {
            60 + (warmth - 50) * 35 / 50
        };
        let season = match Season::of(day) {
            Season::Spring => -10,
            Season::Summer => 35,
            Season::Autumn => -20,
            Season::Winter => -60,
        };
        let percent = (year + season).clamp(0, 98) as u64;
        mix(seed ^ SEASIDE_SALT, u64::from(day)) % 100 < percent
    }

    /// Multiplier for inland groundwater pump output (not beside a river or lake).
    /// Arid maps (`lushness < 40`) reduce inland groundwater down to 50% at lushness 0.
    pub fn groundwater_scale(self) -> f32 {
        if self.lushness >= 40 {
            1.0
        } else {
            0.5 + 0.5 * (f32::from(self.lushness) / 40.0)
        }
    }
}

impl Default for Climate {
    fn default() -> Self {
        Self::TEMPERATE
    }
}

/// Sliders for dynamic map generation (ADR 0102). Every field is `0..=100`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MapSettings {
    /// Overall water coverage (river count/width, sea reach, lake size).
    pub water: u8,
    /// Sea & coastal presence: 0 = landlocked, low = coast, mid = bay, high = peninsula.
    pub shoreline: u8,
    /// Inland freshwater lakes: 0 = none, 100 = many large lakes.
    pub lakes: u8,
    /// Terrain height variance: 0 = flat, 100 = tall mountains/plateaus.
    pub relief: u8,
    /// Starkness / cliffiness: 0 = smooth hills, 100 = dramatic mesas & escarpments.
    pub cliffs: u8,
    /// Forest coverage: 0 = treeless, 100 = dense woodland.
    pub forest: u8,
    /// Average warmth: 0 = frigid/snowy, 50 = temperate, 100 = hot/desert.
    pub warmth: u8,
    /// Moisture / lushness: 0 = arid, 60 = temperate, 100 = lush.
    pub lushness: u8,
}

impl MapSettings {
    pub fn clamped(self) -> Self {
        Self {
            water: self.water.min(100),
            shoreline: self.shoreline.min(100),
            lakes: self.lakes.min(100),
            relief: self.relief.min(100),
            cliffs: self.cliffs.min(100),
            forest: self.forest.min(100),
            warmth: self.warmth.min(100),
            lushness: self.lushness.min(100),
        }
    }

    pub fn climate(self) -> Climate {
        Climate {
            warmth: self.warmth,
            lushness: self.lushness,
            forest: self.forest,
        }
        .clamped()
    }
}

impl Default for MapSettings {
    fn default() -> Self {
        Self {
            water: 35,
            shoreline: 0,
            lakes: 0,
            relief: 0,
            cliffs: 0,
            forest: Climate::TEMPERATE.forest,
            warmth: Climate::TEMPERATE.warmth,
            lushness: Climate::TEMPERATE.lushness,
        }
    }
}
