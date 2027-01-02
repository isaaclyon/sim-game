//! R/C/I demand: what the town wants built next (ADR 0025).
//!
//! People move in where there are jobs, and businesses open where there are people. Residential
//! demand is open jobs plus a small base, minus residents and the room left in empty homes, so
//! it equals job vacancies minus unemployment, less the households still on their way. A job
//! somebody from outside fills counts as open: a home for a resident is still wanted (ADR 0106).
//! Commercial and industrial demand want a share of residents as jobs, plus a small base, minus
//! the jobs they already offer. Offices want a share of the adults who finished high school, and
//! what they employ comes off the other two (ADR 0075). The city's mood moves residential demand up or down (ADR 0058), and tax
//! rates what businesses want (ADR 0122).
//! A due lot needs demand above its land-value threshold, power and,
//! when dense, water.

use super::World;
use super::power::power_demand;
use super::rates::Payer;
use super::water::water_demand;
use crate::building::{BuildingId, Wait};
use crate::citizen::CitizenId;
use crate::era::Era;
use crate::zone::Zone;
use serde::{Deserialize, Serialize};

/// Residents the town wants before any jobs exist, so an empty map can start a village.
const RESIDENTIAL_BASE: i32 = 40;
const COMMERCIAL_BASE: i32 = 8;
const INDUSTRIAL_BASE: i32 = 15;
/// Shares of residents wanted as commercial and industrial jobs, in percent. They add up to
/// 100, so a balanced town keeps every demand positive and keeps growing. Office jobs come half
/// out of each, so the sum stays the same (ADR 0075).
pub(super) const COMMERCIAL_SHARE: i32 = 40;
const INDUSTRIAL_SHARE: i32 = 60;
/// Office jobs a town wants per hundred adults who finished high school (ADR 0075).
const OFFICE_SHARE: i32 = 75;
/// Office jobs past this percent of residents take no more from shops and industry, so a town
/// always wants some of both.
const OFFICE_TAKE_MAX: i32 = 40;
/// Residents expected per empty home that will admit a household (ADR 0021 sizes average ~2).
pub(super) const ROOM_PER_VACANT_HOME: i32 = 2;

/// Demand per use, in people: positive wants more buildings, negative has a surplus.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Demand {
    pub residential: i32,
    pub commercial: i32,
    pub industrial: i32,
    /// 0 in a village, which has no offices (ADR 0075). Skipped, as saved totals hold a demand.
    #[serde(skip)]
    pub offices: i32,
    /// The part of `residential` that only houses answer (ADR 0109).
    #[serde(skip)]
    pub houses: i32,
}

/// Jobs offered by open buildings: active and not closing. Derived from hashed state, so it is
/// not hashed; `supply_holds` checks it against a full scan.
#[derive(Default, Serialize, Deserialize)]
pub(super) struct Supply {
    /// Whether each building's jobs are in the totals below.
    pub(super) counted: Vec<bool>,
    pub(super) commercial_jobs: u32,
    pub(super) industrial_jobs: u32,
    /// Counted again on load (ADR 0075), so older saves keep their layout.
    #[serde(skip)]
    pub(super) office_jobs: u32,
}

