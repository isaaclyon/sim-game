//! Lots that no longer suit their zone (ADR 0076). Townhouses need narrow lots and nothing else
//! does, so once the land is empty, repainted lots are cut again.

use std::collections::BTreeSet;

use super::World;
use super::zoning::Scope;
use crate::building::Wait;
use crate::lot::{LotId, Lots};
use crate::zone::Zone;

/// No strip is cut narrower than this from a road long enough for one, metres, and nearly every
/// townhouse lot is. It only saves looking closer at other lots.
const NARROW: f32 = 11.9;

impl World {
    /// Called when `lot` is due to build. True if it has gone, for new lots in its place, or
    /// has to wait because townhouses still hold the narrow lots of its strip.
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
        let mut strips = self.blocks.strips(block, self.cut_site());
        strips.retain(|s| s.cells.iter().any(|&c| self.lots.owner(c) == Some(lot)));
        let gone = if narrow {
            // One of several houses in its strip: the strip is cut whole once all are gone.
            let [strip] = &strips[..] else { return false };
            let zoned = |&&c: &&u32| self.zones.zone(c) != Zone::None;
            let mut row: Vec<LotId> = (strip.cells.iter())
                .filter_map(|&c| self.lots.owner(c))
                .collect();
            row.sort_unstable();
            row.dedup();
            if row.len() < 2 {
                return false;
            }
            // A house that stays keeps its strip in narrow lots, and so does a strip still
            // mostly painted for houses. Anything else would be one window wide there.
            let mostly_bare = 2 * strip.cells.iter().filter(zoned).count() < strip.cells.len();
            let taken = |&l: &LotId| self.buildings.on_lot(l).is_some() || self.fire.ruined(l);
            if strip.row || mostly_bare || row.iter().any(taken) {
                let (tick, dt, seed) = (self.totals.tick, self.cfg.dt, self.cfg.seed);
                self.buildings
                    .defer(lot, zone, tick, dt, seed, Wait::Demand);
                return true;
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

    /// Lots kept for their buildings (ADR 0086) leave bare strips. Called when buildings or
    /// ruins on `emptied` lots have gone: cuts empty blocks afresh and occupied ones only
    /// if that puts more ground in lots. Whatever still stands keeps its lot.
    pub(super) fn heal_lots(&mut self, emptied: &[LotId]) {
        self.refresh_blocks();
        let middle = |l: LotId| self.lots.cells(l).first().map(|&c| self.zones.centre(c));
        let blocks: BTreeSet<usize> = (emptied.iter())
            .filter(|&&l| self.lots.active[l as usize])
            .filter_map(|&l| self.blocks.at(middle(l)?))
            .collect();
        let taken = |l: LotId| {
            let ruin = || self.fire.ruined(l).then(|| middle(l))?;
            self.buildings.middle(l).or_else(ruin)
        };
        let stand: Vec<LotId> = self
            .lots
            .active_lots()
            .filter(|&l| taken(l).is_some())
            .collect();
        let held = |lots: &Lots| {
            lots.active_lots()
                .map(|l| lots.cells(l).len())
                .sum::<usize>()
        };
        let mut healed: Option<Lots> = None;
        for b in blocks {
            let now = healed.as_ref().unwrap_or(&self.lots);
            let mut lots = now.clone();
            let site = (&self.zones, &self.land, self.cfg.seed);
            let gone = |l| taken(l).is_none();
            let renewed =
                super::zoning::renew_vacant(&mut lots, &self.blocks, b, site, |l| !gone(l));
            let changed = super::zoning::recut(
                &mut lots,
                &self.blocks,
                &self.zones,
                &self.land,
                self.cfg.seed,
                Scope::Inside(&[self.blocks.rect(b)]),
                Some(&taken),
            );
            let same = |&l: &LotId| lots.active[l as usize] && lots.parcel(l) == now.parcel(l);
            // Last vacancy: even equal coverage can leave a clipped house lot in place
            // of several shops. Check only the affected block, not the whole city.
            let empty = || {
                now.active_in(|r| crate::block::contains_rect(self.blocks.rect(b), r, 0.5))
                    .into_iter()
                    .all(|l| taken(l).is_none())
            };
            if (changed || renewed)
                && (held(&lots) > held(now) || empty())
                && stand.iter().all(same)
            {
                healed = Some(lots);
            }
        }
        let Some(mut lots) = healed else { return };
        lots.fit(&self.roads);
        lots.version = self.lots.version.wrapping_add(1);
        self.lots = lots;
        self.buildings.reconcile(
            &self.lots,
            &self.zones,
            self.totals.tick,
            self.cfg.dt,
            self.cfg.seed,
        );
        self.reconcile_closures();
    }
}
