//! Who pays what (ADR 0060): each adult pays for where they live, by its land value, and each
//! filled job pays by its worker's schooling. Children pay nothing. Derived from the city on
//! every reading, so nothing here is saved or hashed; only the balance it feeds is.

use super::World;
use super::outside::COMMUTER_TAX;
use super::rates::Payer;
use crate::building::{BuildingId, NO_LOT};
use crate::land::{SHORE_NOTABLE, VIEW_NOTABLE};
use crate::pollution::{POLLUTION_CELL, Sources};
use crate::road::RoadClass;

/// Cents an adult pays per clock hour on worthless and on the best land; linear between.
const HOME_TAX: (u32, u32) = (50, 400);
/// Cents a filled job pays per clock hour, by its worker's `Education`.
const JOB_TAX: [u32; 4] = [50, 100, 150, 250];
/// Land value beside a shop gains this, as a share of full value, fading to nothing over
/// `SHOP_REACH_M` metres in a straight line.
const SHOP_BOOST: f32 = 0.35;
const SHOP_REACH_M: f32 = 224.0;
/// Pollution bytes from here on count as lowering a home's land value.
const NOTABLE: u8 = 32;

/// `BuildingInfo::land` bits, as the city stands now; land value itself follows at the next
/// pollution update. What raises it …
pub const SITE_SHOPS: u16 = 1;
pub const SITE_FIRE: u16 = 2;
pub const SITE_PRIMARY: u16 = 4;
pub const SITE_HIGH: u16 = 8;
pub const SITE_TREES: u16 = 128;
/// It stands on a pedestrian street (ADR 0068).
pub const SITE_ON_FOOT: u16 = 256;
/// The river is close by (ADR 0074).
pub const SITE_RIVER: u16 = 512;
pub const SITE_PARK: u16 = 1024;
/// It has a view from high ground (ADR 0100).
pub const SITE_VIEW: u16 = 2048;
/// The sea is close by, not a river (ADR 0101).
pub const SITE_SEA: u16 = 4096;
/// … and what lowers it.
pub const SITE_AIR: u16 = 16;
pub const SITE_NOISE: u16 = 32;
pub const SITE_GROUND: u16 = 64;

/// How far the sea is close by, metres.
const SEASIDE_M: f32 = 240.0;

/// Cents an adult pays per clock hour on land worth `land`.
fn home_rate(land: u8) -> u32 {
    let (least, most) = HOME_TAX;
    least + ((most - least) * u32::from(land) + 127) / 255
}

impl World {
    /// Whether the water near building `b` is the sea or a river.
    fn waterside(&self, b: BuildingId) -> u16 {
        match self.land.by_the_sea(self.building_front(b), SEASIDE_M) {
            true => SITE_SEA,
            false => SITE_RIVER,
        }
    }

    /// Every payment: the building it comes from, the cents per clock hour, and whether an
    /// adult pays it at home. Shops under flats pay as both (ADR 0067).
    fn each_tax(&self, mut pay: impl FnMut(BuildingId, u32, bool)) {
        let asked = self.tax_rates;
        let mut rates = vec![0; self.buildings.active.len()];
        for b in self.buildings.active_buildings() {
            if let Some(land) = self.home_land(b) {
                rates[b as usize] = asked.asked(Payer::Homes, home_rate(land));
            }
        }
        // A workplace no truck got to for long earns nothing (ADR 0106).
        let earns = |b: BuildingId| u32::from(!self.goods_short(b));
        let people = &self.citizens;
        for i in 0..people.active.len() {
            if !people.active[i] || people.child[i] {
                continue;
            }
            let home = self.home_building(i as u32);
            pay(home, rates[home as usize], true);
            if let Some(job) = people.job[i] {
                pay(
                    job,
                    earns(job) * self.job_rate(job, JOB_TAX[people.education[i] as usize]),
                    false,
                );
            }
        }
        // People from outside pay the least a job does, and nothing for a home (ADR 0106).
        for job in self.commuter_jobs() {
            pay(job, earns(job) * self.job_rate(job, COMMUTER_TAX), false);
        }
    }

    /// Per building ID: the cents it pays per clock hour, and how many adults or jobs pay them.
    fn tax_by_building(&self) -> Vec<(u32, u32)> {
        let mut tax = vec![(0, 0); self.buildings.active.len()];
        self.each_tax(|b, cents, _| {
            let t = &mut tax[b as usize];
            *t = (t.0 + cents, t.1 + 1);
        });
        tax
    }

    /// Cents per clock hour from homes and from jobs.
    pub(super) fn tax_totals(&self) -> (i64, i64) {
        let [homes, trade, industry] = self.taxes_by_payer();
        (homes, trade + industry)
    }

