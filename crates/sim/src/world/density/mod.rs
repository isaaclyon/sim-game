//! Homes that grow denser by themselves (ADR 0109). Land zoned `Homes` says what may stand there; the
//! town decides what does. A home gives way to the next size up when the town has been short of
//! homes for a while, its place is near enough to work and shops, and its people have somewhere to go.
//! Some families want a house of their own, and only houses answer that.

mod access;
mod build;
mod outlook;
#[cfg(test)]
mod tests;

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::World;
use crate::building::BuildingId;
use crate::check::{Check, ensure, finite};
use crate::lot::LotId;
use crate::rng::Rng;
use crate::zone::Zone;
pub use outlook::{Hold, Outlook};

/// Sim seconds between steps of the work here.
const STEP_S: f32 = 2.0;
/// Sim seconds over which a shortage of homes builds up or fades: most of a clock hour's worth of ups
/// and downs should not pull down a house.
const SHORTAGE_TAU_S: f32 = 300.0;
/// Sim seconds in which every junction's access is worked out once.
const ROUND_S: u32 = 300;
/// Most junctions worked out in one step: in a very large town a round takes longer.
const SURVEYS: usize = 16;
/// Percent of a town's people who want a house of their own, whatever else is built. Of those who have
/// none, this percent of the town holds out for one; the rest settle for what there is.
const FAMILY_SHARE: i32 = 25;
const FAMILY_PATIENCE: i32 = 6;
/// Most lots waiting for denser homes at a time, and how many residents allow one more.
const AT_ONCE: usize = 1;
const PER_MORE: usize = 1_000;
/// Sim seconds between looks for the next homes to give way, how many are looked at closely, and how
/// much chance there is in the order, as a share of `lot_pressure`.
const REVIEW_S: f32 = 20.0;
const LOOKS: usize = 24;
const LUCK: f32 = 0.15;

/// Saved after the rest of the world. Empty while no land is zoned `Homes`.
#[derive(Default, Serialize, Deserialize)]
pub(super) struct Density {
    /// Per junction: jobs within a short drive, nearer ones counting more (`access`).
    access: Vec<f32>,
    next_node: u32,
    /// Homes the town has lacked lately, in people, beyond those only houses can answer.
    shortage: f32,
    /// People who want a house and have none; part of the demand for homes.
    families: i32,
    /// What will stand on a lot once it is free, and the people it will have room for.
    plans: BTreeMap<LotId, (Zone, u32)>,
    /// Homes emptying for what is planned there.
    replacing: BTreeSet<BuildingId>,
    /// The tick until which each of the youngest homes is left alone.
    since: BTreeMap<BuildingId, u64>,
}

impl Density {
    pub(super) fn replacing(&self, b: BuildingId) -> bool {
        self.replacing.contains(&b)
    }

    /// The land was zoned for something else: what was planned there is off.
    pub(super) fn call_off(&mut self, b: BuildingId, lot: LotId) {
        self.replacing.remove(&b);
        self.plans.remove(&lot);
    }

    /// Nothing can be built on the lot for now, so nothing waits for it.
    pub(super) fn forget(&mut self, lot: LotId) {
        self.plans.remove(&lot);
    }

    pub(super) fn emptied(&mut self, b: BuildingId) {
        self.replacing.remove(&b);
    }

    pub(super) fn check(&self, buildings: usize, lots: usize) -> Check {
        finite(self.access.iter().chain([&self.shortage]), "home access")?;
        ensure(
            self.plans.iter().all(|(&l, (z, _))| {
                (l as usize) < lots
                    && matches!(
                        z,
                        Zone::Plex | Zone::Townhouse | Zone::WalkUp | Zone::ResidentialHigh
                    )
            }),
            "planned homes",
        )?;
        ensure(
            (self.replacing.iter().chain(self.since.keys())).all(|&b| (b as usize) < buildings),
            "homes to replace",
        )
    }

    pub(super) fn hash_into(&self, mix: &mut impl FnMut(u64)) {
        // Towns without such land hash as they did before it existed.
        if self.access.is_empty() && self.plans.is_empty() && self.since.is_empty() {
            return;
        }
        for a in &self.access {
            mix(u64::from(a.to_bits()));
        }
        mix(u64::from(self.next_node));
        mix(u64::from(self.shortage.to_bits()) << 32 | u64::from(self.families as u32));
        for (&l, &(z, people)) in &self.plans {
            mix(u64::from(l) << 8 | z as u64);
            mix(u64::from(people));
        }
        for &b in &self.replacing {
            mix(u64::from(b));
        }
        for (&b, &at) in &self.since {
            mix(u64::from(b));
            mix(at);
        }
    }
}

