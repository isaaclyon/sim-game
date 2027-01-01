//! Feeds the pollution grid from industry, power plants (ADR 0044, 0073) and traffic, and lets land
//! value hold back growth (ADR 0037).

use super::World;
use crate::building::BuildingId;
use crate::lot::LotId;
use crate::pollution::{GroundSource, LAND_BASE_BYTE, PollutionSample, Sources, UPDATE_S};
use crate::road::RoadClass;
use crate::zone::Zone;

/// Traffic flow follows the cars on a road with this time constant, sim seconds.
const FLOW_TAU_S: f32 = 600.0;
/// Noise of a car going by at 30 km/h, next to one at 50: about 3 dB less.
const CALM_NOISE: f32 = 0.6;
/// Roads emit from a sample every this many metres along their length.
const ROAD_SAMPLE_M: f32 = 16.0;
/// Emission per car of traffic flow.
const CAR_AIR: f32 = 0.075;
const CAR_NOISE: f32 = 0.375;
/// Share of a road's noise that reaches the lots past a side lane, whose few cars drive slowly (ADR 0093).
const SIDE_LANE_NOISE: f32 = 0.6;
/// Share of its traffic's noise that gets past the trees of a tree-lined street (ADR 0062).
const TREE_NOISE: f32 = 0.5;
/// Land value a tree-lined street adds to the lots on it, as a share of full value.
const TREE_BOOST: f32 = 0.05;
/// The same on a pedestrian street (ADR 0068).
pub(super) const PEDESTRIAN_BOOST: f32 = 0.08;
/// Emission per 1,000 m² of industrial footprint; high density emits half as much again.
const FACTORY_AIR: f32 = 1.0;
const FACTORY_NOISE: f32 = 0.5;
const HIGH_DENSITY: f32 = 1.5;
/// Demand, in people, a lot with no land value needs before it builds; scaled down linearly
/// to 0 for clean land with nothing nearby, and for anything better. Industry ignores land value.
const RESIDENTIAL_LAND_PEOPLE: i32 = 150;
const COMMERCIAL_LAND_PEOPLE: i32 = 30;
/// Land value, `0..=255`, from which townhouses need no more demand than anything else, and the
/// people they wait for on clean land with nothing nearby. That is below the demand at which the
/// page says the town wants homes (`WANTED` in `figures.ts`), or it would ask for homes that
/// never come.
const TOWNHOUSE_LAND: i32 = 166;
const TOWNHOUSE_PEOPLE: i32 = 8;

impl World {
    /// Air, ground, noise and land value at `(x, y)`, or `None` off the grid. Read-only.
    pub fn pollution_at(&self, x: f32, y: f32) -> Option<PollutionSample> {
        self.pollution.sample(x, y)
    }

    /// Called after each tick; updates on a fixed sim-time cadence only.
    pub(super) fn tick_pollution(&mut self) {
        let every = (UPDATE_S / self.cfg.dt).round().max(1.0) as u64;
        if !self.totals.tick.is_multiple_of(every) {
            return;
        }
        let alpha = (every as f32 * self.cfg.dt / FLOW_TAU_S).min(1.0);
        let roads = self.roads.road_slots();
        let p = &mut self.pollution;
        p.flow.resize(roads, 0.0);
        for (r, flow) in p.flow.iter_mut().enumerate() {
            if !self.roads.is_road_active(r as u32) {
                *flow = 0.0;
                continue;
            }
            let cars: usize = (2 * r..2 * r + 2)
                .map(|l| self.traffic.cars(l as u32).count())
                .sum();
            *flow += (cars as f32 - *flow) * alpha;
        }
        let src = self.pollution_sources();
        self.pollution.update(&src);
    }

