//! Flats over shops, where homes and shops may share a building (ADR 0111). They follow the place and the
//! town as homes do: one floor of flats at first, more where more people want to live.

use super::World;
use super::build::NARROW;
use super::outlook::{CARRIES, carried, level};
use crate::building::BuildingId;
use crate::era::Era;
use crate::lot::LotId;
use crate::rng::Rng;
use crate::zone::Zone;

/// Share of stretches of street zoned for homes where shops come in, in ten: shops seek each other out.
const SHOPS_IN_TEN: u32 = 4;

/// Floors of flats in a mixed building `height` tall.
fn flats(height: f32) -> u32 {
    ((height - 4.0) / 3.0).round().max(0.0) as u32
}

impl World {
    /// How dense what stands on `lot`, or stood there last, is, on the scale of `outlook::level`.
    fn size_there(&self, lot: LotId) -> usize {
        let Some(b) = self.buildings.last_on(lot).map(|b| b as usize) else {
            return 0;
        };
        match self.buildings.zone[b] {
            Zone::Mixed => match flats(self.buildings.height[b]) {
                0 | 1 => 1,
                2 | 3 => 2,
                _ => 3,
            },
            zone if zone.is_home() => level(zone),
            _ => 0,
        }
    }

    /// Floors of flats over a shop that went up on `lot` now: what the place carries, but only one size
    /// up from what was there, so nothing goes from a house or bare land to a tall block at once.
    pub(super) fn flats_over(&self, lot: LotId) -> u32 {
        let extra = |n| {
            let salt = u64::from(lot) << 20 ^ 0x666c_6174;
            Rng::new(self.cfg.seed ^ salt).below(n) as u32
        };
        match carried(self.lot_pressure(lot)).min(self.size_there(lot) + 1) {
            0 | 1 => 1,
            2 => 2 + extra(2),
            _ => 4 + extra(3),
        }
    }

    /// Whether free land on `lot` gets flats over shops. Land for homes gets them only near the middle
    /// and while shops are short; on land for shops, people wanting homes are enough.
    pub(super) fn would_mix(&mut self, lot: LotId, painted: Zone) -> bool {
        if !painted.allows_mixed()
            || self.era < Era::Town
            || self.lots.frontage[lot as usize] < NARROW
            || !self.builders_free(Zone::Mixed)
            || carried(self.lot_pressure(lot)) == 0
            || painted == Zone::HomesMixed && !self.house_to_shop(lot, painted, 0)
        {
            return false;
        }
        self.would_house(lot, Zone::Mixed)
            .is_some_and(|(people, water)| self.short_of(people) && self.water_for(lot, water))
    }

    /// Whether homes of density `from` on `lot` would make way for shops with flats above, rather
    /// than for more homes alone.
    pub(super) fn house_to_shop(&self, lot: LotId, painted: Zone, from: usize) -> bool {
        painted == Zone::HomesMixed
            && self.era >= Era::Town
            && self.lots.frontage[lot as usize] >= NARROW
            && carried(self.lot_pressure(lot)) > from.max(1)
            && self.stretch_luck(lot, 0x7368_6f70) < SHOPS_IN_TEN
            && self
                .would_employ(lot, Zone::Mixed)
                .is_some_and(|(jobs, ..)| self.short_of_work(Zone::CommercialLow, jobs))
    }

    /// Whether `b`, not a home alone, could get flats, or more of them.
    pub(super) fn may_get_flats(&self, b: BuildingId, painted: Zone) -> bool {
        let i = b as usize;
        match self.buildings.zone[i] {
            Zone::CommercialLow => painted == Zone::ShopsMixed,
            Zone::Mixed => painted.allows_mixed() && flats(self.buildings.height[i]) < 4,
            _ => false,
        }
    }

    /// How far the pressure on `b`'s place is past what flats, or more of them, need there.
    pub(super) fn flats_strain(&self, b: BuildingId, painted: Zone) -> Option<f32> {
        let i = b as usize;
        let lot = self.buildings.lot[i];
        let pressure = self.lot_pressure(lot);
        let needs = match self.buildings.zone[i] {
            // `house_to_shop` has looked at the place.
            zone if zone.is_home() && zone != Zone::Mixed => return Some(pressure),
            _ if !self.may_get_flats(b, painted) => return None,
            Zone::Mixed if flats(self.buildings.height[i]) < 2 => CARRIES[1],
            Zone::Mixed => CARRIES[2],
            _ => CARRIES[0],
        };
        (pressure >= needs).then_some(pressure - needs)
    }
}
