//! Eras (ADR 0059): the city starts as a village and becomes a town once enough people live
//! there. The era decides what the player may build; buildings keep the era they were built in.

use serde::{Deserialize, Serialize};

use crate::power::PlantKind;
use crate::road::RoadClass;
use crate::zone::Zone;

/// Residents, children included, at which a village becomes a town.
pub const TOWN_POPULATION: u32 = 1_500;

/// The city's era, in the order they arrive. The discriminant is the snapshot value.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[repr(u8)]
pub enum Era {
    /// Dirt roads, cottages and small shops.
    #[default]
    Village = 0,
    /// Paved streets, shopfronts and apartments.
    Town = 1,
}

impl Era {
    /// The era that unlocks painting `zone`: dense zones and townhouses wait for the town.
    pub fn of_zone(zone: Zone) -> Era {
        if zone.is_dense() || zone.allows_mixed() || zone == Zone::Townhouse {
            Era::Town
        } else {
            Era::Village
        }
    }

    /// The era that unlocks building roads of `class`: main roads, one-way and pedestrian
    /// streets, bike lanes and bus lanes wait for the town.
    pub fn of_road(class: RoadClass) -> Era {
        match class {
            RoadClass::Main
            | RoadClass::OneWay
            | RoadClass::OneWayBack
            | RoadClass::Pedestrian
            | RoadClass::BikeLanes
            | RoadClass::BusLanes
            | RoadClass::Outside
            | RoadClass::Custom(_) => Era::Town,
            RoadClass::Street | RoadClass::Alley | RoadClass::TreeLined => Era::Village,
        }
    }

    /// The era that unlocks building plants of `kind`: nuclear waits for the town (ADR 0073).
    pub fn of_plant(kind: PlantKind) -> Era {
        if kind == PlantKind::Nuclear {
            Era::Town
        } else {
            Era::Village
        }
    }
}
