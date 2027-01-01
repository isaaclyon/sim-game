//! Fields are resources, not lots. Only the two buildings at a gate need frontage (ADR 0114).
mod gate;
#[cfg(test)]
mod tests;
mod tools;
use super::{Command, World};
use crate::clock::clock_at;
use crate::{
    geometry::{Point, dist, lerp},
    poly,
    power::segment_hits_ring,
    road::RoadClass,
    zone::Zone,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

type Plot = [Point; 4];
fn middle(q: Plot) -> Point {
    lerp(q[0], q[2], 0.5)
}
fn touches(a: Plot, b: Plot) -> bool {
    // A shared boundary, including a shorter field on one side of a long one.
    (0..4).any(|i| {
        let p = a[i];
        let q = a[(i + 1) % 4];
        let len = dist(p, q);
        let axis = ((q.0 - p.0) / len, (q.1 - p.1) / len);
        let project = |s: Point| {
            let (x, y) = (s.0 - p.0, s.1 - p.1);
            (x * axis.0 + y * axis.1, x * axis.1 - y * axis.0)
        };
        (0..4).any(|j| {
            let (x, u) = project(b[j]);
            let (y, v) = project(b[(j + 1) % 4]);
            u.abs() < 0.1 && v.abs() < 0.1 && x.min(y).max(0.) + 1. < x.max(y).min(len)
        })
    })
}
#[derive(Clone, Serialize, Deserialize)]
struct Field {
    plot: Plot,
    fertility: u8,
    /// Tick of readiness. None means developed, needs preparing from scratch.
    ready: Option<u64>,
    barn: Option<u32>,
    protected: bool,
}
#[derive(Default, Serialize, Deserialize)]
pub(super) struct Agriculture {
    fields: Vec<Field>,
    /// Barn building id to farmhouse building id.
    yards: BTreeMap<u32, u32>,
}
impl Agriculture {
    pub(super) fn protected(&self) -> impl Iterator<Item = Plot> + '_ {
        self.fields.iter().filter(|f| f.protected).map(|f| f.plot)
    }
    pub(super) fn barn(&self, b: u32) -> bool {
        self.yards.contains_key(&b)
    }
    pub(super) fn building(&self, b: u32) -> bool {
        self.barn(b) || self.yards.values().any(|&h| h == b)
    }
    pub(super) fn family_job(&self, home: u32, b: u32) -> bool {
        self.yards.get(&b) == Some(&home)
    }
    pub(super) fn harvest(&self, b: u32, jobs: u32) -> u32 {
        if !self.barn(b) {
            return jobs;
        }
        self.fields
            .iter()
            .filter(|f| f.barn == Some(b))
            .map(|f| {
                let area = dist(f.plot[0], f.plot[1]) * dist(f.plot[1], f.plot[2]);
                (area * f32::from(f.fertility) / 180_000.).round() as u32
            })
            .sum::<u32>()
            .clamp(1, 30)
    }
    pub(super) fn hash_into(&self, mix: &mut impl FnMut(u64)) {
        for f in &self.fields {
            for (x, y) in f.plot {
                mix(u64::from(x.to_bits()) << 32 | u64::from(y.to_bits()));
            }
            mix(f.ready.unwrap_or(u64::MAX));
            mix(f.barn.unwrap_or(u32::MAX).into());
            mix(f.fertility as u64 * 2 + u64::from(f.protected));
        }
        for (&b, &h) in &self.yards {
            mix(u64::from(b) << 32 | u64::from(h));
        }
    }
}
impl World {
    pub(super) fn restore_farms(&self) -> crate::check::Check {
        let ag = &self.farms;
        crate::check::ensure(
            ag.fields.len() <= 2048
                && ag.fields.iter().all(|f| {
                    f.plot
                        .iter()
                        .all(|&(x, y)| x.is_finite() && y.is_finite() && !self.land.off_map((x, y)))
                        && f.fertility <= 100
                        && f.barn.is_none_or(|b| ag.barn(b))
                })
                && ag.yards.iter().all(|(&b, &h)| {
                    self.buildings.zone.get(b as usize) == Some(&Zone::IndustrialLow)
                        && self.buildings.zone.get(h as usize) == Some(&Zone::ResidentialLow)
                }),
            "farm fields",
        )
    }
    fn soil(&self, p: Point) -> u8 {
        let roll = crate::rng::mix(
            self.cfg.seed,
            ((p.0 / 140.) as i32 as u64) << 32 | u64::from((p.1 / 140.) as i32 as u32),
        );
        (96. - self.land.slope(p) * 430. - (roll % 35) as f32).clamp(15., 100.) as u8
    }
    pub(super) fn prepare_old_fields(&mut self) {
        self.farms.fields = self
            .land
            .past
            .fields
            .iter()
            // Nobody tills what the railway cut in two (ADR 0118).
            .filter(|plot| !self.land.rail.touches(&plot[..]))
            .map(|&plot| Field {
                plot,
                fertility: self.soil(middle(plot)),
                ready: Some(0),
                barn: None,
                protected: false,
            })
            .collect();
    }
    pub(super) fn start_farms(&mut self) {
        self.prepare_old_fields();
        let mut street = Vec::new();
        self.write_first_street(&mut street);
        if street.len() != 4 || self.farms.fields.is_empty() {
            return;
        }
        let a = (street[0], street[1]);
        let end = (street[2], street[3]);
        let gate = self
            .farms
            .fields
            .iter()
            .flat_map(|f| f.plot)
            .min_by(|&p, &q| dist(p, end).total_cmp(&dist(q, end)))
            .unwrap();
        if dist(gate, end) > 800. {
            return;
        }
        let road = |p: Point, q: Point| Command::BuildRoad {
            ax: p.0,
            ay: p.1,
            bx: q.0,
            by: q.1,
            class: RoadClass::Street,
        };
        let balance = self.money().balance;
        if self.apply(road(a, end)) {
            self.apply(road(end, gate));
        }
        let mut near: Vec<_> = self
            .farms
            .fields
            .iter()
            .map(|f| middle(f.plot))
            .filter(|&p| dist(p, gate) < 240.)
            .collect();
        near.sort_by(|&p, &q| dist(p, gate).total_cmp(&dist(q, gate)));
        for p in near {
            self.apply(Command::Farm {
                action: 0,
                path: vec![p],
            });
            if self
                .farms
                .fields
                .iter()
                .filter(|f| f.barn.is_some())
                .count()
                >= 3
            {
                break;
            }
        }
        self.history = Default::default();
        self.treasury.balance = balance;
        for h in 0..self.homes.building.len() {
            self.settle_household(h as u32);
        }
    }
    fn field_taken(&self, q: Plot) -> bool {
        // Roads along the boundary and the farmyard itself don't consume the field.
        let mid = middle(q);
        let inner = q.map(|p| lerp(p, mid, 0.18));
        if self.roads.active_roads().any(|r| {
            self.roads
                .shape(r)
                .segments()
                .any(|(_, a, _, b)| segment_hits_ring(a, b, &inner))
        }) || self.land.rail.touches(&inner)
            || self.sites().centres().any(|p| poly::contains(&inner, p))
        {
            return true;
        }
        let rect = poly::bounds(&poly::ring(inner));
        self.zones.cells_in(rect).any(|c| {
            self.zones.zone(c) != Zone::None
                && poly::contains(&inner, self.zones.centre(c))
                && !self
                    .lots
                    .owner(c)
                    .and_then(|l| self.buildings.on_lot(l))
                    .is_some_and(|b| self.farms.building(b))
        })
    }
    pub(super) fn check_fields(&mut self) {
        for i in 0..self.farms.fields.len() {
            let f = &self.farms.fields[i];
            if f.ready.is_some() && self.field_taken(f.plot) {
                let f = &mut self.farms.fields[i];
                f.ready = None;
                f.protected = false;
                f.barn = None;
            }
        }
        self.close_empty();
    }
    pub(super) fn after_farm_fire(&mut self) {
        if self.farms.yards.iter().any(|(&b, &h)| {
            !self.buildings.active[b as usize] || !self.buildings.active[h as usize]
        }) {
            self.close_empty();
            self.reconcile_buildings();
            self.reconcile_closures();
            self.reconcile_residents();
        }
    }
    fn close_empty(&mut self) {
        let lost: Vec<_> = self
            .farms
            .yards
            .iter()
            .filter(|&(&b, &h)| {
                [b, h].into_iter().any(|id| {
                    let index = id as usize;
                    let lot = self.buildings.lot[index];
                    !self.buildings.active[index]
                        || !self.lots.active[lot as usize]
                        || self.lots.zone(lot, &self.zones) != self.buildings.zone[index]
                }) || !self.farms.fields.iter().any(|f| f.barn == Some(b))
            })
            .map(|(&b, &h)| (b, h))
            .collect();
        for (b, h) in lost {
            self.farms.yards.remove(&b);
            for f in &mut self.farms.fields {
                if f.barn == Some(b) {
                    f.barn = None;
                }
            }
            for id in [b, h] {
                let l = self.buildings.lot[id as usize];
                if self.lots.active[l as usize]
                    && self.lots.zone(l, &self.zones) == self.buildings.zone[id as usize]
                {
                    self.zones.set(self.lots.cells(l), Zone::None);
                }
            }
        }
    }
    /// Packed farm layer. Read-only; workers do not simulate growth or production.
    pub fn fields(&self) -> Vec<f32> {
        let mut out = Vec::new();
        let year = clock_at(self.totals.tick, self.cfg.dt).year();
        for (i, f) in self.farms.fields.iter().enumerate() {
            let left = f.ready.map(|t| t.saturating_sub(self.tick_count()));
            let state = match left {
                None => 0,
                Some(0) if f.barn.is_some_and(|b| self.building_open(b)) => 3,
                Some(0) => 2,
                _ => 1,
            };
            // Farms do not all work on the same day.
            let stage = crop_stage(i % 3, year - (i % 5) as f32 * 0.09);
            let b = f.barn.map_or(-1., |b| b as f32);
            let home = f
                .barn
                .and_then(|b| self.farms.yards.get(&b))
                .map_or(-1., |&h| h as f32);
            out.extend([
                state as f32,
                f.fertility as f32,
                u8::from(f.protected) as f32,
                b,
                home,
                (i % 3) as f32,
                stage as f32,
                (left.unwrap_or_default() as f32 * self.cfg.dt).ceil(),
            ]);
            out.extend(f.plot.into_iter().flat_map(|p| [p.0, p.1]));
        }
        out
    }
}

/// Ploughed, sown, growing, ripe or harvested (0 to 4) at a time of `year` as `ClockTime::year` has
/// it, for grain, vegetables and pasture. Grain is sown before winter. For looks only (ADR 0115).
fn crop_stage(crop: usize, year: f32) -> u8 {
    // From when a field is ripe, harvested, ploughed, sown and growing again.
    let starts = match crop {
        0 => [1.2, 1.95, 2.75, 3.1, 4.1],
        _ => [1.5, 2.1, 2.6, 4.1, 4.5],
    };
    // Counted from the spring growth is under way in, so that nothing wraps within a crop.
    let at = if year < starts[4] - 4.0 {
        year + 4.0
    } else {
        year
    };
    let passed = starts.iter().filter(|&&s| s <= at).count();
    [2, 3, 4, 0, 1, 2][passed]
}
