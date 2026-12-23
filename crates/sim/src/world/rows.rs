//! Lots that no longer suit their zone (ADR 0076). Townhouses need narrow lots and nothing else
//! does, so once the land is empty, repainted lots are cut again.

use super::World;
use super::zoning::Scope;
use crate::building::Wait;
use crate::lot::LotId;
use crate::zone::Zone;

/// No strip is cut narrower than this from a road long enough for one, metres, and nearly every
/// townhouse lot is. It only saves looking closer at other lots.
const NARROW: f32 = 11.9;

impl World {
    /// Called when `lot` is due to build. True if it has gone, for new lots in its place, or
    /// has to wait for neighbours that are still closing before they can.
    pub(super) fn lot_waits_for_shape(&mut self, lot: LotId, zone: Zone) -> bool {
        let narrow = self.lots.frontage[lot as usize] < NARROW;
        if narrow == (zone == Zone::Townhouse) {
            return false;
        }
        self.refresh_blocks();
        let cells = self.lots.cells(lot);
        let Some(block) = (cells.first()).and_then(|&c| self.blocks.at(self.zones.centre(c)))
        else {
            return false;
        };
        let mut strips = self.blocks.strips(block, &self.zones, &self.land);
        strips.retain(|s| s.cells.iter().any(|&c| self.lots.owner(c) == Some(lot)));
        let gone = if narrow {
            // One of several houses in its strip: the strip is cut whole once all are gone.
            let [strip] = &strips[..] else { return false };
            let zoned = |&&c: &&u32| self.zones.zone(c) != Zone::None;
            if strip.row || 2 * strip.cells.iter().filter(zoned).count() < strip.cells.len() {
                return false;
            }
            let mut row: Vec<LotId> = (strip.cells.iter())
                .filter_map(|&c| self.lots.owner(c))
                .collect();
            row.sort_unstable();
            row.dedup();
            if row.len() < 2 {
                return false;
            }
            for &l in &row {
                let standing = self.buildings.on_lot(l);
                if standing.is_some_and(|b| !self.building_closing(b)) {
                    // A house that stays keeps its strip in narrow lots.
                    return false;
                }
                if standing.is_some() || self.fire.ruined(l) {
                    let (tick, dt, seed) = (self.totals.tick, self.cfg.dt, self.cfg.seed);
                    self.buildings
                        .defer(lot, zone, tick, dt, seed, Wait::Demand);
                    return true;
                }
            }
            row
        } else {
            let own = |s: &crate::block::Strip| {
                s.row && s.cells.iter().all(|&c| self.lots.owner(c) == Some(lot))
            };
            if !strips.iter().any(own) {
                return false;
            }
            vec![lot]
        };
        for l in gone {
            self.lots.retire(l);
        }
        self.lots.version = self.lots.version.wrapping_add(1);
        self.update_lots(Scope::Near(self.blocks.rect(block)), false);
        self.buildings.reconcile(
            &self.lots,
            &self.zones,
            self.totals.tick,
            self.cfg.dt,
            self.cfg.seed,
        );
        self.reconcile_closures();
        true
    }
}
