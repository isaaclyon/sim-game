//! How a town grows along what was there before it (ADR 0111): lots on streets that follow an old
//! lane, field edge or crossing fill first.

use super::World;
use crate::lot::{LotId, Lots};
use crate::past::Past;

/// Such a lot still builds with this many people or jobs more than the town wants, so that those
/// elsewhere wait until it has.
const FIRST: i32 = 12;

/// Whether the street in front of `lot` follows an old line there.
fn follows(past: &Past, lots: &Lots, lot: LotId) -> bool {
    let l = lot as usize;
    let way = (-lots.facing_y[l], lots.facing_x[l]);
    past.under((lots.front_x[l], lots.front_y[l]), way)
        .is_some()
}

impl World {
    pub(crate) fn on_old_way(&self, lot: LotId) -> bool {
        follows(&self.land.past, &self.lots, lot)
    }

    /// What the demand a lot waits for is lowered by.
    pub(super) fn old_way_people(&self, lot: LotId) -> i32 {
        if self.on_old_way(lot) { FIRST } else { 0 }
    }

    /// Schedules and drops construction after zoning or lot edits.
    pub(super) fn reconcile_buildings(&mut self) {
        let (past, lots) = (&self.land.past, &self.lots);
        self.buildings.reconcile(
            lots,
            &self.zones,
            self.totals.tick,
            self.cfg.dt,
            self.cfg.seed,
            |lot| follows(past, lots, lot),
        );
    }
}
