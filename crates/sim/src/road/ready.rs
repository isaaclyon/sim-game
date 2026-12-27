//! Wide roads ready to draw or to change (ADR 0091), besides the lanes of the presets.

use super::design::{Layout, StripKind};

const CAR: u8 = StripKind::Car as u8;
const BUS: u8 = StripKind::Bus as u8;
const MEDIAN: u8 = StripKind::Median as u8;
const PLATFORM: u8 = StripKind::Platform as u8;
const BARRIER: u8 = StripKind::Barrier as u8;
const WALK: u8 = StripKind::Sidewalk as u8;
const PARKING: u8 = StripKind::Parking as u8;

/// `[kind, back, width]` per strip, left to right.
type Strips = &'static [[u8; 3]];

const SIX_LANES: Strips = &[
    [WALK, 0, 30],
    [CAR, 1, 32],
    [CAR, 1, 32],
    [CAR, 1, 32],
    [MEDIAN, 0, 20],
    [CAR, 0, 32],
    [CAR, 0, 32],
    [CAR, 0, 32],
    [WALK, 0, 30],
];
const WITH_BUSES: Strips = &[
    [WALK, 0, 30],
    [BUS, 1, 32],
    [CAR, 1, 32],
    [CAR, 1, 32],
    [MEDIAN, 0, 20],
    [CAR, 0, 32],
    [CAR, 0, 32],
    [BUS, 0, 32],
    [WALK, 0, 30],
];
const THREE_AND_ONE: Strips = &[
    [WALK, 0, 24],
    [CAR, 1, 32],
    [CAR, 0, 32],
    [CAR, 0, 32],
    [CAR, 0, 32],
    [WALK, 0, 24],
];

/// Side lanes, where cars stop at the door, beside two lanes each way (ADR 0093).
const BOULEVARD: Strips = &[
    [WALK, 0, 30],
    [CAR, 1, 34],
    [BARRIER, 0, 8],
    [CAR, 1, 32],
    [CAR, 1, 32],
    [MEDIAN, 0, 24],
    [CAR, 0, 32],
    [CAR, 0, 32],
    [BARRIER, 0, 8],
    [CAR, 0, 34],
    [WALK, 0, 30],
];

/// Buses down the middle, with platforms beside them (ADR 0094).
const BUSWAY: Strips = &[
    [WALK, 0, 26],
    [CAR, 1, 30],
    [CAR, 1, 30],
    [PLATFORM, 0, 30],
    [BUS, 1, 32],
    [BUS, 0, 32],
    [PLATFORM, 0, 30],
    [CAR, 0, 30],
    [CAR, 0, 30],
    [WALK, 0, 26],
];

/// Shopping avenue with kerb parking on both sides (ADR 0097).
const PARKING_AVENUE: Strips = &[
    [WALK, 0, 30],
    [PARKING, 0, 24],
    [CAR, 1, 30],
    [CAR, 0, 30],
    [PARKING, 0, 24],
    [WALK, 0, 30],
];

impl Layout {
    /// Each with the name it is offered under.
    pub fn ready() -> [(&'static str, Self); 6] {
        [
            ("Six-lane avenue", SIX_LANES),
            ("Avenue, bus lanes", WITH_BUSES),
            ("Boulevard, side lanes", BOULEVARD),
            ("Three in, one out", THREE_AND_ONE),
            ("Busway", BUSWAY),
            ("Parking avenue", PARKING_AVENUE),
        ]
        .map(|(name, strips)| {
            let layout = Self::from_flat(true, strips.as_flattened());
            (name, layout.expect("known kinds"))
        })
    }
}