impl World {
    pub fn demand(&self) -> Demand {
        let population = self.residents.population as i32;
        // Only adults fill jobs (ADR 0054); everyone shops through their household.
        let adults = population - self.residents.children as i32;
        // Coal plants' jobs (ADR 0041) count as industry.
        let industrial_jobs = self.supply.industrial_jobs
            + self
                .power
                .active_plants()
                .map(|p| self.power.plant_kind[p as usize].jobs())
                .sum::<u32>();
        // Fire stations' jobs (ADR 0053) count as commerce.
        let commercial_jobs = self.supply.commercial_jobs + self.fire_jobs();
        let office_jobs = self.supply.office_jobs as i32;
        let jobs = (commercial_jobs + industrial_jobs) as i32 + office_jobs;
        let rates = self.tax_rates;
        let taken = office_jobs.min(population * OFFICE_TAKE_MAX / 100) / 2;
        let homes = self.homes_nobody_comes_to() + self.homes_under_construction();
        let room = homes as i32 * ROOM_PER_VACANT_HOME;
        Demand {
            residential: RESIDENTIAL_BASE + jobs - adults - room + self.happiness_demand(),
            commercial: COMMERCIAL_BASE
                + rates.wanted(Payer::Trade, population * COMMERCIAL_SHARE / 100)
                - taken
                - (commercial_jobs - self.teacher_jobs()) as i32,
            industrial: INDUSTRIAL_BASE
                + rates.wanted(Payer::Industry, population * INDUSTRIAL_SHARE / 100)
                - taken
                - industrial_jobs as i32,
            offices: if self.era >= Era::Town {
                let schooled = self.residents.schooled as i32;
                rates.wanted(Payer::Trade, schooled * OFFICE_SHARE / 100) - office_jobs
            } else {
                0
            },
            houses: self.families_wanting(),
        }
    }

    /// Teacher jobs among the commercial total. They are work for residents but sell nothing, so
    /// a school does not take the place of shops (ADR 0055).
    fn teacher_jobs(&self) -> u32 {
        (0..self.schools.active.len())
            .filter(|&s| self.schools.active[s])
            .map(|s| self.schools.building[s] as usize)
            .filter(|&b| self.supply.counted.get(b) == Some(&true))
            .map(|b| self.residents.jobs[b])
            .sum()
    }

    pub(super) fn demand_for(&self, zone: Zone) -> i32 {
        let d = self.demand();
        match zone {
            // Mixed use is mostly homes, so homes decide when it grows (ADR 0067).
            Zone::ResidentialLow
            | Zone::Plex
            | Zone::Townhouse
            | Zone::WalkUp
            | Zone::ResidentialHigh
            | Zone::Mixed
            | Zone::Homes
            | Zone::HomesMixed => d.residential,
            Zone::CommercialLow | Zone::CommercialHigh | Zone::Shops | Zone::ShopsMixed => {
                d.commercial
            }
            Zone::IndustrialLow | Zone::IndustrialHigh | Zone::Industry => d.industrial,
            Zone::Office => d.offices,
            Zone::None | Zone::PrimarySchool | Zone::PublicSpace | Zone::HighSchool => 0,
        }
    }

    /// Brings one registered building's jobs in or out of the totals after it was built,
    /// started or stopped closing, or was removed.
    pub(super) fn count_supply(&mut self, b: BuildingId) {
        let i = b as usize;
        if i >= self.residents.registered {
            return;
        }
        if self.supply.counted.len() <= i {
            self.supply.counted.resize(i + 1, false);
        }
        let open = self.buildings.active[i] && !self.building_closing(b);
        if open == self.supply.counted[i] {
            return;
        }
        self.supply.counted[i] = open;
        let jobs = self.residents.jobs[i];
        let total = match self.buildings.zone[i] {
            // Teacher jobs (ADR 0055) count as commerce, like fire stations' (ADR 0053).
            Zone::CommercialLow
            | Zone::CommercialHigh
            | Zone::Mixed
            | Zone::PrimarySchool
            | Zone::PublicSpace
            | Zone::HighSchool => &mut self.supply.commercial_jobs,
            Zone::IndustrialLow | Zone::IndustrialHigh => &mut self.supply.industrial_jobs,
            Zone::Office => &mut self.supply.office_jobs,
            _ => return,
        };
        if open {
            *total += jobs;
        } else {
            *total -= jobs;
        }
    }

    /// Works out the office totals a save leaves out.
    pub(super) fn recount_offices(&mut self) {
        self.supply.office_jobs = (0..self.supply.counted.len())
            .filter(|&b| self.supply.counted[b] && self.buildings.zone[b] == Zone::Office)
            .map(|b| self.residents.jobs[b])
            .sum();
        self.residents.schooled = (0..self.citizens.active.len())
            .filter(|&c| self.citizens.active[c] && self.schooled(c as CitizenId))
            .count() as u32;
    }

