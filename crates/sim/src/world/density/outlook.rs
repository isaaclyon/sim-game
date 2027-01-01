//! What a home could become, and what keeps it as it is (ADR 0109). The review and the card ask the same.

use std::cmp::Reverse;

use super::World;
use crate::building::BuildingId;
use crate::era::Era;
use crate::lot::LotId;
use crate::rng::Rng;
use crate::world::residents::{capacity_with_policy, ring_area};
use crate::world::water::water_demand;
use crate::zone::Zone;

/// A home stands at least this long, sim seconds, and up to three times as long: half a clock day.
pub(super) const SETTLED_S: f32 = 2_400.0;
/// The `lot_pressure` from which a place carries two to four homes in a house, rows or walk-ups, and
/// apartments.
pub(super) const CARRIES: [f32; 3] = [0.32, 0.45, 0.60];
/// Most households that may have to leave town for denser homes, when it has none free at all.
const FEW: usize = 4;
/// Share of stretches of street that turn into rows of townhouses, in ten.
const ROWS_IN_TEN: u32 = 4;
/// Metres of road that choose together, and the least frontage that makes a row of three.
const RUN: f32 = 60.0;
const ROW_FRONTAGE: f32 = 17.0;
/// People to a lot of townhouses, per metre of street.
const ROW_PEOPLE: f32 = 1.5;

/// Why a home does not give way to a denser one now, as the page reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Hold {
    /// It is emptying for it already.
    Under = 1,
    /// The land is zoned for houses only.
    Zoned = 2,
    /// Too far from work and shops, or on dull land.
    Place = 3,
    /// The town is not short enough of homes, other than houses.
    Demand = 4,
    /// It has not stood for long.
    New = 5,
    /// The people there would have nowhere in town to go.
    Residents = 6,
    /// Not before the village is a town.
    Era = 7,
    /// There is not enough piped water.
    Water = 8,
    /// Nor enough power.
    Power = 10,
    /// Nothing larger fits on the lot.
    Lot = 9,
    /// Builders can only do so much at a time (ADR 0110).
    Builders = 11,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Outlook {
    /// What would stand here next.
    pub next: Zone,
    pub hold: Option<Hold>,
}

/// How dense a home is, from a house up, and how dense the densest `pressure` carries.
pub(super) fn level(zone: Zone) -> usize {
    match zone {
        Zone::ResidentialLow => 0,
        Zone::Plex => 1,
        Zone::Townhouse | Zone::WalkUp => 2,
        _ => 3,
    }
}

pub(super) fn carried(pressure: f32) -> usize {
    CARRIES.iter().filter(|&&c| pressure >= c).count()
}

impl World {
    /// What building `b` could become and what it waits for; `None` if nothing larger.
    pub fn outlook(&self, b: BuildingId) -> Option<Outlook> {
        if self.farms.building(b) {
            return None;
        }
        if self.buildings.active.get(b as usize) != Some(&true) {
            return None;
        }
        if self.density.replacing(b) {
            let lot = self.buildings.lot[b as usize];
            let next = self.density.plans.get(&lot)?.0;
            let hold = Some(Hold::Under);
            return Some(Outlook { next, hold });
        }
        let home = self.home_outlook(b);
        if home.is_some_and(|o| o.hold.is_none()) {
            return home;
        }
        // A shop may become a store or get flats above it: whichever comes first.
        let work = self.work_outlook(b);
        if work.is_some_and(|o| o.hold.is_none()) {
            work
        } else {
            home.or(work)
        }
    }

