//! What the map and the council board show of the districts. Read-only.

use super::{DistrictPolicy, MOST_DISTRICTS};
use crate::geometry::Point;
use crate::world::World;

/// Floats per street in `write_district_streets`.
pub const STREET_STRIDE: usize = 5;

const NAMES: [&str; 24] = [
    "Old Quarter",
    "Orchard Hill",
    "Stonegate",
    "Saint Anne's",
    "The Maltings",
    "Chapel End",
    "Greenbank",
    "Marlow Park",
    "Potter's Field",
    "Eastgate",
    "Tanners Row",
    "Cherry Mount",
    "Beacon Hill",
    "Lower Mill",
    "Abbey Green",
    "Weavers",
    "Market Side",
    "Hawthorn",
    "Priory Park",
    "Upper Common",
    "Coopers Yard",
    "Lantern Hill",
    "Westfield",
    "The Paddocks",
];

/// One district for its card. A card promises nothing: these are today's figures.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DistrictInfo {
    pub id: u8,
    /// The middle of its ground.
    pub at: Point,
    pub calm: bool,
    /// The day calm streets may be decided again; `None` if they may be now.
    pub held_until: Option<u32>,
    /// Streets inside it that the rule holds for or would, main roads left out.
    pub streets: u32,
    pub residents: u32,
    /// Private cars driving on those streets now, and those of them that neither come from the
    /// district nor go to it.
    pub cars: u32,
    pub passing: u32,
}

impl World {
    /// District `id`'s name: from the city's seed, and no two alike.
    pub fn district_name(&self, id: u8) -> &'static str {
        NAMES[(self.cfg.seed as usize % NAMES.len() + usize::from(id) * 7) % NAMES.len()]
    }

    /// District per zone cell, 0 = none; empty while there is none.
    pub fn district_cells(&self) -> &[u8] {
        &self.districts.cells
    }

    /// Counts up whenever the ground or the rules of a district change.
    pub fn districts_version(&self) -> u32 {
        self.districts.version
    }

    pub fn districts(&self) -> Vec<DistrictInfo> {
        let mut sums = [(0.0f64, 0.0f64, 0u32); MOST_DISTRICTS + 1];
        for (c, &d) in self.districts.cells.iter().enumerate() {
            if d != 0 {
                let (x, y) = self.zones.centre(c as u32);
                let s = &mut sums[usize::from(d)];
                *s = (s.0 + f64::from(x), s.1 + f64::from(y), s.2 + 1);
            }
        }
        let mut out: Vec<DistrictInfo> = (1..sums.len())
            .filter(|&d| sums[d].2 > 0)
            .map(|d| {
                let id = d as u8;
                let (x, y, n) = sums[d];
                let free = self.districts.free_from(id, DistrictPolicy::CalmStreets);
                DistrictInfo {
                    id,
                    at: ((x / f64::from(n)) as f32, (y / f64::from(n)) as f32),
                    calm: self.districts.is_calm(id),
                    held_until: (free > self.session()).then(|| Self::opens(free)),
                    streets: 0,
                    residents: 0,
                    cars: 0,
                    passing: 0,
                }
            })
            .collect();
        if out.is_empty() {
            return out;
        }
        let place = |b| self.district_at(self.building_centre(b));
        for r in self.roads.active_roads() {
            if self.roads.road_class(r).is_main() {
                continue;
            }
            let id = self.district_of(r);
            let Some(info) = out.iter_mut().find(|i| i.id == id) else {
                continue;
            };
            info.streets += 1;
            for agent in (2 * r..2 * r + 2).flat_map(|lane| self.traffic.cars(lane)) {
                let Some(c) = self.agents.citizen[agent as usize] else {
                    continue;
                };
                info.cars += 1;
                let from = place(self.citizens.location[c as usize]);
                let to = self.citizens.destination[c as usize].map_or(0, place);
                info.passing += u32::from(from != id && to != id);
            }
        }
        for (h, &home) in self.homes.building.iter().enumerate() {
            let Some(hh) =
                self.homes.household[h].filter(|&hh| self.households.active[hh as usize])
            else {
                continue;
            };
            let id = place(home);
            if let Some(info) = out.iter_mut().find(|i| i.id == id) {
                info.residents += self.households.members[hh as usize].len() as u32;
            }
        }
        out
    }

    /// `[ax, ay, bx, by, calm]` per rendered segment of a street that lies in a district and is no main
    /// road: where calm streets hold, or would.
    pub fn write_district_streets(&self, out: &mut Vec<f32>) {
        out.clear();
        if self.districts.cells.is_empty() {
            return;
        }
        for r in self.roads.active_roads() {
            if self.roads.road_class(r).is_main() || self.district_of(r) == 0 {
                continue;
            }
            let calm = f32::from(u8::from(self.roads.is_calm(r)));
            for (_, a, _, b) in self.roads.shape(r).segments() {
                out.extend([a.0, a.1, b.0, b.1, calm]);
            }
        }
    }
}
