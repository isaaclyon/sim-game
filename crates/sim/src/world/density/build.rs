//! What goes up on free land zoned `Homes` (ADR 0109).

use super::World;
use super::outlook::{SETTLED_S, carried};
use crate::building::Wait;
use crate::era::Era;
use crate::lot::LotId;
use crate::rng::Rng;
use crate::zone::Zone;

/// Lots narrower than this were cut for a townhouse each, metres: no other lot is.
const NARROW: f32 = 11.9;

impl World {
    /// What a due lot zoned `Homes` gets, or `None` while nothing is wanted there. Free land goes straight to
    /// what its place carries, as far as the town is short of homes; a house is what remains.
    pub(in crate::world) fn home_to_build(&mut self, lot: LotId) -> Option<Zone> {
        if let Some(&(zone, _)) = self.density.plans.get(&lot) {
            if zone == Zone::Townhouse || self.would_house(lot, zone).is_some() {
                return Some(zone);
            }
            self.density.plans.remove(&lot);
        }
        let demand = self.demand().residential > self.land_threshold(lot, Zone::ResidentialLow);
        if !demand && !self.cfg.ignore_demand {
            return None;
        }
        let town = self.era >= Era::Town;
        if self.lots.frontage[lot as usize] < NARROW && town {
            return Some(Zone::Townhouse);
        }
        let most = carried(self.lot_pressure(lot)).min(if town { 3 } else { 1 });
        let middle = if self.makes_row(lot) {
            Zone::Townhouse
        } else {
            Zone::WalkUp
        };
        [Zone::Plex, middle, Zone::ResidentialHigh][..most]
            .iter()
            .rev()
            .find(|&&zone| {
                (self.would_house(lot, zone)).is_some_and(|(people, water)| {
                    self.short_of(people) && (water == 0 || self.water_for(lot, water))
                })
            })
            .copied()
            .or(Some(Zone::ResidentialLow))
    }

    /// Land a player zoned for townhouses or apartments before the town chose by itself. What stands stays.
    pub(in crate::world) fn open_up_homes(&mut self) {
        self.history.open_up_homes();
        let old = [Zone::Townhouse as u8, Zone::ResidentialHigh as u8];
        let cells: Vec<u32> = (0..self.zones.cells.len() as u32)
            .filter(|&c| old.contains(&self.zones.cells[c as usize]))
            .collect();
        if cells.is_empty() {
            return;
        }
        self.zones.set(&cells, Zone::Homes);
        let (tick, dt, seed) = (self.totals.tick, self.cfg.dt, self.cfg.seed);
        (self.buildings).reconcile(&self.lots, &self.zones, tick, dt, seed);
        self.reconcile_closures();
    }

    /// Notes what went up on `lot`, the newest building.
    pub(in crate::world) fn note_home(&mut self, lot: LotId) {
        self.density.plans.remove(&lot);
        let b = self.buildings.active.len() as u32 - 1;
        let salt = self.cfg.seed ^ u64::from(b) << 24 ^ self.totals.tick;
        let ages = 1.0 + Rng::new(salt).below(200) as f32 / 100.0;
        let until = self.totals.tick + self.secs_to_ticks(SETTLED_S * ages);
        self.density.since.insert(b, until);
    }

    /// Cuts `lot` into a lot per townhouse before a row goes up. True if it has gone or must wait:
    /// one too odd for a row gets a walk-up instead.
    pub(in crate::world) fn cut_for_row(&mut self, lot: LotId, zone: Zone) -> bool {
        if zone != Zone::Townhouse || self.lots.frontage[lot as usize] < NARROW {
            return false;
        }
        self.refresh_blocks();
        let middle = (self.lots.cells(lot).first()).map(|&c| self.zones.centre(c));
        let row = (middle.and_then(|at| self.blocks.at(at)))
            .map(|i| {
                (
                    self.blocks.rect(i),
                    self.blocks.split_lot(i, lot, self.cut_site()),
                )
            })
            .filter(|(_, row)| row.len() > 2);
        let (tick, dt, seed) = (self.totals.tick, self.cfg.dt, self.cfg.seed);
        let Some((rect, row)) = row else {
            self.plan_homes(lot, Zone::WalkUp);
            (self.buildings).defer(lot, Zone::Homes, tick, dt, seed, Wait::Demand);
            return true;
        };
        self.density.plans.remove(&lot);
        self.lots.retire(lot);
        let first = self.lots.len() as LotId;
        for plan in row {
            self.lots.push(plan, rect);
        }
        for l in first..self.lots.len() as LotId {
            self.plan_homes(l, Zone::Townhouse);
        }
        self.lots.fit(&self.roads);
        self.lots.version = self.lots.version.wrapping_add(1);
        (self.buildings).reconcile(&self.lots, &self.zones, tick, dt, seed);
        self.reconcile_closures();
        true
    }
}