impl World {
    /// People who want a house of their own and have none: the part of the demand for homes that
    /// nothing denser answers. Never more than that demand.
    pub(super) fn families_wanting(&self) -> i32 {
        self.density.families
    }

    /// Runs once per tick, before growth.
    pub(super) fn tick_density(&mut self) {
        if !(self.totals.tick).is_multiple_of(self.secs_to_ticks(STEP_S)) {
            return;
        }
        if !self.zones.cells.contains(&(Zone::Homes as u8)) {
            if !self.density.access.is_empty() {
                self.density = Density::default();
            }
            return;
        }
        self.count_families();
        let want = (self.demand().residential - self.density.families).max(0) as f32;
        let d = &mut self.density;
        d.shortage += (want - d.shortage) * STEP_S / SHORTAGE_TAU_S;
        self.tidy_plans();
        self.survey_access();
        self.review_homes();
    }

    fn count_families(&mut self) {
        let mut housed = 0;
        for (h, &b) in self.homes.building.iter().enumerate() {
            if self.buildings.zone[b as usize] != Zone::ResidentialLow
                || !self.buildings.active[b as usize]
                || self.building_closing(b)
            {
                continue;
            }
            housed += self.homes.household[h].map_or(super::demand::ROOM_PER_VACANT_HOME, |hh| {
                self.households.members[hh as usize].len() as i32
            });
        }
        let want = self.demand().residential.max(0);
        let people = self.residents.population as i32 + want;
        let most = want.min(people * FAMILY_PATIENCE / 100);
        self.density.families = (people * FAMILY_SHARE / 100 - housed).clamp(0, most);
    }

    /// Forgets lots that were cut again or zoned otherwise, and homes no longer new.
    fn tidy_plans(&mut self) {
        let mut plans = std::mem::take(&mut self.density.plans);
        plans.retain(|&l, _| {
            self.lots.active[l as usize] && self.lots.zone(l, &self.zones) == Zone::Homes
        });
        self.density.plans = plans;
        let tick = self.totals.tick;
        let active = &self.buildings.active;
        (self.density.since).retain(|&b, until| active[b as usize] && tick < *until);
        self.density.replacing.retain(|&b| active[b as usize]);
    }

    fn plan_homes(&mut self, lot: LotId, zone: Zone) {
        let people = self.would_house(lot, zone).map_or(0, |p| p.0);
        self.density.plans.insert(lot, (zone, people));
    }

    /// Starts on the homes that most need to give way, a few at a time. A little chance in the order
    /// keeps a street from changing all at once, and keeps one that has to wait from holding up the rest.
    fn review_homes(&mut self) {
        let most = AT_ONCE + self.residents.population as usize / PER_MORE;
        if !(self.totals.tick).is_multiple_of(self.secs_to_ticks(REVIEW_S))
            || self.density.plans.len() >= most
        {
            return;
        }
        self.ensure_power();
        self.ensure_water();
        let salt = self.cfg.seed ^ self.totals.tick.rotate_left(20);
        let mut ready: Vec<(u32, BuildingId)> = (self.buildings.active_buildings())
            .filter(|b| !self.density.since.contains_key(b) && !self.building_closing(*b))
            .filter_map(|b| {
                let spare = self.home_strain(b)?;
                let luck = Rng::new(salt ^ u64::from(b)).below(1000) as f32 / 1000.0;
                Some((((spare + luck * LUCK) * 1e6) as u32, b))
            })
            .collect();
        ready.sort_unstable_by_key(|&(strain, b)| (Reverse(strain), b));
        for &(_, b) in ready.iter().take(LOOKS) {
            let Some(Outlook { next, hold: None }) = self.home_outlook(b) else {
                continue;
            };
            self.density.replacing.insert(b);
            self.plan_homes(self.buildings.lot[b as usize], next);
            self.close_for_denser(b);
            if self.density.plans.len() >= most {
                return;
            }
        }
    }
}
