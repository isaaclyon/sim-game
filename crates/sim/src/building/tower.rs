//! Store towers from before offices had a zone of their own (ADR 0075).
//!
//! A tower is a store taller than any built today, or an office carrying `TOWER_ROOF`, which was
//! such a store until its lot was painted as offices. Both facts are in every save. Towers switch
//! between the two uses with their staff, and a burnt one grows back in the use its lot has.

use super::{BuildingId, Buildings, STORE_MAX_HEIGHT};
use crate::lot::LotId;
use crate::zone::Zone;

/// The `roof` of an office that was a store tower; every other office has 0. Never drawn.
pub(super) const TOWER_ROOF: u8 = 1;

/// What a tower is used for on land zoned so, if it may stand there.
fn tower_use(zone: Zone) -> Option<Zone> {
    match zone.base() {
        Zone::CommercialHigh | Zone::Shops => Some(Zone::CommercialHigh),
        Zone::Office => Some(Zone::Office),
        _ => None,
    }
}

/// Whether zoning a lot so ends the memory of its burnt tower. Unzoned land keeps it, since a
/// piece placed over the ruins unzones them and undoing it should put everything back.
pub(super) fn ends_towers(zone: Zone) -> bool {
    zone != Zone::None && tower_use(zone).is_none()
}

/// The roof the page draws, which knows nothing of `TOWER_ROOF`.
pub(super) fn drawn_roof(zone: Zone, roof: u8) -> f32 {
    if zone == Zone::Office {
        0.0
    } else {
        f32::from(roof)
    }
}

impl Buildings {
    /// Whether `b` is or was a store built when stores were towers.
    pub(crate) fn is_tower(&self, b: BuildingId) -> bool {
        let b = b as usize;
        match self.zone[b] {
            Zone::CommercialHigh => self.height[b] > STORE_MAX_HEIGHT,
            Zone::Office => self.roof[b] == TOWER_ROOF,
            _ => false,
        }
    }

    /// Whether `switch_tower` would keep the building and change its use.
    pub(crate) fn switches_tower(&self, b: BuildingId, zone: Zone) -> bool {
        tower_use(zone).is_some_and(|to| self.zone[b as usize] != to) && self.is_tower(b)
    }

    /// Switches a tower to the use its lot is now zoned for; true if that changed it.
    pub(crate) fn switch_tower(&mut self, b: BuildingId, zone: Zone) -> bool {
        if !self.switches_tower(b, zone) {
            return false;
        }
        let to = tower_use(zone).unwrap_or(zone);
        self.zone[b as usize] = to;
        self.roof[b as usize] = tower_roof(to);
        self.version = self.version.wrapping_add(1);
        true
    }

    /// The burnt tower that the next building on `lot` replaces, if `zone` lets it return.
    pub(crate) fn burnt_tower(&self, lot: LotId, zone: Zone) -> Option<BuildingId> {
        self.owner[lot as usize].filter(|&b| tower_use(zone).is_some() && self.is_tower(b))
    }

    /// The lot remembers a burnt tower by the record of the building that is gone, so when the
    /// player bulldozes the tower or repaints the lot, that record becomes one of today's.
    pub(super) fn forget_tower(&mut self, lot: usize) {
        if let Some(b) = self.owner[lot].filter(|&b| self.is_tower(b)) {
            debug_assert!(!self.active[b as usize]);
            self.roof[b as usize] = 0;
            if self.zone[b as usize] == Zone::CommercialHigh {
                self.height[b as usize] = STORE_MAX_HEIGHT;
            }
        }
    }
}

/// The `roof` a tower has while used as `zone`.
pub(super) fn tower_roof(zone: Zone) -> u8 {
    if zone == Zone::Office { TOWER_ROOF } else { 0 }
}
