//! Batteries and fuel (ADR 0073): what charges, what drains, and what gas costs to burn.
//!
//! Levels are stored; everything else is derived from the allocation. They change once per
//! output step, by what the allocation of the step just ended drew or left over.

use super::super::World;
use crate::clock::clock_seconds;
use crate::power::{OUTPUT_STEP_S, PlantKind};

impl World {
    /// Per grid, what its batteries can still take.
    pub(super) fn battery_room(&self) -> Vec<u32> {
        let mut room = vec![0; self.power_cache.pool.len()];
        for p in self.power.active_plants() {
            let i = p as usize;
            if let Some(room) = room.get_mut(self.power_cache.grids.piece[i] as usize) {
                *room += self.power.plant_kind[i].capacity() - self.power.plant_level[i];
            }
        }
        room
    }

    /// Fuel burned now, cents per clock hour.
    pub(in crate::world) fn fuel_cents(&self) -> i64 {
        let grids = 0..self.power_cache.pool.len();
        let burned: i64 = grids.map(|g| i64::from(self.grid_flow(g).from_gas)).sum();
        burned * PlantKind::Gas.fuel_cents()
    }

    /// Called after each tick, before anything asks for power at the new time: as an output
    /// step ends, each grid's batteries give what was drawn from them or take what was spare,
    /// the oldest battery first.
    pub(in crate::world) fn tick_power(&mut self) {
        let step = |tick| clock_seconds(tick, self.cfg.dt) / OUTPUT_STEP_S;
        let tick = self.totals.tick;
        if step(tick) == step(tick.saturating_sub(1)) {
            return;
        }
        let mut flows: Vec<_> = (0..self.power_cache.pool.len())
            .map(|g| self.grid_flow(g))
            .collect();
        for i in 0..self.power.plant_active.len() {
            let capacity = self.power.plant_kind[i].capacity();
            if !self.power.plant_active[i] || capacity == 0 {
                continue;
            }
            let flow = &mut flows[self.power_cache.grids.piece[i] as usize];
            let level = &mut self.power.plant_level[i];
            let out = flow.from_batteries.min(*level);
            flow.from_batteries -= out;
            let into = flow.spare.min(capacity - *level);
            flow.spare -= into;
            *level = *level - out + into;
        }
    }

    /// Per plant ID, what it gives now: a gas plant its share of what its grid burns, the
    /// oldest first; a battery what it gives, below 0 while it charges.
    pub(super) fn plant_flows(&self) -> Vec<i64> {
        let c = &self.power_cache;
        let mut flows: Vec<_> = (0..c.pool.len()).map(|g| self.grid_flow(g)).collect();
        let mut out: Vec<i64> = c.output.iter().map(|&o| i64::from(o)).collect();
        for p in self.power.active_plants() {
            let i = p as usize;
            let flow = &mut flows[c.grids.piece[i] as usize];
            match self.power.plant_kind[i] {
                PlantKind::Gas => {
                    let burned = flow.from_gas.min(PlantKind::Gas.peak());
                    flow.from_gas -= burned;
                    out[i] = i64::from(burned);
                }
                PlantKind::Battery => {
                    let level = self.power.plant_level[i];
                    let given = flow.from_batteries.min(level);
                    flow.from_batteries -= given;
                    let taken = flow.spare.min(PlantKind::Battery.capacity() - level);
                    flow.spare -= taken;
                    out[i] = i64::from(given) - i64::from(taken);
                }
                _ => {}
            }
        }
        out
    }
}
