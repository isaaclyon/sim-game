//! What the build menu and the inspector say about plants (ADR 0073). Read-only.

use super::super::World;
use super::plant_price;
use crate::power::PlantKind;
use crate::power::flow::STEPS_PER_HOUR;

/// What a plant kind gives and does, for the build menu.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlantFacts {
    /// The most it ever gives, the most at night, and the least, day or night.
    pub most: u32,
    pub night: u32,
    pub least: u32,
    /// Units a battery holds, for an hour.
    pub capacity: u32,
    pub air: f32,
    pub noise: f32,
    /// Fuel for 100 units for an hour, dollars.
    pub fuel: i64,
}

pub fn plant_facts(kind: PlantKind) -> PlantFacts {
    let (air, noise) = kind.emission();
    let night = if kind == PlantKind::Solar {
        0
    } else {
        kind.peak()
    };
    PlantFacts {
        most: kind.peak(),
        night,
        least: kind.least(),
        capacity: kind.capacity() / STEPS_PER_HOUR,
        air,
        noise,
        fuel: kind.fuel_cents(),
    }
}

/// One standing plant or battery, for the inspector.
#[derive(Clone, Debug, PartialEq)]
pub struct PlantInfo {
    pub kind: PlantKind,
    /// What it gives now; a battery's is below 0 while it charges.
    pub output: i64,
    /// What a battery holds, in units for an hour; 0 for plants.
    pub stored: u32,
    /// Upkeep and fuel now, dollars per clock hour.
    pub upkeep: i64,
    pub fuel: i64,
    /// Whether any building shares its grid.
    pub joined: bool,
    /// Its footprint's corners.
    pub ground: Vec<(f32, f32)>,
}

impl World {
    /// The plant or battery whose footprint holds the point.
    pub fn plant_info(&self, x: f32, y: f32) -> Option<PlantInfo> {
        let p = self.power.plant_at(x, y, 0.0)?;
        let i = p as usize;
        let kind = self.power.plant_kind[i];
        let output = self.plant_flows()[i];
        let grid = self.power_cache.grids.piece[i];
        Some(PlantInfo {
            kind,
            output,
            stored: self.power.plant_level[i] / STEPS_PER_HOUR,
            upkeep: plant_price(kind).1,
            fuel: (output * kind.fuel_cents() + 50) / 100,
            joined: self
                .buildings
                .active_buildings()
                .any(|b| self.power_cache.grid.get(b as usize) == Some(&grid)),
            ground: self.power.footprint(p).ring().to_vec(),
        })
    }
}
