//! What kinds of road there are (ADR 0017, 0062, 0064, 0066, 0068, 0070).

use serde::{Deserialize, Serialize};

/// Street speed limit, m/s (50 km/h).
pub const STREET_SPEED: f32 = 13.9;
/// Main road speed limit, m/s (72 km/h). Also the fastest limit in the game, which the A*
/// heuristic relies on.
pub const MAIN_SPEED: f32 = 20.0;

/// What a road is for. Local streets reach places; main roads carry the middle of long trips,
/// are faster, and win right of way and signals at junctions (ADR 0017).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum RoadClass {
    #[default]
    Street = 0,
    Main = 1,
    /// Laid by the sim to reach deep lots (ADR 0017).
    Alley = 2,
    /// A street under trees: quieter, and the homes and shops on it are worth more (ADR 0062).
    TreeLined = 3,
    /// A street whose cars all go one way, in two lanes: along lane `2k` (ADR 0066).
    OneWay = 4,
    /// The same, along lane `2k + 1`. Only the sim picks between the two, from how a road is
    /// drawn or turned round; commands ask for `OneWay`.
    OneWayBack = 5,
    /// Paved from wall to wall for people on foot; no cars either way (ADR 0068).
    Pedestrian = 6,
    /// A street with a bike lane along each side (ADR 0070).
    BikeLanes = 7,
    /// A main road whose lanes beside the kerb are for buses and fire trucks (ADR 0077).
    BusLanes = 8,
}

impl RoadClass {
    pub fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::Street),
            1 => Some(Self::Main),
            2 => Some(Self::Alley),
            3 => Some(Self::TreeLined),
            4 => Some(Self::OneWay),
            5 => Some(Self::OneWayBack),
            6 => Some(Self::Pedestrian),
            7 => Some(Self::BikeLanes),
            8 => Some(Self::BusLanes),
            _ => None,
        }
    }

    /// Whether it is a main road, bus lanes or not: four lanes wide, fast, and with lights and
    /// right of way at junctions.
    pub fn is_main(self) -> bool {
        matches!(self, Self::Main | Self::BusLanes)
    }

    pub fn is_one_way(self) -> bool {
        matches!(self, Self::OneWay | Self::OneWayBack)
    }

    /// Whether cars may not use one or both of its lanes.
    pub fn closes_lanes(self) -> bool {
        self.is_one_way() || self == Self::Pedestrian
    }

    /// The class as seen from the road's other end.
    pub fn flipped(self) -> Self {
        match self {
            Self::OneWay => Self::OneWayBack,
            Self::OneWayBack => Self::OneWay,
            _ => self,
        }
    }

    /// How long a metre of it feels on a bike, in metres: riders go round by calmer streets,
    /// and ride farther on them (ADR 0070).
    pub fn felt(self) -> f32 {
        match self {
            Self::BikeLanes => 1.0,
            Self::Alley | Self::TreeLined | Self::Pedestrian => 1.5,
            Self::Street | Self::OneWay | Self::OneWayBack => 2.0,
            Self::Main | Self::BusLanes => 4.0,
        }
    }

    pub fn speed(self) -> f32 {
        match self {
            Self::Street | Self::TreeLined | Self::OneWay | Self::OneWayBack | Self::BikeLanes => {
                STREET_SPEED
            }
            Self::Main | Self::BusLanes => MAIN_SPEED,
            Self::Alley | Self::Pedestrian => ALLEY_SPEED,
        }
    }
}
/// Nobody creeps onto the next road slower than this, however short it is, m/s.
pub(super) const SLOWEST_ENTRY: f32 = 2.5;
/// A car is this far onto the next road, metres, by the time it first looks along it.
pub(super) const OVERSHOOT: f32 = 2.0;
/// Alley speed limit, m/s (30 km/h). The sim lays alleys to reach deep lots (ADR 0016).
pub const ALLEY_SPEED: f32 = 8.3;
