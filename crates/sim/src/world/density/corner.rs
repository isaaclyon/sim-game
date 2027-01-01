//! Small shops on the busiest corners of land for homes of any size (ADR 0112), and homes again where nobody
//! passes any more. Land for houses has neither.

use std::cmp::Reverse;

use super::build::NARROW;
use super::{AT_ONCE, LOOKS, LUCK, PER_MORE, REVIEW_S, World};
use crate::building::BuildingId;
use crate::lot::LotId;
use crate::rng::Rng;
use crate::world::demand::COMMERCIAL_SHARE;
use crate::zone::Zone;

/// The `Footfall` score at which a shop opens among homes, and how much less will do in a town with no shops
/// at all.
const OPENS: f32 = 0.60;
const IN_NEED: f32 = 0.20;
/// The score under which one gives way to a home again.
const LEAVES: f32 = 0.35;

impl World {
    /// How busy a place has to be for a shop among homes: less, the more of the shops a town needs are missing.
    fn opens_at(&self) -> f32 {
        let wanted = (self.residents.population as f32 * COMMERCIAL_SHARE as f32 / 100.0).max(1.0);
        OPENS - IN_NEED * (self.pace.short[0] / wanted).min(1.0)
    }

    /// How busy the place of `lot`, on land for homes, is if that draws a shop there; `None` if it does not,
    /// or if a busier lot zoned for shops is free.
    pub(super) fn draws_shop(&self, lot: LotId) -> Option<f32> {
        if self.lots.frontage[lot as usize] < NARROW {
            return None;
        }
        let score = self.footfall(lot).score;
        (score >= self.opens_at().max(self.bustle.best)).then_some(score)
    }

    /// Whether free land for homes gets a shop instead.
    pub(super) fn shop_to_build(&self, lot: LotId) -> bool {
        self.draws_shop(lot).is_some()
            && self
                .would_employ(lot, Zone::CommercialLow)
                .is_some_and(|(jobs, ..)| self.short_of_work(Zone::CommercialLow, jobs))
    }

    /// Opens shops where homes stand on the busiest corners, one at a time, and turns one that has gone quiet
    /// back into a home.
    pub(super) fn review_corners(&mut self) {
        if !(self.totals.tick).is_multiple_of(self.secs_to_ticks(REVIEW_S)) {
            return;
        }
        let waiting = (self.density.plans.values())
            .filter(|p| matches!(p.0, Zone::CommercialLow | Zone::ResidentialLow))
            .count();
        if waiting >= AT_ONCE + self.residents.population as usize / PER_MORE {
            return;
        }
        self.ensure_power();
        let salt = self.cfg.seed ^ self.totals.tick.rotate_left(28) ^ 0x636f_726e;
        let mut ready: Vec<(u32, BuildingId, Zone)> = (self.buildings.active_buildings())
            .filter(|b| !self.density.since.contains_key(b) && !self.building_closing(*b))
            .filter_map(|b| {
                let lot = self.buildings.lot[b as usize];
                let (next, strain) = match self.buildings.zone[b as usize] {
                    Zone::ResidentialLow | Zone::Plex if self.for_homes(lot) => {
                        (Zone::CommercialLow, self.draws_shop(lot)?)
                    }
                    Zone::CommercialLow if self.for_homes(lot) => {
                        let quiet = LEAVES - self.footfall(lot).score;
                        (Zone::ResidentialLow, (quiet > 0.0).then_some(quiet)?)
                    }
                    _ => return None,
                };
                let luck = Rng::new(salt ^ u64::from(b)).below(1000) as f32 / 1000.0;
                Some((((strain + luck * LUCK) * 1e6) as u32, b, next))
            })
            .collect();
        ready.sort_unstable_by_key(|&(strain, b, _)| (Reverse(strain), b));
        for &(_, b, next) in ready.iter().take(LOOKS) {
            let lot = self.buildings.lot[b as usize];
            let room = if next == Zone::CommercialLow {
                self.room_for_shop(b, lot)
            } else {
                self.room_for_home(lot)
            };
            if let Some(room) = room {
                self.density.replacing.insert(b);
                self.density.plans.insert(lot, (next, room));
                self.close_for_denser(b);
                return;
            }
        }
    }

    fn for_homes(&self, lot: LotId) -> bool {
        self.lots.zone(lot, &self.zones).base() == Zone::Homes
    }

    /// Jobs of the shop that could take the place of home `b` now, if the town lacks them and its people have
    /// somewhere in town to go.
    fn room_for_shop(&self, b: BuildingId, lot: LotId) -> Option<u32> {
        let (jobs, _, power) = self.would_employ(lot, Zone::CommercialLow)?;
        let ready = self.short_of_work(Zone::CommercialLow, jobs)
            && self.power_spare(lot, power).is_some()
            && !self.nothing_may_stand(lot)
            && self.homes_for(b, &self.families_in(b));
        ready.then_some(jobs)
    }

    /// People the home that could take a quiet shop's place has room for, if the town lacks homes, not shops.
    fn room_for_home(&self, lot: LotId) -> Option<u32> {
        let (people, _) = self.would_house(lot, Zone::ResidentialLow)?;
        let ready = self.staff_is_home()
            && self.demand().commercial <= 0
            && self.demand().residential > people as i32
            && !self.nothing_may_stand(lot);
        ready.then_some(people)
    }
}