    /// What home `b` could become and what it waits for; `None` for anything else and for homes as
    /// dense as they get. Townhouses stay: each has a lot of its own, and none is wide enough.
    pub(super) fn home_outlook(&self, b: BuildingId) -> Option<Outlook> {
        let i = b as usize;
        let now = *self.buildings.zone.get(i)?;
        let stands = self.buildings.active[i];
        // A place someone put there (ADR 0055) has no lot.
        if !stands || !(now.is_home() || now == Zone::CommercialLow) {
            return None;
        }
        let lot = self.buildings.lot[i];
        let painted = self.lots.zone(lot, &self.zones);
        let grows = matches!(now, Zone::ResidentialLow | Zone::Plex | Zone::WalkUp);
        if !grows && !self.may_get_flats(b, painted) {
            return None;
        }
        let pressure = self.lot_pressure(lot);
        let planned = self.density.plans.get(&lot).map(|p| p.0);
        if planned.is_some_and(|zone| !zone.is_home()) {
            return None;
        }
        // A house grows into a few homes first.
        let over_shops = !grows || level(now) > 0 && self.house_to_shop(lot, painted, level(now));
        let next = planned.unwrap_or_else(|| {
            if over_shops {
                Zone::Mixed
            } else {
                self.next_up(lot, level(now), carried(pressure))
            }
        });
        let hold = |why| Some(Outlook { next, hold: why });
        if self.density.replacing(b) {
            return hold(Some(Hold::Under));
        }
        if self.building_closing(b) {
            return None;
        }
        if grows && painted.base() != Zone::Homes {
            return (painted == Zone::ResidentialLow)
                .then_some(hold(Some(Hold::Zoned)))
                .flatten();
        }
        if level(next) > 1 && self.era < Era::Town {
            return hold(Some(Hold::Era));
        }
        let carries = if next == Zone::Mixed {
            self.flats_strain(b, painted).is_some()
        } else {
            carried(pressure) >= level(next)
        };
        if !carries {
            return hold(Some(Hold::Place));
        }
        if self.density.since.contains_key(&b) {
            return hold(Some(Hold::New));
        }
        let room = self.home_room(b);
        let Some((people, water)) = self.would_house(lot, next).filter(|p| p.0 > room) else {
            return hold(Some(Hold::Lot));
        };
        if !self.short_of(people - room) {
            return hold(Some(Hold::Demand));
        }
        if !self.builders_free(next) {
            return hold(Some(Hold::Builders));
        }
        if water > 0 && !self.water_spare(lot, water) {
            return hold(Some(Hold::Water));
        }
        let jobs = self.would_employ(lot, next).map_or(0, |e| e.0);
        // As `power_demand` has it for homes.
        if self.power_spare(lot, (people + jobs).div_ceil(2)).is_none() {
            return hold(Some(Hold::Power));
        }
        if self.nothing_may_stand(lot) {
            return hold(Some(Hold::Lot));
        }
        let families = self.families_in(b);
        // In a full town nobody could ever go first, so one house at a time may send its people out of town.
        let stuck = !self.density.plans.values().any(|p| p.0.is_home()) && families.len() <= FEW;
        if !stuck && !self.homes_for(b, &families) {
            return hold(Some(Hold::Residents));
        }
        hold(None)
    }

    /// The size of each household in home `b`.
    pub(super) fn families_in(&self, b: BuildingId) -> Vec<usize> {
        let start = self.homes.building.partition_point(|&home| home < b);
        let end = self.homes.building.partition_point(|&home| home <= b);
        (start..end)
            .filter_map(|h| self.homes.household[h])
            .map(|hh| self.households.members[hh as usize].len())
            .collect()
    }

    /// People home `b` has room for.
    pub(super) fn home_room(&self, b: BuildingId) -> u32 {
        let (start, end) = (
            self.homes.building.partition_point(|&home| home < b),
            self.homes.building.partition_point(|&home| home <= b),
        );
        (start..end)
            .map(|h| u32::from(self.homes.capacity[h]))
            .sum()
    }

