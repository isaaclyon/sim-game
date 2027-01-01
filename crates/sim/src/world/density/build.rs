//! What goes up on free land zoned `Homes` (ADR 0109), mixed or not.

use super::World;
use super::outlook::{SETTLED_S, carried};
use crate::building::{BuildingId, Plan, Wait};
use crate::era::Era;
use crate::lot::LotId;
use crate::rng::Rng;
use crate::zone::Zone;

/// Lots narrower than this were cut for a townhouse each, metres: no other lot is.
pub(super) const NARROW: f32 = 11.9;

impl World {
    /// What a due lot zoned `Homes` gets, or `None` while nothing is wanted there. Free land goes straight to
    /// what its place carries, as far as the town is short of homes; a house is what remains.
    pub(in crate::world) fn home_to_build(&mut self, lot: LotId, painted: Zone) -> Option<Zone> {
        if let Some(&(zone, _)) = self.density.plans.get(&lot) {
            if zone == Zone::Townhouse || self.would_house(lot, zone).is_some() {
                return Some(zone);
            }
            self.density.plans.remove(&lot);
        }
        if self.would_mix(lot, painted) {
            return Some(Zone::Mixed);
        }
        if self.shop_to_build(lot) {
            return Some(Zone::CommercialLow);
        }
        let demand = self.demand().residential > self.land_threshold(lot, Zone::ResidentialLow);
        if !demand && !self.cfg.ignore_demand {
            return None;
        }
        let town = self.era >= Era::Town;
        if self.lots.frontage[lot as usize] < NARROW && town {
            return Some(Zone::Townhouse);
        }
        // Builders busy elsewhere still have time for a house.
        let most = if self.builders_free(Zone::Homes) {
            carried(self.lot_pressure(lot)).min(if town { 3 } else { 1 })
        } else {
            0
        };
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

    /// Land a player zoned for one size of building before the town chose by itself. What stands stays.
    pub(in crate::world) fn open_up_land(&mut self) {
        self.history.open_up_land();
        let mut changed = false;
        for zone in [
            Zone::Townhouse,
            Zone::ResidentialHigh,
            Zone::CommercialHigh,
            Zone::IndustrialHigh,
            Zone::Mixed,
        ] {
            let cells: Vec<u32> = (0..self.zones.cells.len() as u32)
                .filter(|&c| self.zones.cells[c as usize] == zone as u8)
                .collect();
            if !cells.is_empty() {
                self.zones.set(&cells, zone.opened_up());
                changed = true;
            }
        }
        if !changed {
            return;
        }
        let (tick, dt, seed) = (self.totals.tick, self.cfg.dt, self.cfg.seed);
        (self.buildings).reconcile(&self.lots, &self.zones, tick, dt, seed);
        self.reconcile_closures();
    }

    /// Notes what went up on `lot`, the newest building.
    pub(in crate::world) fn note_home(&mut self, lot: LotId) {
        let b = self.buildings.active.len() as u32 - 1;
        let zone = self.buildings.zone[b as usize];
        if self.density.plans.remove(&lot).is_none() && zone != Zone::ResidentialLow {
            let people = self.would_house(lot, zone).map_or(0, |p| p.0);
            self.take_builders(zone, people);
        }
        self.let_stand(b, SETTLED_S);
    }

    /// Lets a new building stand for `least` sim seconds, up to three times as long.
    pub(super) fn let_stand(&mut self, b: BuildingId, least: f32) {
        let salt = self.cfg.seed ^ u64::from(b) << 24 ^ self.totals.tick;
        let ages = 1.0 + Rng::new(salt).below(200) as f32 / 100.0;
        let until = self.totals.tick + self.secs_to_ticks(least * ages);
        self.density.since.insert(b, until);
    }

    /// The building that would go up on `lot` now.
    pub(in crate::world) fn plan_building(&self, lot: LotId, zone: Zone) -> Option<Plan> {
        let floors = match zone {
            Zone::Office => self.office_floors(lot),
            Zone::Mixed if self.lots.zone(lot, &self.zones).is_open() => self.flats_over(lot),
            _ => 0,
        };
        let (policy, seed) = (self.parking.policy, self.cfg.seed);
        (self.buildings).plan(lot, (zone, floors), &self.lots, &self.roads, policy, seed)
    }

    /// Whether something the player placed keeps anything new off `lot`.
    pub(super) fn nothing_may_stand(&self, lot: LotId) -> bool {
        self.blocks_lot(lot) || self.station_blocks(lot) || self.school_blocks(lot)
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
            let painted = self.lots.zone(lot, &self.zones);
            (self.buildings).defer(lot, painted, tick, dt, seed, Wait::Demand);
            return true;
        };
        if self.density.plans.remove(&lot).is_none() {
            let people = self.would_house(lot, Zone::Townhouse).map_or(0, |p| p.0);
            self.take_builders(zone, people);
        }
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
