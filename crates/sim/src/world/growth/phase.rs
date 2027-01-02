//! What developers ask to build next: the block that needs the least new street, of those the town wants.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::plan::{Face, Street};
use super::{Area, Wait, World};
use crate::block::{self, Rect};
use crate::geometry::{Point, dist};
use crate::poly;
use crate::quarter::QuarterPlan;
use crate::road::RoadClass;
use crate::snap::{self, Plan};
use crate::world::money;
use crate::world::sites::Ground;
use crate::zone::{ZONE_CELL, Zone};

/// A share of an area's zoned lots, one in this many, and this many at least, may be empty when
/// developers ask for more.
const EMPTY_ONE_IN: usize = 4;
const EMPTY_LOTS: usize = 3;
/// Blocks tried before an area is given up, when something stands in the way of each.
const TRIES: usize = 12;
/// Zoned ground under this asks for the next block too, square metres.
const SMALL_M2: f32 = 3_000.0;

/// What a phase is for. The page words it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum Reason {
    Homes = 0,
    Shops = 1,
    Industry = 2,
    Offices = 3,
    /// Streets, and blocks left open.
    Streets = 4,
}

#[derive(Serialize, Deserialize)]
pub(super) struct Proposal {
    /// Of the area's plan.
    pub streets: Vec<u16>,
    pub faces: Vec<u16>,
    pub reason: Reason,
    pub cost: i64,
}

impl Reason {
    fn of(zone: Zone) -> Self {
        match zone.base() {
            z if z.is_shop() && z != Zone::Mixed => Self::Shops,
            Zone::Office => Self::Offices,
            Zone::IndustrialLow | Zone::IndustrialHigh | Zone::Industry => Self::Industry,
            _ => Self::Homes,
        }
    }

    fn zone(self) -> Zone {
        match self {
            Self::Homes => Zone::ResidentialLow,
            Self::Shops => Zone::CommercialLow,
            Self::Industry => Zone::IndustrialLow,
            Self::Offices => Zone::Office,
            Self::Streets => Zone::None,
        }
    }
}

impl Face {
    /// The ground of each zone, square metres.
    pub fn ground(&self) -> impl Iterator<Item = (Zone, f32)> + '_ {
        (self.zones.iter()).filter_map(|(z, cells)| {
            Some((
                Zone::from_u8(*z)?,
                cells.len() as f32 * ZONE_CELL * ZONE_CELL,
            ))
        })
    }
}

/// Junctions of planned streets, by exact place.
fn key(p: Point) -> (u32, u32) {
    (p.0.to_bits(), p.1.to_bits())
}

impl World {
    /// People or jobs the town wants of what stands on `reason`'s land.
    pub(super) fn wanted(&self, reason: Reason) -> i32 {
        self.demand_for(reason.zone()).max(0)
    }

    /// Whether each end of each street, two per street, is on a road that stands.
    pub(super) fn live_ends(&self, streets: &[Street]) -> Vec<bool> {
        let roads: Vec<_> = (self.roads.active_roads())
            .map(|r| self.roads.shape(r))
            .map(|s| (s, block::shape_rect(s)))
            .collect();
        (streets.iter())
            .flat_map(|s| [s.road.a, s.road.b])
            .map(|p| {
                roads.iter().any(|(s, r)| {
                    let near = [p.0 - 1.0, p.1 - 1.0, p.0 + 1.0, p.1 + 1.0];
                    block::intersects(*r, near) && dist(s.point(s.nearest(p)), p) < 1.0
                })
            })
            .collect()
    }