    /// Cents per clock hour, by `Payer`.
    pub(super) fn taxes_by_payer(&self) -> [i64; 3] {
        let mut sums = [0; 3];
        self.each_tax(|b, cents, home| {
            let payer = if home {
                Payer::Homes
            } else {
                self.job_payer(b)
            };
            sums[payer as usize] += i64::from(cents);
        });
        sums
    }

    /// `cents` for a job in building `b`, at the rate the council asks there (ADR 0122).
    fn job_rate(&self, b: BuildingId, cents: u32) -> u32 {
        self.tax_rates.asked(self.job_payer(b), cents)
    }

    /// What building `b` pays, as in `tax_by_building`, looking only at who lives or works
    /// there: the inspector reads it every frame.
    pub(super) fn building_tax(&self, b: BuildingId) -> (u32, u32) {
        let people = &self.citizens;
        let commuters = self.commuters_at(b);
        let earns = u32::from(!self.goods_short(b));
        let mut tax = (
            earns * commuters * self.job_rate(b, COMMUTER_TAX),
            commuters,
        );
        if let Some(land) = self.home_land(b) {
            // Homes are appended in building ID order, as in `building_info`.
            let start = self.homes.building.partition_point(|&home| home < b);
            let end = self.homes.building.partition_point(|&home| home <= b);
            let adults = (start..end)
                .filter_map(|h| self.homes.household[h])
                .filter(|&hh| self.households.active[hh as usize])
                .flat_map(|hh| &self.households.members[hh as usize])
                .filter(|&&c| people.active[c as usize] && !people.child[c as usize])
                .count() as u32;
            tax.0 += adults * self.tax_rates.asked(Payer::Homes, home_rate(land));
            tax.1 += adults;
            if self.residents.workers[b as usize] == 0 {
                return tax;
            }
        }
        (people.job.iter().enumerate())
            .filter(|&(i, &job)| job == Some(b) && people.active[i])
            .fold(tax, |(cents, jobs), (i, _)| {
                (
                    cents + earns * self.job_rate(b, JOB_TAX[people.education[i] as usize]),
                    jobs + 1,
                )
            })
    }

    /// Land value under home `b`, `0..=255`; None for anything else.
    fn home_land(&self, b: BuildingId) -> Option<u8> {
        let i = b as usize;
        (self.buildings.zone[i].is_home() && self.buildings.lot[i] != NO_LOT)
            .then(|| self.lot_land(self.buildings.lot[i]))
    }

    /// Home `b`'s land value and its `SITE_*` bits; None for anything else.
    pub(super) fn home_site(&self, b: BuildingId) -> Option<(u8, u16)> {
        let land = self.home_land(b)?;
        let cells = self.lot_cells(self.buildings.lot[b as usize]);
        let mut site = 0;
        if self.park_nearby(&cells) {
            site |= SITE_PARK;
        }
        if self.shop_in_reach(&cells) {
            site |= SITE_SHOPS;
        }
        let by_river = |&c: &usize| self.shore.get(c).is_some_and(|&v| v >= SHORE_NOTABLE);
        if cells.iter().any(by_river) {
            site |= self.waterside(b);
        }
        let high_up = |&c: &usize| self.views.get(c).is_some_and(|&v| v >= VIEW_NOTABLE);
        if cells.iter().any(high_up) {
            site |= SITE_VIEW;
        }
        if self.building_covered(b) {
            site |= SITE_FIRE;
        }
        site |= match self.lot_street(self.buildings.lot[b as usize]) {
            street if street.tree_rows() > 0 => SITE_TREES,
            RoadClass::Pedestrian => SITE_ON_FOOT,
            _ => 0,
        };
        let [primary, high] = self
            .building_node(b)
            .map_or([false; 2], |n| self.school_kinds(n));
        for (reached, bit) in [(primary, SITE_PRIMARY), (high, SITE_HIGH)] {
            if reached {
                site |= bit;
            }
        }
        for &c in &cells {
            let (air, noise) = self.pollution.air_noise(c);
            let ground = self.pollution.ground_byte(c);
            for (level, bit) in [(air, SITE_AIR), (noise, SITE_NOISE), (ground, SITE_GROUND)] {
                if level >= NOTABLE {
                    site |= bit;
                }
            }
        }
        Some((land, site))
    }

    /// The pollution cells under `lot`; a cell repeats for each of its zone cells.
    fn lot_cells(&self, lot: u32) -> Vec<usize> {
        let cols = self.zones.cols;
        self.lots
            .cells(lot)
            .iter()
            .map(|&c| self.pollution.cell_of_zone_cell(c, cols))
            .collect()
    }

