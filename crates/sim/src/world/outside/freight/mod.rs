//! Goods (ADR 0106). Shops sell them and industry makes them, all of one kind, a truckload at a time. A shop
//! about to run out has a load brought by truck: from a workshop or factory in town that has one ready, or
//! from out of town. A load nobody in town asks for is fetched to be sold elsewhere. Only towns with a
//! road from outside have freight.
//!
//! Each such building has one number, `due`: when a shop's goods run out, and when industry's next load is
//! ready. A truck moves it on by the time a load takes to sell or make.

mod facts;
#[cfg(test)]
mod tests;
mod trucks;

use serde::{Deserialize, Serialize};

use super::{Errand, World};
use crate::building::BuildingId;
use crate::clock::CLOCK_SECONDS_PER_SIM_SECOND;
use crate::rng::mix as draw;
use crate::zone::Zone;
pub use facts::Goods;
use trucks::Haul;
pub use trucks::{HaulId, Leg};

/// Every building is looked at once in this many seconds, half a clock hour.
const ROUND_S: f32 = 100.0;
const HOUR: u32 = 3600;
/// So many people at work sell or make a load in a day …
const JOBS_PER_LOAD: u32 = 10;
/// … but no building has more than three trucks a day, or fewer than one in three.
const LEAST_H: u32 = 8;
const MOST_H: u32 = 72;
/// A shop orders this long before its goods run out, clock hours.
const AHEAD_H: u32 = 12;
/// A load is offered to the town's shops for so long before a truck from out of town fetches it.
const OFFERED_H: u32 = 12;
/// Without goods, or with nobody to fetch them, for so long, a workplace earns nothing.
const SHORT_H: u32 = 24;
/// Trucks at once: this many, and one more for so many residents.
const FEW: usize = 6;
const RESIDENTS_PER_TRUCK: u32 = 80;
/// Seconds between two of them setting out.
const APART_S: f32 = 3.0;
const FREIGHT_SALT: u64 = 0x676f_6f64_7300;

/// Which side of it a building is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trade {
    Sells,
    Makes,
}

impl Trade {
    fn of(zone: Zone) -> Option<Self> {
        match zone {
            Zone::CommercialLow | Zone::CommercialHigh | Zone::Mixed => Some(Self::Sells),
            Zone::IndustrialLow | Zone::IndustrialHigh => Some(Self::Makes),
            _ => None,
        }
    }
}

/// Where a building's last load came from or went to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum Partner {
    #[default]
    None = 0,
    Town = 1,
    Outside = 2,
}

#[derive(Default, Serialize, Deserialize)]
pub(super) struct Freight {
    /// Per building, 0 until it is first looked at.
    due: Vec<u64>,
    partner: Vec<Partner>,
    /// Per building: trucks sent for it in a row that never got there.
    failed: Vec<u8>,
    /// Trucks under way; a slot is used again.
    hauls: Vec<Option<Haul>>,
    /// When the next may set out.
    next: u64,
    /// Per building: whether a truck is bound for it; from `hauls`.
    #[serde(skip)]
    booked: Vec<bool>,
}

impl Freight {
    /// Works out what a save leaves out.
    pub fn restore(&mut self) {
        self.booked = vec![false; self.due.len()];
        for k in 0..self.hauls.len() {
            if let Some(haul) = self.hauls[k] {
                for b in haul.books() {
                    self.booked[b as usize] = true;
                }
            }
        }
    }

    fn under_way(&self) -> usize {
        self.hauls.iter().flatten().count()
    }

    /// How far a haul is, and between which buildings.
    pub fn load(&self, id: HaulId) -> Option<(Leg, Option<BuildingId>, Option<BuildingId>)> {
        let haul = self.hauls.get(id as usize)?.as_ref()?;
        Some((haul.leg, haul.from, haul.to))
    }

    /// Whether a truck on `errand` stands at a building, off the road.
    pub fn stands(&self, errand: Errand) -> bool {
        match errand {
            Errand::Truck(id) => (self.hauls.get(id as usize))
                .is_some_and(|h| h.as_ref().is_some_and(|h| !h.drives())),
            _ => false,
        }
    }

    pub fn hash_into(&self, mix: &mut impl FnMut(u64)) {
        mix(self.next);
        for (b, (&due, &partner)) in self.due.iter().zip(&self.partner).enumerate() {
            if due != 0 {
                mix((b as u64) << 16 | u64::from(self.failed[b]) << 8 | partner as u64);
                mix(due);
            }
        }
        for haul in &self.hauls {
            match haul {
                Some(h) => h.hash_into(mix),
                None => mix(0),
            }
        }
    }
}

impl World {
    pub(in crate::world) fn tick_freight(&mut self) {
        if !self.has_outside_road() {
            return;
        }
        for b in self.buildings_due(ROUND_S) {
            self.look_at_goods(b);
        }
        self.tick_trucks();
    }

    /// Ticks in so many clock hours.
    fn clock_hours(&self, hours: u32) -> u64 {
        self.secs_to_ticks((hours * HOUR) as f32 / CLOCK_SECONDS_PER_SIM_SECOND as f32)
    }