    /// The next thing to ask for, or why nothing is asked; `Err(None)` when nothing can be built.
    /// `wanted` is the demand for each kind of building.
    pub(super) fn next_phase(
        &self,
        area: &Area,
        wanted: impl Fn(Reason) -> i32,
    ) -> Result<Proposal, Option<Wait>> {
        let ways = Ways::find(&area.streets, &self.live_ends(&area.streets));
        let mut options = Vec::new();
        let mut unwanted = false;
        for (i, face) in area.faces.iter().enumerate().filter(|(_, f)| !f.zoned) {
            let Some((extra, streets)) = ways.to(&area.streets, face) else {
                continue;
            };
            let best = (face.ground())
                .map(|(z, m2)| (wanted(Reason::of(z)), m2, Reason::of(z)))
                .filter(|o| o.0 > 0)
                .max_by(|a, b| a.1.total_cmp(&b.1));
            let reason = match best {
                Some((_, _, reason)) => reason,
                None if face.zones.is_empty() => Reason::Streets,
                None => {
                    unwanted = true;
                    continue;
                }
            };
            options.push((reason == Reason::Streets, extra, i, streets, reason));
        }
        options.sort_by(|a, b| {
            (a.0.cmp(&b.0))
                .then(a.1.total_cmp(&b.1))
                .then(a.2.cmp(&b.2))
        });
        // Blocks left open wait until the others are built.
        if unwanted && options.first().is_none_or(|o| o.0) {
            return Err(Some(Wait::Demand));
        }
        let tries = options.iter().take(TRIES);
        for (k, (_, _, _, first, reason)) in tries.enumerate() {
            let mut streets = first.clone();
            let faces = area.faces_within(&streets);
            if *reason != Reason::Streets
                && area.zoned_ground(&faces) < SMALL_M2
                && let Some(next) = options.get(k + 1).filter(|o| !o.0)
            {
                streets.extend(&next.3);
            }
            for mut set in [streets, first.clone()] {
                set.sort_unstable();
                set.dedup();
                if let Some((_, cost)) = self.fit_phase(area, &set) {
                    return Ok(Proposal {
                        faces: area.faces_within(&set),
                        streets: set,
                        reason: *reason,
                        cost,
                    });
                }
            }
        }
        // Streets round no block: what links the area to others.
        let left: Vec<u16> = (area.streets.iter().enumerate())
            .filter(|(_, s)| !s.built)
            .map(|(i, _)| i as u16)
            .collect();
        if options.is_empty()
            && !left.is_empty()
            && let Some((_, cost)) = self.fit_phase(area, &left)
        {
            return Ok(Proposal {
                faces: area.faces_within(&left),
                streets: left,
                reason: Reason::Streets,
                cost,
            });
        }
        Err(None)
    }

    /// The plans and price of some of an area's streets; `None` if they would take anything.
    pub(super) fn fit_phase(
        &self,
        area: &Area,
        streets: &[u16],
    ) -> Option<(Vec<(Plan, RoadClass)>, i64)> {
        let mut net = self.roads.clone();
        let (mut plans, mut cost, mut ground) = (Vec::new(), 0, Ground::default());
        for &i in streets {
            let road = area.streets[usize::from(i)].road;
            net.rebuild_adjacency();
            let plan = snap::plan(&net, road.shape(), None)?;
            if plan.new_legs(&net).next().is_none() {
                continue;
            }
            cost += money::plan_cost(&net, &self.land, &plan, road.class, self.era);
            ground.road(road.shape(), road.class);
            snap::apply(&mut net, &plan, road.class, |_, _| {});
            plans.push((plan, road.class));
        }
        if !self.sites().under(&ground).is_empty() {
            return None;
        }
        let plan = QuarterPlan {
            roads: plans,
            zones: Vec::new(),
        };
        (plan.roads.is_empty() || !self.takes_anything(&plan)).then_some((plan.roads, cost))
    }

    /// Builds what `area` proposes: its streets, then the zoning of the blocks they close.
    pub(super) fn build_phase(&mut self, area: &mut Area) -> bool {
        self.refresh_blocks();
        let Some(p) = &area.proposal else {
            return false;
        };
        let Some((plans, cost)) = self.fit_phase(area, &p.streets) else {
            return false;
        };
        if cost != p.cost || !self.can_afford(cost) {
            return false;
        }
        let streets: Vec<_> = (p.streets.iter())
            .map(|&s| area.streets[usize::from(s)].road)
            .map(|r| (r.shape(), r.class))
            .collect();
        self.built_unasked(&streets);
        if !plans.is_empty() {
            self.add_plans(plans, cost, false);
        }
        for &s in &p.streets {
            area.streets[usize::from(s)].built = true;
        }
        let sites = self.sites();
        let mut changed = Vec::new();
        for &f in &p.faces {
            let face = &mut area.faces[usize::from(f)];
            face.zoned = true;
            for (zone, cells) in &face.zones {
                // What the player has zoned or placed meanwhile stays.
                let free: Vec<u32> = (cells.iter().copied())
                    .filter(|&c| self.zones.zone(c) == Zone::None)
                    .filter(|&c| !sites.cover(self.zones.centre(c)) && !self.protected_field(c))
                    .collect();
                let zone = Zone::from_u8(*zone).expect("planned as a zone");
                changed.extend(self.zones.set(&free, zone));
            }
        }
        changed.sort_unstable();
        if !changed.is_empty() {
            let rect = self.cells_rect(&changed);
            self.after_zoning(rect, &changed);
        }
        true
    }

