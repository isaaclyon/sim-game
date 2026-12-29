//! Districts (ADR 0099): ground the mayor draws block by block, and what the council decided for each.
//! A district is kept as zone cells, so it outlives the blocks and roads it was drawn over. What a rule
//! does to a road is derived from those cells and never saved.

mod facts;

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::World;
use crate::geometry::Point;
use crate::road::RoadId;
use crate::zone::ZONE_CELL as CELL;

pub use facts::{DistrictInfo, STREET_STRIDE};

/// Districts a city can have: as many as the board can list.
pub const MOST_DISTRICTS: usize = 12;
/// Metres from the middle of a road to where it is asked whose ground lies beside it: past the cells
/// that a road's line cuts through.
const BESIDE_M: f32 = 12.0;
/// Metres between the places along a road where that is asked.
const ASK_EVERY_M: f32 = 10.0;

/// What the council can decide for one district. Append-only: saves count terms in this order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum DistrictPolicy {
    /// 30 km/h on every street but main roads: off or on.
    CalmStreets = 0,
}

impl DistrictPolicy {
    pub const ALL: [DistrictPolicy; 1] = [DistrictPolicy::CalmStreets];

    pub fn from_u8(v: u8) -> Option<Self> {
        Self::ALL.get(usize::from(v)).copied()
    }
}

/// What was decided for one district.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Rules {
    calm: bool,
    /// Per policy, the first session it may be decided again; shorter where nobody has decided yet.
    free_from: Vec<u32>,
}

/// Saved after the council.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Districts {
    /// District per zone cell, 0 = none; empty until one is drawn.
    cells: Vec<u8>,
    /// By district number less one.
    rules: Vec<Rules>,
    /// Goes up with every change, for the map.
    #[serde(skip)]
    pub version: u32,
}

/// Why a drag would change nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum DistrictRefusal {
    #[default]
    None = 0,
    /// No block there that it could add or take.
    Nothing = 1,
    /// The district's borders stand while a decision for it does.
    Held = 2,
    TooMany = 3,
}

/// What a drag would do.
#[derive(Default)]
pub struct DistrictPlan {
    pub refusal: DistrictRefusal,
    /// The district it adds to, or 0 when it takes ground away.
    pub id: u8,
    /// Whether that district is new.
    pub new: bool,
    /// The blocks that would change.
    pub outlines: Vec<Vec<Point>>,
    cells: Vec<u32>,
}

impl Districts {
    fn at(&self, cell: u32) -> u8 {
        self.cells.get(cell as usize).map_or(0, |&d| d)
    }

    fn rules(&self, id: u8) -> Option<&Rules> {
        self.rules.get(usize::from(id).checked_sub(1)?)
    }

    fn is_calm(&self, id: u8) -> bool {
        self.rules(id).is_some_and(|r| r.calm)
    }

    /// Whether district `id` has any ground.
    fn exists(&self, id: u8) -> bool {
        id != 0 && self.cells.contains(&id)
    }

    /// The first session `policy` may be decided again in district `id`.
    fn free_from(&self, id: u8, policy: DistrictPolicy) -> u32 {
        let term = self
            .rules(id)
            .and_then(|r| r.free_from.get(policy as usize));
        term.map_or(0, |&s| s)
    }

    pub(super) fn hash_into(&self, mix: &mut impl FnMut(u64)) {
        for (c, &d) in self.cells.iter().enumerate().filter(|&(_, &d)| d != 0) {
            mix((c as u64) << 8 | u64::from(d));
        }
        for (d, r) in self.rules.iter().enumerate() {
            if *r != Rules::default() {
                mix((d as u64) << 1 | u64::from(r.calm));
                r.free_from.iter().for_each(|&s| mix(u64::from(s)));
            }
        }
    }
}

impl World {
    /// The district at a point, 0 for none.
    pub fn district_at(&self, p: Point) -> u8 {
        self.zones.index_at(p).map_or(0, |c| self.districts.at(c))
    }