    /// Whether `shop_access` is above 0 in any of `cells`, asking only the shops: the inspector
    /// reads this every frame, and the whole grid is too much for one home.
    fn shop_in_reach(&self, cells: &[usize]) -> bool {
        let cols = self.pollution.cols as usize;
        let near = |a: usize, b: usize| {
            let (dx, dy) = ((a % cols).abs_diff(b % cols), (a / cols).abs_diff(b / cols));
            // The steps `shop_access` counts between two cells.
            let steps = 3 * dx.max(dy) + dx.min(dy);
            (steps as f32) / 3.0 * POLLUTION_CELL < SHOP_REACH_M
        };
        self.buildings.active_buildings().any(|b| {
            let lot = self.buildings.lot[b as usize];
            self.buildings.zone[b as usize].is_shop()
                && lot != NO_LOT
                && !self.under_construction(b)
                && (self.lot_cells(lot).iter()).any(|&s| cells.iter().any(|&c| near(s, c)))
        })
    }

    /// Per pollution cell: 1 at a standing shop, fading to 0 at `SHOP_REACH_M` from the nearest.
    pub(super) fn shop_access(&self) -> Vec<f32> {
        let p = &self.pollution;
        let (cols, rows) = (p.cols as usize, p.rows as usize);
        // Steps cost 3 straight and 4 diagonal, close to three times the distance in cells.
        let mut d = vec![u32::MAX / 2; p.len()];
        for b in self.buildings.active_buildings() {
            let lot = self.buildings.lot[b as usize];
            if self.buildings.zone[b as usize].is_shop()
                && lot != NO_LOT
                && !self.under_construction(b)
            {
                for c in self.lot_cells(lot) {
                    d[c] = 0;
                }
            }
        }
        // Down with what lies before each cell, then back up with what lies after it.
        for r in 0..rows {
            for c in 0..cols {
                let i = r * cols + c;
                let mut best = d[i];
                if c > 0 {
                    best = best.min(d[i - 1] + 3);
                }
                if r > 0 {
                    best = best.min(d[i - cols] + 3);
                    if c > 0 {
                        best = best.min(d[i - cols - 1] + 4);
                    }
                    if c + 1 < cols {
                        best = best.min(d[i - cols + 1] + 4);
                    }
                }
                d[i] = best;
            }
        }
        for r in (0..rows).rev() {
            for c in (0..cols).rev() {
                let i = r * cols + c;
                let mut best = d[i];
                if c + 1 < cols {
                    best = best.min(d[i + 1] + 3);
                }
                if r + 1 < rows {
                    best = best.min(d[i + cols] + 3);
                    if c + 1 < cols {
                        best = best.min(d[i + cols + 1] + 4);
                    }
                    if c > 0 {
                        best = best.min(d[i + cols - 1] + 4);
                    }
                }
                d[i] = best;
            }
        }
        d.into_iter()
            .map(|d| (1.0 - d as f32 / 3.0 * POLLUTION_CELL / SHOP_REACH_M).max(0.0))
            .collect()
    }

    /// Raises land value near shops.
    pub(super) fn shop_boost(&self, src: &mut Sources) {
        for (boost, access) in src.boost.iter_mut().zip(self.shop_access()) {
            *boost += SHOP_BOOST * access;
        }
    }

    /// `[level, n, x0, y0, …]` per standing building, in ID order: what each adult or
    /// filled job there pays, 0 = the least a home or job can to 1 = the most, -1 = nobody
    /// pays; then the outline point count and points of its lot, or of a
    /// school's site. Read-only.
    pub fn write_tax_map(&self, out: &mut Vec<f32>) {
        out.clear();
        let tax = self.tax_by_building();
        for b in self.buildings.active_buildings() {
            let i = b as usize;
            // Against what it could pay at its rate, so the map compares places, not rates.
            let (least, most, payer) = if self.buildings.zone[i].is_home() {
                (HOME_TAX.0, HOME_TAX.1, Payer::Homes)
            } else {
                (JOB_TAX[0], JOB_TAX[3], self.job_payer(b))
            };
            let [least, most] = [least, most].map(|c| self.tax_rates.asked(payer, c));
            let (cents, payers) = tax[i];
            let level = if payers == 0 {
                -1.0
            } else {
                // Jobs under flats can pull the mean below what a home pays.
                let mean = cents as f32 / payers as f32;
                ((mean - least as f32) / (most - least) as f32).clamp(0.0, 1.0)
            };
            let mut outline = |ring: &[crate::geometry::Point]| {
                out.extend([level, ring.len() as f32]);
                out.extend(ring.iter().flat_map(|p| [p.0, p.1]));
            };
            if self.buildings.lot[i] != NO_LOT {
                outline(self.lots.outline(self.buildings.lot[i]));
            } else if let Some(s) = self.schools.of_building(b) {
                outline(&self.schools.footprint(s).ring());
            }
        }
    }
}

#[cfg(test)]
mod tests;