    pub(super) fn cells_rect(&self, cells: &[u32]) -> Rect {
        cells
            .iter()
            .fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |r, &c| {
                let (x, y) = self.zones.centre(c);
                block::union(r, [x, y, x, y])
            })
    }

    /// Whether builders still have land in the area.
    pub(super) fn has_empty_lots(&self, area: &Area) -> bool {
        // By place, since a plan made again no longer knows which of its blocks are built.
        let (mut all, mut empty) = (0, 0);
        for l in self.lots.active_lots() {
            if poly::contains(&area.outline, self.lot_middle(l)) {
                all += 1;
                empty += usize::from(self.buildings.to_come(l));
            }
        }
        empty > EMPTY_LOTS.max(all / EMPTY_ONE_IN)
    }
}

impl Area {
    /// Blocks not zoned yet with every street round them built or in `streets`.
    fn faces_within(&self, streets: &[u16]) -> Vec<u16> {
        (self.faces.iter().enumerate())
            .filter(|(_, f)| !f.zoned)
            .filter(|(_, f)| {
                (f.streets.iter())
                    .all(|s| self.streets[usize::from(*s)].built || streets.contains(s))
            })
            .map(|(i, _)| i as u16)
            .collect()
    }

    pub(super) fn zoned_ground(&self, faces: &[u16]) -> f32 {
        (faces.iter())
            .flat_map(|&f| self.faces[usize::from(f)].ground())
            .map(|(_, m2)| m2)
            .sum()
    }
}

/// The shortest way over unbuilt streets from the town to each planned junction.
struct Ways {
    /// Metres of street to build to get there, and the last of them.
    to: BTreeMap<(u32, u32), (f32, Option<u16>)>,
    length: Vec<f32>,
}

impl Ways {
    fn find(streets: &[Street], live: &[bool]) -> Self {
        let mut to = BTreeMap::new();
        let mut length = Vec::new();
        for (i, s) in streets.iter().enumerate() {
            length.push(s.road.shape().lengths().last().copied().unwrap_or(0.0));
            for (k, p) in [s.road.a, s.road.b].into_iter().enumerate() {
                if live[2 * i + k] || s.built {
                    to.insert(key(p), (0.0, None));
                }
            }
        }
        // An area has a few hundred streets at most, and ways out of town are short.
        loop {
            let mut better = false;
            for (i, s) in streets.iter().enumerate().filter(|(_, s)| !s.built) {
                for (from, on) in [(s.road.a, s.road.b), (s.road.b, s.road.a)] {
                    let Some(&(d, _)) = to.get(&key(from)) else {
                        continue;
                    };
                    let d = d + length[i];
                    if to.get(&key(on)).is_none_or(|o| d < o.0) {
                        to.insert(key(on), (d, Some(i as u16)));
                        better = true;
                    }
                }
            }
            if !better {
                return Self { to, length };
            }
        }
    }

    /// Metres of street that close `face` and join it to the town, and the streets.
    fn to(&self, streets: &[Street], face: &Face) -> Option<(f32, Vec<u16>)> {
        let mut set: Vec<u16> = (face.streets.iter().copied())
            .filter(|&s| !streets[usize::from(s)].built)
            .collect();
        let ends = |s: u16| {
            let road = streets[usize::from(s)].road;
            [road.a, road.b]
        };
        if !set.is_empty() {
            let mut at = (set.iter().flat_map(|&s| ends(s)))
                .filter(|&p| self.to.contains_key(&key(p)))
                .min_by(|&a, &b| self.to[&key(a)].0.total_cmp(&self.to[&key(b)].0))?;
            while let Some(s) = self.to[&key(at)].1 {
                if !set.contains(&s) {
                    set.push(s);
                }
                let [a, b] = ends(s);
                at = if a == at { b } else { a };
            }
        }
        let metres = set.iter().map(|&s| self.length[usize::from(s)]).sum();
        Some((metres, set))
    }
}
