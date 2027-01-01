//! Shops, offices and industry that grow with the town (ADR 0110). Land for shops of any size gets small
//! shops, then stores where the town comes together. Offices are as tall as their place asks for. Land for
//! industry of any size gets workshops, then factories on large lots out of the middle.

use std::cmp::Reverse;

use super::outlook::{Hold, Outlook, SETTLED_S, carried};
use super::{AT_ONCE, LOOKS, LUCK, PER_MORE, REVIEW_S, SHORTAGE_TAU_S, STEP_S, World};
use crate::building::{BuildingId, STORE_MAX_HEIGHT};
use crate::era::Era;
use crate::lot::LotId;
use crate::rng::Rng;
use crate::world::power::power_demand;
use crate::world::residents::{capacity_with_policy, ring_area};
use crate::world::water::water_demand;
use crate::zone::Zone;

/// The pressure on a place for shops (`shop_pressure`) from which it carries stores rather than small shops.
const STORES: f32 = 0.40;
/// How much a busy place adds to that, and a quiet one takes off it, at most.
const BUSY: f32 = 0.20;
/// The most at which one carries a factory, and the least land it takes, square metres.
const FACTORY: f32 = 0.50;
const FACTORY_M2: f32 = 1_100.0;
/// Least floors of offices by how dense their place is, as `carried`; half of them have one more.
const FLOORS: [u32; 4] = [2, 3, 4, 6];
/// An office gives way to one with at least this many floors more.
const TALLER: u32 = 2;
const FLOOR_M: f32 = 4.0;
/// Seconds of the day between which a place to work may close for a larger one. Overnight few are in, so
/// its whole staff does not set out for home together.
const NIGHT: [u32; 2] = [21 * 3600, 5 * 3600];

/// Which demand a use answers, as an index into `Pace::short`.
fn trade(zone: Zone) -> usize {
    match zone {
        Zone::Office => 1,
        Zone::Industry | Zone::IndustrialLow | Zone::IndustrialHigh => 2,
        _ => 0,
    }
}

impl World {
    /// Keeps the lasting shortage of each kind of work, as homes have theirs.
    pub(super) fn note_work(&mut self) {
        let d = self.demand();
        for (k, want) in [d.commercial, d.offices, d.industrial]
            .into_iter()
            .enumerate()
        {
            let short = &mut self.pace.short[k];
            *short += (want.max(0) as f32 - *short) * STEP_S / SHORTAGE_TAU_S;
        }
    }

    /// Whether the town has lacked such work for long enough to use `jobs` more, over what is planned.
    /// Small firms answer part of a shortage meanwhile, so half will do.
    pub(super) fn short_of_work(&self, zone: Zone, jobs: u32) -> bool {
        if self.cfg.ignore_demand {
            return true;
        }
        let d = self.demand();
        let k = trade(zone);
        let now = [d.commercial, d.offices, d.industrial][k] as f32;
        let planned: u32 = (self.density.plans.values())
            .filter(|(z, _)| !z.is_home() && trade(*z) == k)
            .map(|p| p.1)
            .sum();
        self.pace.short[k].min(now) >= (planned + jobs) as f32 / 2.0
    }

    /// Floors of an office that went up on `lot` now.
    pub(in crate::world) fn office_floors(&self, lot: LotId) -> u32 {
        let extra = Rng::new(self.cfg.seed ^ u64::from(lot) << 20 ^ 0x6f66_6663).below(2);
        FLOORS[carried(self.lot_pressure(lot))] + extra
    }

    /// Jobs, piped water and power of `zone` on `lot`; `None` if it does not fit.
    pub(super) fn would_employ(&self, lot: LotId, zone: Zone) -> Option<(u32, u32, u32)> {
        let plan = self.plan_building(lot, zone)?;
        let area = ring_area(&plan.ring);
        let c = capacity_with_policy(zone, area, plan.height, self.parking.policy);
        Some((
            c.jobs,
            water_demand(zone, &plan.ring, plan.height),
            power_demand(zone, &plan.ring, plan.height),
        ))
    }