    fn pollution_sources(&self) -> Sources {
        let mut src = self.pollution.sources();
        self.road_sources(&mut src);
        for b in self.buildings.active_buildings() {
            if self.under_construction(b) {
                continue;
            }
            self.factory_sources(b, &mut src);
        }
        for p in self.power.active_plants() {
            let (air, noise) = self.power.plant_kind[p as usize].emission();
            let at = self.power.footprint(p).bounds();
            if air > 0.0 {
                self.area_sources(at, air, noise, &mut src);
            }
        }
        self.park_boost(&mut src);
        self.fire_boost(&mut src);
        self.school_boost(&mut src);
        self.shop_boost(&mut src);
        for (total, boost) in src.boost.iter_mut().zip(self.street_boosts()) {
            *total += boost;
        }
        for (total, boost) in src.boost.iter_mut().zip(&self.shore) {
            *total += boost;
        }
        for (total, boost) in src.boost.iter_mut().zip(&self.views) {
            *total += boost;
        }
        src
    }

    /// Land value as it stands, before the first update.
    pub(super) fn value_land(&mut self) {
        let src = self.pollution_sources();
        self.pollution.derive(&src);
    }

    fn road_sources(&self, src: &mut Sources) {
        let p = &self.pollution;
        for (r, &flow) in p.flow.iter().enumerate() {
            if flow < 0.01 {
                continue;
            }
            let lane = 2 * r as u32;
            let len = self.roads.lane_len[lane as usize];
            let samples = (len / ROAD_SAMPLE_M).ceil().max(1.0);
            // `flow` counts the cars on the road, and slower ones are there for longer: what one leaves
            // behind on its way through a calm street is no more than before, and quieter (ADR 0099).
            let pace = self.roads.pace(r as u32);
            let cars = flow / samples * pace;
            let noise = match self.roads.road_class(r as u32).tree_rows() {
                0 => CAR_NOISE,
                1 => CAR_NOISE * (1.0 + TREE_NOISE) / 2.0,
                _ => CAR_NOISE * TREE_NOISE,
            } * self.side_lane_noise(r as u32)
                * if pace < 1.0 { CALM_NOISE } else { 1.0 };
            for k in 0..samples as u32 {
                let d = (k as f32 + 0.5) * len / samples;
                let (x, y) = self.roads.lane_point(lane, d, 0.0);
                if let Some(c) = p.cell_at(x, y) {
                    src.emit(c, cars * CAR_AIR, cars * noise);
                }
            }
        }
    }

    /// Share of the noise of `road` that reaches its lots: beside a side lane they are far from the main lanes.
    fn side_lane_noise(&self, road: u32) -> f32 {
        let ways = [2 * road, 2 * road + 1].map(|lane| match self.roads.has_side_lane(lane) {
            true => Some(SIDE_LANE_NOISE),
            false => (!self.roads.side(lane).tracks().is_empty()).then_some(1.0),
        });
        match ways {
            [Some(a), Some(b)] => (a + b) / 2.0,
            [a, b] => a.or(b).unwrap_or(1.0),
        }
    }

    /// The class of the road `lot` faces.
    pub(super) fn lot_street(&self, lot: LotId) -> RoadClass {
        self.roads.road_class(self.lots.road[lot as usize])
    }

    /// The land value each cell gains from the streets of the lots on it, built on or not: the
    /// most any one of them gives.
    pub(super) fn street_boosts(&self) -> Vec<f32> {
        let mut most = vec![0.0f32; self.pollution.len()];
        for lot in self.lots.active_lots() {
            let street = self.lot_street(lot);
            let boost = match street.tree_rows() {
                0 if street == RoadClass::Pedestrian => PEDESTRIAN_BOOST,
                0 => continue,
                1 => TREE_BOOST / 2.0,
                _ => TREE_BOOST,
            };
            for &cell in self.lots.cells(lot) {
                let c = self.pollution.cell_of_zone_cell(cell, self.zones.cols);
                most[c] = most[c].max(boost);
            }
        }
        most
    }

