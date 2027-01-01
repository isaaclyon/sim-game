//! What freight says about itself, and what a save of it must hold.

use super::super::By;
use super::{Leg, Partner, Trade, World};
use crate::building::BuildingId;
use crate::check::{Check, below, ensure};
use crate::clock::CLOCK_SECONDS_PER_SIM_SECOND;
use crate::world::outside::Errand;

/// How a shop is supplied, or where industry's goods go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Goods {
    pub trade: Trade,
    pub partner: Partner,
    /// A truck is bound for it.
    pub coming: bool,
    /// It has gone without for so long that it earns nothing.
    pub short: bool,
    /// Clock hours until it is out of goods, or has a load ready.
    pub hours: u32,
}

impl World {
    /// None for a building without goods, or in a town without a road from outside.
    pub fn goods_at(&self, b: BuildingId) -> Option<Goods> {
        let f = &self.outside.freight;
        let due = *f.due.get(b as usize).filter(|&&due| due != 0)?;
        let left = due.saturating_sub(self.totals.tick) as f32 * self.cfg.dt;
        Some(Goods {
            trade: Trade::of(self.buildings.zone[b as usize])?,
            partner: f.partner[b as usize],
            coming: f.booked[b as usize],
            short: self.goods_short(b),
            hours: (left * CLOCK_SECONDS_PER_SIM_SECOND as f32 / 3600.0).ceil() as u32,
        })
    }

    pub(in crate::world::outside) fn check_freight(&self) -> Check {
        let f = &self.outside.freight;
        let known = self.residents.registered;
        ensure(
            f.due.len() <= known && [f.partner.len(), f.failed.len()] == [f.due.len(); 2],
            "goods of buildings",
        )?;
        let hauls = || f.hauls.iter().flatten();
        below(
            hauls().flat_map(|h| h.from.iter().chain(&h.to)),
            f.due.len(),
            "trucks' buildings",
        )?;
        ensure(
            hauls().all(|h| match h.leg {
                Leg::Fetching | Leg::Loading(_) => h.from.is_some() && h.to.is_none(),
                Leg::Bringing | Leg::Unloading(_) => h.to.is_some(),
                Leg::Leaving => h.from.is_some() || h.to.is_some(),
            }),
            "trucks' legs",
        )?;
        let mut booked: Vec<BuildingId> = hauls().flat_map(|h| h.books()).collect();
        let n = booked.len();
        booked.sort_unstable();
        booked.dedup();
        ensure(booked.len() == n, "two trucks for a building")?;
        let mut trucks = 0;
        for car in &self.outside.cars {
            if let Errand::Truck(id) = car.errand {
                let haul = f.hauls.get(id as usize).copied().flatten();
                ensure(
                    haul.is_some_and(|h| h.agent() == car.agent) && car.by == By::Truck,
                    "a truck's load",
                )?;
                trucks += 1;
            }
        }
        ensure(trucks == hauls().count(), "a truck a load")
    }
}