    /// Ticks in which `b` sells or makes a load.
    fn load_ticks(&self, b: BuildingId) -> u64 {
        let jobs = self
            .farms
            .harvest(b, self.residents.jobs[b as usize].max(1));
        self.clock_hours((24 * JOBS_PER_LOAD / jobs).clamp(LEAST_H, MOST_H))
    }

    /// The trade of building `b`, if it is open and anybody works there.
    fn trading(&self, b: BuildingId) -> Option<Trade> {
        let i = b as usize;
        let trade = Trade::of(self.buildings.zone[i])?;
        let open = self.buildings.active[i] && !self.building_closing(b);
        let staffed = self.residents.workers[i] > 0 || self.commuters_at(b) > 0;
        (open && staffed).then_some(trade)
    }

    fn look_at_goods(&mut self, b: BuildingId) {
        let i = b as usize;
        let now = self.totals.tick;
        let f = &mut self.outside.freight;
        if f.due.len() <= i {
            f.due.resize(i + 1, 0);
            f.partner.resize(i + 1, Partner::None);
            f.failed.resize(i + 1, 0);
            f.booked.resize(i + 1, false);
        }
        let Some(trade) = self.trading(b) else {
            if Trade::of(self.buildings.zone[i]).is_some() && self.outside.freight.due[i] != 0 {
                // Nobody there to sell or make anything.
                let f = &mut self.outside.freight;
                f.due[i] = f.due[i].max(now + 1);
            }
            return;
        };
        if self.outside.freight.due[i] == 0 {
            // Shops open with goods for half a day to a day and a half; a first load takes as long.
            let d = draw(self.cfg.seed ^ FREIGHT_SALT, u64::from(b)) as u32;
            self.outside.freight.due[i] = now + self.clock_hours(12 + d % 25);
            return;
        }
        let most = FEW + (self.residents.population / RESIDENTS_PER_TRUCK) as usize;
        let f = &self.outside.freight;
        if f.booked[i] || now < f.next || f.under_way() >= most {
            return;
        }
        let due = f.due[i];
        match trade {
            Trade::Sells if now + self.clock_hours(AHEAD_H) >= due => {
                if let Some(maker) = self.supplier(b) {
                    self.haul(maker, Some(b));
                }
            }
            // One nobody got to is offered in town again first.
            Trade::Makes
                if now
                    >= due + self.clock_hours(OFFERED_H * (1 + u32::from(f.failed[i].min(2)))) =>
            {
                self.haul(Some(b), None);
            }
            _ => {}
        }
    }

    /// Who shop `b` has its next load from: the nearest maker in town with one ready that a truck can bring, or
    /// Some(None) for a truck from outside. After each that failed to get there it asks the next: outside,
    /// then makers farther off, and round again. None if nobody can.
    fn supplier(&mut self, b: BuildingId) -> Option<Option<BuildingId>> {
        self.refresh_resident_connectivity();
        let (x, y) = self.building_front(b);
        let f = &self.outside.freight;
        let failed = usize::from(f.failed[b as usize]);
        let mut makers: Vec<(f32, BuildingId)> = (0..f.due.len() as BuildingId)
            .filter(|&m| {
                let i = m as usize;
                f.due[i] != 0
                    && f.due[i] <= self.totals.tick
                    && !f.booked[i]
                    && self.trading(m) == Some(Trade::Makes)
            })
            .map(|m| {
                let (u, v) = self.building_front(m);
                ((u - x).hypot(v - y), m)
            })
            .collect();
        makers.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let mut makers = (makers.into_iter())
            .map(|(_, m)| m)
            .filter(|&m| self.haul_in_town(m, b).is_some());
        let nearest = makers.next();
        if failed == 0 && nearest.is_some() {
            return Some(nearest);
        }
        let outside = self.gate(0).and_then(|gate| self.stop_for(gate, b));
        let mut all: Vec<_> = nearest.into_iter().map(Some).collect();
        all.extend(outside.map(|_| None));
        all.extend(makers.map(Some));
        (!all.is_empty()).then(|| all[failed % all.len()])
    }

    /// A load of `b` was brought or fetched. A long wait is made up for by one.
    fn traded(&mut self, b: BuildingId, partner: Partner) {
        let (now, ticks) = (self.totals.tick, self.load_ticks(b));
        let trade = Trade::of(self.buildings.zone[b as usize]);
        let f = &mut self.outside.freight;
        let due = &mut f.due[b as usize];
        *due = match trade {
            Some(Trade::Sells) => (*due).max(now) + ticks,
            _ => (*due + ticks).max(now),
        };
        f.partner[b as usize] = partner;
        f.failed[b as usize] = 0;
    }

    /// Whether `b` has had no goods to sell, or nobody to take what it makes, for too long. It then
    /// pays no tax for its jobs until a truck gets there.
    pub(in crate::world) fn goods_short(&self, b: BuildingId) -> bool {
        let Some(&due) = self.outside.freight.due.get(b as usize) else {
            return false;
        };
        let wait = match Trade::of(self.buildings.zone[b as usize]) {
            Some(Trade::Sells) => SHORT_H,
            Some(Trade::Makes) => OFFERED_H + 2 * SHORT_H,
            None => return false,
        };
        due != 0
            && self.totals.tick > due + self.clock_hours(wait)
            && self.buildings.active[b as usize]
            && !self.building_closing(b)
    }
}