    /// Due lots build while demand clears the land-value threshold (ADR 0037), power is
    /// available (ADR 0041) and, for dense lots, pump water is (ADR 0052); the rest wait and
    /// check again. Lots under a plant, line or fire station are dropped until it goes, and
    /// ruins hold theirs for a day (ADR 0053). Each new building is registered at once, so the next lot due
    /// this tick sees its homes, jobs and power use.
    pub(super) fn grow_buildings(&mut self) {
        let tick = self.totals.tick;
        let (dt, seed) = (self.cfg.dt, self.cfg.seed);
        while let Some((lot, painted)) = self.buildings.next_due(tick) {
            if self.lot_blocked(lot) || self.station_blocks(lot) || self.school_blocks(lot) {
                self.density.forget(lot);
                continue;
            }
            // Ruins hold the lot for a day (ADR 0053).
            if self.fire.ruined(lot) {
                self.buildings
                    .defer(lot, painted, tick, dt, seed, Wait::Demand);
                continue;
            }
            let homes = painted.base() == Zone::Homes;
            // The town decides how large these get (ADR 0109, 0110).
            let chosen = homes || matches!(painted.base(), Zone::Shops | Zone::Industry);
            let Some(zone) = (if homes {
                self.home_to_build(lot, painted)
            } else if chosen {
                self.work_to_build(lot, painted)
            } else {
                Some(painted)
            }) else {
                self.buildings
                    .defer(lot, painted, tick, dt, seed, Wait::Demand);
                continue;
            };
            if homes && self.cut_for_row(lot, zone)
                || !homes && self.lot_waits_for_shape(lot, painted)
            {
                continue;
            }
            // The town already had the jobs of an old tower that burnt as offices (ADR 0075).
            let had = zone == Zone::Office
                && (self.buildings.burnt_tower(lot, zone).is_some() || self.density.planned(lot));
            if !chosen
                && !self.cfg.ignore_demand
                && !had
                && self.demand_for(zone) <= self.land_threshold(lot, zone)
            {
                self.buildings
                    .defer(lot, zone, tick, dt, seed, Wait::Demand);
                continue;
            }
            let Some(plan) = self.plan_building(lot, zone) else {
                self.density.forget(lot);
                continue;
            };
            let demand = power_demand(plan.zone, &plan.ring, plan.height);
            let water = water_demand(plan.zone, &plan.ring, plan.height);
            let Some(source) = self.power_for(lot, demand) else {
                self.buildings
                    .defer(lot, painted, tick, dt, seed, Wait::Power);
                continue;
            };
            if !self.water_for(lot, water) {
                self.buildings
                    .defer(lot, painted, tick, dt, seed, Wait::Water);
                continue;
            }
            self.buildings.commit(plan, self.era);
            self.break_ground();
            self.powered_new_building(demand, lot, source);
            self.watered_new_building(water, lot);
            self.register_buildings();
            if chosen && zone.is_home() {
                self.note_home(lot);
            } else if painted.is_open() {
                self.note_workplace(lot);
            }
        }
    }

    #[cfg(test)]
    pub(super) fn supply_holds(&self) -> bool {
        let (mut commercial, mut industrial, mut offices) = (0, 0, 0);
        for b in 0..self.residents.registered {
            if !self.buildings.active[b] || self.building_closing(b as BuildingId) {
                continue;
            }
            match self.buildings.zone[b] {
                Zone::CommercialLow | Zone::CommercialHigh | Zone::Mixed => {
                    commercial += self.residents.jobs[b]
                }
                Zone::IndustrialLow | Zone::IndustrialHigh => industrial += self.residents.jobs[b],
                Zone::Office => offices += self.residents.jobs[b],
                _ => {}
            }
        }
        let schooled = (0..self.citizens.active.len())
            .filter(|&c| self.citizens.active[c] && self.schooled(c as CitizenId))
            .count() as u32;
        let s = &self.supply;
        (commercial, industrial, offices) == (s.commercial_jobs, s.industrial_jobs, s.office_jobs)
            && schooled == self.residents.schooled
    }
}