    /// Whether some decision for district `id` still stands.
    fn district_held(&self, id: u8) -> bool {
        let now = self.session();
        (DistrictPolicy::ALL.iter()).any(|&p| self.districts.free_from(id, p) > now)
    }

    /// What a drag along `path` would do: started in a district it adds blocks to that one, elsewhere
    /// it makes a new one. It leaves other districts' ground alone. With `erase` it takes blocks out.
    pub fn plan_district(&mut self, path: &[Point], erase: bool) -> DistrictPlan {
        let refuse = |refusal| DistrictPlan {
            refusal,
            ..DistrictPlan::default()
        };
        let Some(&start) = path.first() else {
            return refuse(DistrictRefusal::Nothing);
        };
        let here = self.district_at(start);
        if here != 0 && self.district_held(here) {
            return refuse(DistrictRefusal::Held);
        }
        let free = (1..=MOST_DISTRICTS as u8).find(|&d| !self.districts.exists(d));
        let id = match (erase, here, free) {
            (true, ..) => 0,
            (_, 0, None) => return refuse(DistrictRefusal::TooMany),
            (_, 0, Some(free)) => free,
            _ => here,
        };
        let mut plan = DistrictPlan {
            id,
            new: !erase && here == 0,
            ..DistrictPlan::default()
        };
        for b in self.blocks_along(path) {
            let mut cells = self.blocks.ground_cells(b, &self.zones);
            cells.retain(|&c| {
                let d = self.districts.at(c);
                if erase {
                    d != 0 && !self.district_held(d)
                } else {
                    d == 0
                }
            });
            if !cells.is_empty() {
                plan.outlines.push(self.blocks.outline(b).to_vec());
                plan.cells.extend(cells);
            }
        }
        if erase {
            for &p in path {
                self.take_stray(p, &mut plan);
            }
        }
        if plan.cells.is_empty() {
            return refuse(DistrictRefusal::Nothing);
        }
        plan
    }

    /// District ground outlives its block when a road round it goes, and then no block picks it. Adds
    /// the piece of such ground at `p` to what `plan` takes out, outlined by its bounds.
    fn take_stray(&self, p: Point, plan: &mut DistrictPlan) {
        let id = self.district_at(p);
        if id == 0 || self.district_held(id) {
            return;
        }
        // A drag may cross the same piece at several points.
        let mut seen: BTreeSet<u32> = plan.cells.iter().copied().collect();
        let first = plan.cells.len();
        let mut bounds = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        let mut next: Vec<u32> = self.zones.index_at(p).into_iter().collect();
        while let Some(c) = next.pop() {
            let (x, y) = self.zones.centre(c);
            let stray = self.districts.at(c) == id && self.blocks.at((x, y)).is_none();
            if !stray || !seen.insert(c) {
                continue;
            }
            plan.cells.push(c);
            let r = CELL / 2.0;
            bounds = [
                bounds[0].min(x - r),
                bounds[1].min(y - r),
                bounds[2].max(x + r),
                bounds[3].max(y + r),
            ];
            let beside = [(-CELL, 0.0), (CELL, 0.0), (0.0, -CELL), (0.0, CELL)];
            next.extend((beside.iter()).filter_map(|d| self.zones.index_at((x + d.0, y + d.1))));
        }
        if plan.cells.len() > first {
            let [x0, y0, x1, y1] = bounds;
            (plan.outlines).push(vec![(x0, y0), (x1, y0), (x1, y1), (x0, y1)]);
        }
    }

    /// `Command::DrawDistrict`. False if it changed nothing.
    pub(super) fn draw_district(&mut self, path: &[Point], erase: bool) -> bool {
        let plan = self.plan_district(path, erase);
        if plan.refusal != DistrictRefusal::None {
            return false;
        }
        self.districts.cells.resize(self.zones.cells.len(), 0);
        for &c in &plan.cells {
            self.districts.cells[c as usize] = plan.id;
        }
        // A district without ground is gone, and what was decided for it with it.
        for d in 0..self.districts.rules.len() {
            if !self.districts.exists(d as u8 + 1) {
                self.districts.rules[d] = Rules::default();
            }
        }
        self.districts.version += 1;
        self.sync_calm();
        true
    }