    /// How far the pressure on home `b`'s place is past what the next size up needs; `None` if it is not.
    pub(super) fn home_strain(&self, b: BuildingId) -> Option<f32> {
        let now = self.buildings.zone[b as usize];
        // A place someone put there (ADR 0055) has no lot.
        if !(now.is_home() || now == Zone::CommercialLow) {
            return None;
        }
        let lot = self.buildings.lot[b as usize];
        let painted = self.lots.zone(lot, &self.zones);
        if !matches!(now, Zone::ResidentialLow | Zone::Plex | Zone::WalkUp) {
            // Townhouses and apartments are done: ranked, they would keep the rest from being looked at.
            return (self.may_get_flats(b, painted))
                .then(|| self.flats_strain(b, painted))
                .flatten();
        }
        if painted.base() != Zone::Homes {
            return None;
        }
        let spare = self.lot_pressure(lot) - CARRIES[level(now)];
        (spare >= 0.0).then_some(spare)
    }

    /// The step up from a home of density `from`, on a lot that carries `most`.
    fn next_up(&self, lot: LotId, from: usize, most: usize) -> Zone {
        let row = self.makes_row(lot);
        match from {
            0 if row && most >= 2 && self.era >= Era::Town => Zone::Townhouse,
            0 => Zone::Plex,
            1 if row => Zone::Townhouse,
            1 => Zone::WalkUp,
            _ => Zone::ResidentialHigh,
        }
    }

    /// Whether this stretch of street turns into townhouses rather than walk-ups.
    pub(super) fn makes_row(&self, lot: LotId) -> bool {
        let l = lot as usize;
        let road = self.lots.road[l];
        let run = self.roads.road_offset(road, self.lots.front(lot)) / RUN;
        let salt = self.cfg.seed ^ (u64::from(road) << 32) ^ run as u64 ^ 0x726f_7773;
        self.lots.frontage[l] >= ROW_FRONTAGE && Rng::new(salt).below(10) < ROWS_IN_TEN
    }

    /// People `zone` on `lot` has room for and the piped water it needs; `None` if it does not fit.
    pub(super) fn would_house(&self, lot: LotId, zone: Zone) -> Option<(u32, u32)> {
        if zone == Zone::Townhouse {
            return Some((
                (self.lots.frontage[lot as usize] * ROW_PEOPLE).max(8.0) as u32,
                0,
            ));
        }
        let policy = self.parking.policy;
        let plan = self.plan_building(lot, zone)?;
        let c = capacity_with_policy(zone, ring_area(&plan.ring), plan.height, policy);
        let water = water_demand(zone, &plan.ring, plan.height);
        Some((c.homes * u32::from(c.home_size), water))
    }

    /// Whether the town has lacked homes long enough for `people` more, over what is planned. Homes
    /// stand about half empty of what they have room for, so half will do.
    pub(super) fn short_of(&self, people: u32) -> bool {
        if self.cfg.ignore_demand {
            return true;
        }
        let planned: u32 = (self.density.plans.values())
            .filter(|p| p.0.is_home())
            .map(|p| p.1)
            .sum();
        // New homes end a shortage before its average shows it.
        let now = (self.demand().residential - self.density.families) as f32;
        self.density.shortage.min(now) >= (planned + people) as f32 / 2.0
    }

    /// Whether each of `families`, by size, could move to a home of its own in town, outside `b`.
    pub(super) fn homes_for(&self, b: BuildingId, families: &[usize]) -> bool {
        // Largest first on both sides: if any way of sharing them out works, this one does.
        let mut wanted = families.to_vec();
        wanted.sort_unstable_by_key(|&n| Reverse(n));
        let largest = wanted.first().copied().unwrap_or(0);
        // Rooms past the largest family's size make no difference.
        let mut rooms = vec![0usize; largest + 1];
        for &h in &self.residents.vacant {
            let at = self.homes.building[h as usize];
            if at != b && !self.outside.expects(h) && self.building_fills_vacancies(at) {
                rooms[usize::from(self.homes.capacity[h as usize]).min(largest)] += 1;
            }
        }
        (wanted.iter().enumerate()).all(|(k, &n)| rooms[n..].iter().sum::<usize>() > k)
    }
}
