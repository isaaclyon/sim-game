//! What the council asks in taxes, and what running a town costs (ADR 0122). Each of three rates is
//! low, normal or high: what comes in moves by a quarter, and somebody minds or is glad of it.

use serde::{Deserialize, Serialize};

use super::World;
use crate::building::BuildingId;
use crate::check::{Check, ensure};
use crate::zone::Zone;

/// Percent of the normal tax asked, per level.
const ASKED: [u32; 3] = [75, 100, 125];
/// Percent of the jobs a town of its size would have that businesses want to open, per level.
const WANTED: [i32; 3] = [115, 100, 85];
/// What each adult's mood gains at low home taxes and loses at high ones.
pub(super) const HOME_TAX_MOOD: i32 = 10;

/// Residents a town looks after for nothing, so a village does not feel it.
const FREE_RESIDENTS: u32 = 500;
/// Cents per clock hour for each resident past those.
const RUNNING_CENTS: i64 = 250;

/// Who a rate applies to, in the order of `TaxRates`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Payer {
    Homes = 0,
    /// Shops, offices and everything else that is not industry.
    Trade = 1,
    /// Farms and power plants too.
    Industry = 2,
}

/// Levels by `Payer`, 0 = low, 1 = normal, 2 = high. Saved after the world.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct TaxRates([u8; 3]);

impl Default for TaxRates {
    fn default() -> Self {
        Self([1; 3])
    }
}

impl TaxRates {
    pub(super) fn level(self, p: Payer) -> u8 {
        self.0[p as usize]
    }

    pub(super) fn set(&mut self, p: Payer, level: u8) {
        self.0[p as usize] = level;
    }

    pub(super) fn percent(self, p: Payer) -> u32 {
        ASKED[usize::from(self.level(p))]
    }

    /// `cents` at the normal rate as `p` pays them now.
    pub(super) fn asked(self, p: Payer, cents: u32) -> u32 {
        (cents * self.percent(p) + 50) / 100
    }

    /// Of `jobs` a town of its size would want, those still wanted at this rate.
    pub(super) fn wanted(self, p: Payer, jobs: i32) -> i32 {
        jobs * WANTED[usize::from(self.level(p))] / 100
    }

    pub(super) fn check(self) -> Check {
        ensure(
            self.0.iter().all(|&l| usize::from(l) < ASKED.len()),
            "tax rates",
        )
    }

    /// Nothing at normal rates, so a town that never touched them keeps its hash.
    pub(super) fn hash_into(self, mix: &mut impl FnMut(u64)) {
        if self != Self::default() {
            self.0.iter().for_each(|&l| mix(u64::from(l)));
        }
    }
}

impl World {
    /// Who pays for the jobs in building `b`.
    pub(super) fn job_payer(&self, b: BuildingId) -> Payer {
        match self.buildings.zone[b as usize] {
            Zone::IndustrialLow | Zone::IndustrialHigh => Payer::Industry,
            _ => Payer::Trade,
        }
    }

    /// Dollars per clock hour for what every town does for its people: waste, staff, public buildings.
    pub(super) fn running_cost(&self) -> i64 {
        let people = self.residents.population.saturating_sub(FREE_RESIDENTS);
        i64::from(people) * RUNNING_CENTS / 100
    }

    /// Adults who mind high taxes on their homes.
    pub(super) fn minding_taxes(&self) -> u32 {
        if self.tax_rates.level(Payer::Homes) < 2 {
            return 0;
        }
        self.residents.population - self.residents.children
    }
}

#[cfg(test)]
mod tests;