    /// Decides that `policy` is at `level` in district `id` from now on, by the rules of `enact`.
    pub(super) fn enact_in(&mut self, id: u8, policy: DistrictPolicy, level: u8) -> bool {
        let DistrictPolicy::CalmStreets = policy;
        if !self.districts.exists(id)
            || level > 1
            || self.districts.is_calm(id) == (level == 1)
            || self.districts.free_from(id, policy) > self.session()
            || self.decisions_left() == 0
        {
            return false;
        }
        let free_from = self.use_decision();
        let d = &mut self.districts;
        let at = usize::from(id) - 1;
        if d.rules.len() <= at {
            d.rules.resize(at + 1, Rules::default());
        }
        let rules = &mut d.rules[at];
        rules.calm = level == 1;
        if rules.free_from.len() <= policy as usize {
            rules.free_from.resize(policy as usize + 1, 0);
        }
        rules.free_from[policy as usize] = free_from;
        d.version += 1;
        self.sync_calm();
        true
    }

    /// The district `road` runs inside: the one on both its sides, along more than half of it. A road
    /// on the edge is in none, so that whoever a rule sends away has a way round.
    pub(super) fn district_of(&self, road: RoadId) -> u8 {
        let lane = 2 * road;
        let len = self.roads.lane_len[lane as usize];
        let asks = (len / ASK_EVERY_M).ceil().max(1.0);
        let mut votes = [0u32; MOST_DISTRICTS + 1];
        for k in 0..asks as u32 {
            let at = (k as f32 + 0.5) * len / asks;
            let [a, b] =
                [BESIDE_M, -BESIDE_M].map(|s| self.district_at(self.roads.lane_point(lane, at, s)));
            votes[usize::from(if a == b { a } else { 0 })] += 1;
        }
        let half = asks as u32 / 2;
        (1..votes.len()).find(|&d| votes[d] > half).unwrap_or(0) as u8
    }

    /// The calm streets as the districts and roads stand now.
    fn calm_roads(&self) -> Vec<bool> {
        if !self.districts.rules.iter().any(|r| r.calm) {
            return Vec::new();
        }
        (0..self.roads.lane_count() as RoadId / 2)
            .map(|r| {
                self.roads.is_road_active(r)
                    && !self.roads.road_class(r).is_main()
                    && self.districts.is_calm(self.district_of(r))
            })
            .collect()
    }

    /// Puts the calm streets' limit on the roads it now holds for and lifts it from the others, then
    /// brings what depends on the roads up to date if any changed.
    fn sync_calm(&mut self) {
        self.refresh_calm();
        self.sync_roads();
    }

    /// The first half of that, for `sync_roads` itself after an edit to the roads.
    pub(super) fn refresh_calm(&mut self) {
        let calm = self.calm_roads();
        self.roads.set_limits(calm, self.land.grades(&self.roads));
    }

    /// The first session something may be decided again, for everything decided for a district.
    pub(super) fn district_terms(&self) -> impl Iterator<Item = u32> {
        (self.districts.rules.iter()).flat_map(|r| r.free_from.iter().copied())
    }

    /// Whether loaded districts could have come about by now. `council_is_sound` checks their terms.
    pub(super) fn districts_are_sound(&self) -> bool {
        let d = &self.districts;
        (d.cells.is_empty() || d.cells.len() == self.zones.cells.len())
            && d.cells.iter().all(|&c| usize::from(c) <= MOST_DISTRICTS)
            && d.rules.len() <= MOST_DISTRICTS
            && d.rules.iter().enumerate().all(|(i, r)| {
                r.free_from.len() <= DistrictPolicy::ALL.len()
                    && (!r.calm || r.free_from.first().is_some_and(|&s| s != 0))
                    && (*r == Rules::default() || d.exists(i as u8 + 1))
            })
    }
}

#[cfg(test)]
mod tests;