    /// An industrial building's emission, by its footprint's area.
    fn factory_sources(&self, b: BuildingId, src: &mut Sources) {
        if self.farms.barn(b) {
            return;
        }
        let scale = match self.buildings.zone[b as usize] {
            Zone::IndustrialLow => 1.0,
            Zone::IndustrialHigh => HIGH_DENSITY,
            _ => return,
        };
        let ring = self.buildings.footprint(b);
        let mut area = 0.0;
        let mut bounds = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for (k, p) in ring.iter().enumerate() {
            let q = ring[(k + 1) % ring.len()];
            area += p.0 * q.1 - q.0 * p.1;
            bounds = [
                bounds[0].min(p.0),
                bounds[1].min(p.1),
                bounds[2].max(p.0),
                bounds[3].max(p.1),
            ];
        }
        let emission = (area / 2.0).abs() / 1000.0 * scale;
        self.area_sources(
            bounds,
            emission * FACTORY_AIR,
            emission * FACTORY_NOISE,
            src,
        );
    }

    /// Air and noise spread over the cells under `bounds` (`[min_x, min_y, max_x, max_y]`);
    /// ground pollution under them and in the ring of cells around.
    fn area_sources(&self, bounds: [f32; 4], air: f32, noise: f32, src: &mut Sources) {
        let p = &self.pollution;
        let (Some(lo), Some(hi)) = (
            p.cell_at(bounds[0], bounds[1]),
            p.cell_at(bounds[2], bounds[3]),
        ) else {
            return;
        };
        let cols = p.cols as usize;
        let (c0, r0, c1, r1) = (lo % cols, lo / cols, hi % cols, hi / cols);
        let cells = ((c1 - c0 + 1) * (r1 - r0 + 1)) as f32;
        for r in r0.saturating_sub(1)..=(r1 + 1).min(p.rows as usize - 1) {
            for c in c0.saturating_sub(1)..=(c1 + 1).min(cols - 1) {
                let i = r * cols + c;
                let under = (r0..=r1).contains(&r) && (c0..=c1).contains(&c);
                let ground = if under {
                    src.emit(i, air / cells, noise / cells);
                    GroundSource::Under
                } else {
                    GroundSource::Beside
                };
                src.deposit(i, ground);
            }
        }
    }

    /// Demand a due lot's use needs before it builds: 0 on clean land, more as land value
    /// falls below that (ADR 0037, 0060), and for a shop while a busier place is free (ADR 0112). Less than
    /// none along old lanes and field edges, which fill first (ADR 0113). Mean land value over the lot's zone cells.
    /// Townhouses fill last on land with no shops, school or trees nearby (ADR 0076).
    pub(super) fn land_threshold(&self, lot: LotId, zone: Zone) -> i32 {
        let people = match zone {
            zone if zone.is_home() => RESIDENTIAL_LAND_PEOPLE,
            Zone::CommercialLow | Zone::CommercialHigh | Zone::Office => COMMERCIAL_LAND_PEOPLE,
            _ => 0,
        };
        let (base, land) = (i32::from(LAND_BASE_BYTE), i32::from(self.lot_land(lot)));
        let dull = if zone == Zone::Townhouse {
            let better = TOWNHOUSE_LAND - base;
            (TOWNHOUSE_LAND - land).clamp(0, better) * TOWNHOUSE_PEOPLE / better
        } else if matches!(zone, Zone::CommercialLow | Zone::CommercialHigh) {
            self.holds_out(lot)
        } else {
            0
        };
        (base - land).max(0) * people / base + dull - self.old_way_people(lot)
    }

    /// Mean land value over `lot`'s cells, `0..=255`.
    pub(super) fn lot_land(&self, lot: LotId) -> u8 {
        let p = &self.pollution;
        let cols = self.zones.cols;
        p.land_of(
            self.lots
                .cells(lot)
                .iter()
                .map(|&c| p.cell_of_zone_cell(c, cols)),
        )
    }
}