    /// Whether a place to work may close now.
    pub(super) fn staff_is_home(&self) -> bool {
        !(NIGHT[1]..NIGHT[0]).contains(&self.second_of_day())
    }

    /// How much the place of `lot` asks for a store: the middle of town does, and where people pass.
    fn shop_pressure(&self, lot: LotId) -> f32 {
        self.lot_pressure(lot) + BUSY * (2.0 * self.footfall(lot).score - 1.0)
    }

    /// What keeps the larger use `next` off `lot` whoever wants it: its place or its size.
    fn place_refuses(&self, lot: LotId, next: Zone) -> Option<Hold> {
        match next {
            Zone::CommercialHigh => (self.shop_pressure(lot) < STORES).then_some(Hold::Place),
            Zone::IndustrialHigh if ring_area(self.lots.outline(lot)) < FACTORY_M2 => {
                Some(Hold::Lot)
            }
            Zone::IndustrialHigh => (self.lot_pressure(lot) > FACTORY).then_some(Hold::Place),
            _ => None,
        }
    }

    /// What a due lot for shops or industry of any size gets, or `None` while nothing is wanted there.
    pub(in crate::world) fn work_to_build(&mut self, lot: LotId, painted: Zone) -> Option<Zone> {
        let (small, large) = match painted.base() {
            Zone::Shops => (Zone::CommercialLow, Zone::CommercialHigh),
            _ => (Zone::IndustrialLow, Zone::IndustrialHigh),
        };
        if let Some(&(zone, _)) = self.density.plans.get(&lot) {
            return Some(zone);
        }
        if self.would_mix(lot, painted) {
            return Some(Zone::Mixed);
        }
        if !self.cfg.ignore_demand && self.demand_for(small) <= self.land_threshold(lot, small) {
            return None;
        }
        if painted.base() == Zone::Shops && self.buildings.burnt_tower(lot, large).is_some() {
            return Some(large);
        }
        let grows = self.era >= Era::Town
            && self.builders_free(large)
            && self.place_refuses(lot, large).is_none();
        let fits = grows.then(|| self.would_employ(lot, large)).flatten();
        let ready = fits.is_some_and(|(jobs, water, _)| {
            self.short_of_work(large, jobs) && (water == 0 || self.water_for(lot, water))
        });
        Some(if ready { large } else { small })
    }

    /// What a shop, office or works could become and what it waits for, as `home_outlook` has it.
    pub(super) fn work_outlook(&self, b: BuildingId) -> Option<Outlook> {
        let i = b as usize;
        let now = self.buildings.zone[i];
        let (next, any) = match now {
            Zone::CommercialLow => (Zone::CommercialHigh, Zone::Shops),
            Zone::IndustrialLow => (Zone::IndustrialHigh, Zone::Industry),
            Zone::Office if !self.buildings.is_tower(b) => (Zone::Office, Zone::Office),
            _ => return None,
        };
        let hold = |why| Some(Outlook { next, hold: why });
        if self.density.replacing(b) {
            return hold(Some(Hold::Under));
        }
        let lot = self.buildings.lot[i];
        let painted = self.lots.zone(lot, &self.zones).base();
        if self.building_closing(b) || painted != any && painted != now {
            return None;
        }
        if painted != any {
            return hold(Some(Hold::Zoned));
        }
        if self.era < Era::Town {
            return hold(Some(Hold::Era));
        }
        if now == Zone::Office {
            let floors = (self.buildings.height[i] / FLOOR_M) as u32;
            if floors + TALLER > FLOORS[3] + 1 {
                return None;
            }
            if self.office_floors(lot) < floors + TALLER {
                return hold(Some(Hold::Place));
            }
        } else if let Some(why) = self.place_refuses(lot, next) {
            return hold(Some(why));
        }
        if self.density.since.contains_key(&b) {
            return hold(Some(Hold::New));
        }
        let has = self.residents.jobs.get(i).copied().unwrap_or(0);
        let Some((jobs, water, power)) = self.would_employ(lot, next).filter(|e| e.0 > has) else {
            return hold(Some(Hold::Lot));
        };
        if !self.short_of_work(next, jobs - has) {
            return hold(Some(Hold::Demand));
        }
        if !self.builders_free(next) {
            return hold(Some(Hold::Builders));
        }
        if water > 0 && !self.water_spare(lot, water) {
            return hold(Some(Hold::Water));
        }
        if self.power_spare(lot, power).is_none() {
            return hold(Some(Hold::Power));
        }
        if self.nothing_may_stand(lot) {
            return hold(Some(Hold::Lot));
        }
        hold(None)
    }

