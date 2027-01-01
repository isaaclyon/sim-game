//! Buildings take time to build (ADR 0117). A site is a building in every way but one: it holds its lot,
//! its power and water, and the town counts on its homes and jobs, but nobody lives or works there
//! until it opens.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::World;
use crate::building::BuildingId;
use crate::check::{Check, ensure};
use crate::rng::Rng;
use crate::zone::Zone;

/// Sim seconds a building takes: two clock hours, ten, and a day.
const SMALL_S: f32 = 400.0;
const MIDDLE_S: f32 = 2_000.0;
const LARGE_S: f32 = 4_800.0;
/// The same for what is small in a town still waiting for its first people, who should not wait long.
const FIRST_S: f32 = 60.0;
/// How much longer or shorter than that one may take, as a share.
const SPREAD: f32 = 0.2;
/// Metres from which offices and flats over shops take as long as apartments do.
const TALL: f32 = 15.0;

/// The ticks at which work on a building started and will be done.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Works {
    pub from: u64,
    pub until: u64,
}

/// Saved after the rest of the world.
#[derive(Default, Serialize, Deserialize)]
pub(super) struct Construction {
    /// Off, buildings stand the moment they start, as in most tests.
    pub(super) takes_time: bool,
    sites: BTreeMap<BuildingId, Works>,
}

impl Construction {
    pub(super) fn check(&self, buildings: usize) -> Check {
        ensure(
            (self.sites.iter()).all(|(&b, w)| (b as usize) < buildings && w.from < w.until),
            "buildings under construction",
        )
    }
}

fn seconds(zone: Zone, height: f32) -> f32 {
    match zone {
        Zone::ResidentialLow | Zone::Plex | Zone::CommercialLow | Zone::IndustrialLow => SMALL_S,
        Zone::Office | Zone::Mixed if height < TALL => MIDDLE_S,
        Zone::Townhouse | Zone::WalkUp | Zone::CommercialHigh => MIDDLE_S,
        _ => LARGE_S,
    }
}

impl World {
    /// Buildings take time to build from now on, as in the game.
    pub fn with_construction(mut self) -> Self {
        self.construction.takes_time = true;
        self
    }

    /// When work on building `b` started and when it opens; `None` once it has.
    pub fn works(&self, b: BuildingId) -> Option<Works> {
        self.construction.sites.get(&b).copied()
    }

    pub fn under_construction(&self, b: BuildingId) -> bool {
        self.construction.sites.contains_key(&b)
    }

    /// Whether building `b` stands, is finished, and is not closing.
    pub(super) fn building_open(&self, b: BuildingId) -> bool {
        self.buildings.active[b as usize]
            && !self.building_closing(b)
            && !self.under_construction(b)
    }

    /// Starts work on the newest building, before its homes and jobs are registered.
    pub(super) fn break_ground(&mut self) {
        if !self.construction.takes_time {
            return;
        }
        let b = self.buildings.active.len() - 1;
        let mut takes = seconds(self.buildings.zone[b], self.buildings.height[b]);
        if takes == SMALL_S && self.is_young() {
            takes = FIRST_S;
        }
        let roll = Rng::new(self.cfg.seed ^ (b as u64) << 20 ^ 0x6275_696c).below(1_000);
        takes *= 1.0 + SPREAD * (roll as f32 / 500.0 - 1.0);
        let from = self.totals.tick;
        let until = from + self.secs_to_ticks(takes).max(1);
        (self.construction.sites).insert(b as BuildingId, Works { from, until });
    }

    /// Opens what is finished, and forgets sites that were cleared.
    pub(super) fn tick_construction(&mut self) {
        let tick = self.totals.tick;
        let active = &self.buildings.active;
        let over: Vec<BuildingId> = (self.construction.sites.iter())
            .filter(|&(&b, works)| works.until <= tick || !active[b as usize])
            .map(|(&b, _)| b)
            .collect();
        for b in over {
            self.construction.sites.remove(&b);
            if self.buildings.active[b as usize] {
                self.offer_homes(b);
                self.buildings.version = self.buildings.version.wrapping_add(1);
            }
        }
    }

    /// Homes going up that the town can count on.
    pub(super) fn homes_under_construction(&self) -> usize {
        (self.construction.sites.keys())
            .filter(|&&b| self.buildings.active[b as usize] && !self.building_closing(b))
            .map(|&b| self.homes_of(b).len())
            .sum()
    }

    /// `[building, from, until]` per site in ID order, in ticks.
    pub fn write_sites(&self, out: &mut Vec<f64>) {
        out.clear();
        for (&b, works) in &self.construction.sites {
            if self.buildings.active[b as usize] {
                out.extend([f64::from(b), works.from as f64, works.until as f64]);
            }
        }
    }

    pub(super) fn hash_construction(&self, mix: &mut impl FnMut(u64)) {
        for (&b, works) in &self.construction.sites {
            mix(u64::from(b));
            mix(works.from);
            mix(works.until);
        }
    }
}
