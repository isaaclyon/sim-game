//! Store towers from before offices had a zone of their own (ADR 0075).

use super::{BuildingId, Buildings, STORE_MAX_HEIGHT};
use crate::zone::Zone;

impl Buildings {
    /// Whether `b` was built when stores were towers: taller than any store built today.
    pub(crate) fn is_store_tower(&self, b: BuildingId) -> bool {
        let b = b as usize;
        self.zone[b] == Zone::CommercialHigh && self.height[b] > STORE_MAX_HEIGHT
    }

    /// A store tower that burnt down grows back as one (ADR 0075). Its lot remembers it by the
    /// record of the building that is gone, so when the player clears or repaints the lot
    /// that record is cut to the height of a store of today.
    pub(super) fn forget_tower(&mut self, lot: usize) {
        if let Some(b) = self.owner[lot].filter(|&b| self.is_store_tower(b)) {
            debug_assert!(!self.active[b as usize]);
            self.height[b as usize] = STORE_MAX_HEIGHT;
        }
    }
}