    /// How much `b`'s place asks for something larger there; `None` if it does not.
    fn work_strain(&self, b: BuildingId) -> Option<f32> {
        let i = b as usize;
        let lot = self.buildings.lot[i];
        let (next, any) = match self.buildings.zone[i] {
            Zone::CommercialLow => (Zone::CommercialHigh, Zone::Shops),
            Zone::IndustrialLow => (Zone::IndustrialHigh, Zone::Industry),
            Zone::Office if !self.buildings.is_tower(b) => (Zone::Office, Zone::Office),
            _ => return None,
        };
        if self.lots.zone(lot, &self.zones).base() != any || self.place_refuses(lot, next).is_some()
        {
            return None;
        }
        Some(match next {
            Zone::IndustrialHigh => 1.0 - self.lot_pressure(lot),
            Zone::CommercialHigh => self.shop_pressure(lot),
            _ => self.lot_pressure(lot),
        })
    }

    /// Starts on the places to work that most need to give way, as `review_homes` does for homes.
    pub(super) fn review_work(&mut self) {
        let waiting = self.density.plans.values().filter(|p| !p.0.is_home());
        let most = AT_ONCE + self.residents.population as usize / PER_MORE;
        if !(self.totals.tick).is_multiple_of(self.secs_to_ticks(REVIEW_S))
            || self.era < Era::Town
            || !self.staff_is_home()
            || waiting.count() >= most
        {
            return;
        }
        self.ensure_power();
        self.ensure_water();
        let salt = self.cfg.seed ^ self.totals.tick.rotate_left(24) ^ 0x776f_726b;
        for kind in 0..3 {
            // Shops, offices and industry each have a shortage of their own, so none waits behind another.
            if !self.cfg.ignore_demand && self.pace.short[kind] < 1.0 {
                continue;
            }
            let mut ready: Vec<(u32, BuildingId)> = (self.buildings.active_buildings())
                .filter(|&b| trade(self.buildings.zone[b as usize]) == kind)
                .filter(|b| !self.density.since.contains_key(b) && !self.building_closing(*b))
                .filter_map(|b| {
                    let strain = self.work_strain(b)?;
                    let luck = Rng::new(salt ^ u64::from(b)).below(1000) as f32 / 1000.0;
                    Some((((strain + luck * LUCK) * 1e6) as u32, b))
                })
                .collect();
            ready.sort_unstable_by_key(|&(strain, b)| (Reverse(strain), b));
            for &(_, b) in ready.iter().take(LOOKS) {
                let Some(Outlook { next, hold: None }) = self.work_outlook(b) else {
                    continue;
                };
                let lot = self.buildings.lot[b as usize];
                let jobs = self.would_employ(lot, next).map_or(0, |e| e.0);
                let more = jobs.saturating_sub(self.residents.jobs[b as usize]);
                self.density.replacing.insert(b);
                self.density.plans.insert(lot, (next, jobs));
                self.take_builders(next, more);
                self.close_for_denser(b);
                break;
            }
        }
    }

    /// Notes what went up on `lot` for work, the newest building, once it has its jobs.
    pub(in crate::world) fn note_workplace(&mut self, lot: LotId) {
        let b = self.buildings.active.len() as u32 - 1;
        let zone = self.buildings.zone[b as usize];
        let planned = self.density.plans.remove(&lot).is_some();
        if !planned && matches!(zone, Zone::CommercialHigh | Zone::IndustrialHigh) {
            self.take_builders(zone, self.residents.jobs[b as usize]);
        }
        self.let_stand(b, SETTLED_S);
    }
}

/// Stores a player zoned before stay one or two floors; what was taller is a tower (ADR 0075).
const _: () = assert!(STORE_MAX_HEIGHT < 3.0 * FLOOR_M);
