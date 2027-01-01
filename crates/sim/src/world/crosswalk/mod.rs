//! Mid-block, push-button signals (ADR 0088). One installation serves the full road.
mod lights;
mod stages;
mod walking;
use super::{Record, World};
use crate::frontage::frontage;
use crate::geometry::{Point, dist};
use crate::road::{JUNCTION_RADIUS, RoadClass, RoadId, RoadNetwork, SETBACK};
use crate::snap::Plan;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const COST: i64 = 100;
const UPKEEP: i64 = 1;
/// A stopped vehicle at a junction and room clear of the stripes, behind its stop line. Twenty-three
/// metres from the middle of all but the widest junctions.
const END: f32 = 23. - JUNCTION_RADIUS - SETBACK;
/// Beyond a turn lane, where cars wait for room in it.
const BAY_CLEAR: f32 = 4.;
const GAP: f32 = 30.;
const STOP: f32 = 16.;
/// Room for a car between the stripes' stop line and a level crossing's.
const BY_TRACK: f32 = 14.;

#[derive(Default, Serialize, Deserialize)]
pub(super) struct Crosswalks {
    /// Placement edits, independent of the lights changing as time passes.
    #[serde(skip)]
    pub(super) version: u32,
    sites: Vec<Site>,
    walks: BTreeMap<u32, walking::Walk>,
}
#[derive(Serialize, Deserialize)]
struct Site {
    on: Point,
    road: RoadId,
    at: f32,
    /// Of its first stage, seen along the road.
    light: lights::Light,
    /// Of the others, where the road has islands (ADR 0094). Saved after the world.
    #[serde(skip)]
    more: Vec<lights::Light>,
}
/// A one-point footprint identifies a crossing in any demolition list. Unlike a count,
/// it cannot grant permission to demolish another crossing after the cursor moves.
pub(super) fn write_loss(out: &mut Vec<f32>, (x, y): Point) {
    if out.is_empty() {
        out.push(0.);
    }
    out[0] += 1.;
    out.extend([1., x, y]);
}
impl Crosswalks {
    pub(super) fn points(&self) -> impl Iterator<Item = Point> + '_ {
        self.sites.iter().map(|s| s.on)
    }
    pub(super) fn records(&self) -> Vec<Record> {
        self.sites.iter().map(|s| Record::Crosswalk(s.on)).collect()
    }
    pub(super) fn index(&self, on: Point) -> Option<usize> {
        self.sites.iter().position(|s| dist(s.on, on) < 0.5)
    }
    pub(super) fn upkeep(&self) -> i64 {
        self.sites.len() as i64 * UPKEEP
    }
    /// A road added by zoning may not remove a crossing. Use points rather than road
    /// IDs: earlier cuts can split the same road before we refit the crossings.
    pub(super) fn clear_cut(&self, net: &RoadNetwork, plan: &Plan, class: RoadClass) -> bool {
        let far = |s: &Site| plan.stops.iter().all(|p| dist(s.on, (p.x, p.y)) > 23.6);
        if !self.sites.iter().all(far) {
            return false;
        }
        if self.sites.is_empty() || !net.has_wide() && !net.wants_bays() {
            return true;
        }
        // The new road can also widen a junction it does not touch the crossing at, or make one with
        // turn lanes.
        let built = super::short_blocks::built(net, plan, class);
        self.sites.iter().all(|s| {
            World::site(&built, s.on, 0.6).is_some_and(|new| has_room(&built, new.road, new.at))
        })
    }
    pub(super) fn positions(&self) -> impl Iterator<Item = (RoadId, f32)> + '_ {
        self.sites.iter().map(|s| (s.road, s.at))
    }
    /// Where along `road` its crosswalks are.
    pub(super) fn on(&self, road: RoadId) -> impl Iterator<Item = f32> + '_ {
        (self.sites.iter())
            .filter(move |s| s.road == road)
            .map(|s| s.at)
    }
    pub(super) fn clear_stop(&self, on: Point) -> bool {
        self.sites.iter().all(|s| dist(s.on, on) >= STOP)
    }
    pub(super) fn hash(&self, mix: &mut impl FnMut(u64)) {
        if !self.sites.is_empty() {
            for b in postcard::to_allocvec(self).expect("crosswalk data") {
                mix(b as u64)
            }
            if self.sites.iter().any(|s| !s.more.is_empty()) {
                for b in postcard::to_allocvec(&self.more()).expect("lights") {
                    mix(b as u64)
                }
            }
        }
    }
}
/// Whether a crossing `at` metres along `road` is clear of the junctions at both ends.
fn has_room(net: &RoadNetwork, road: RoadId, at: f32) -> bool {
    let lane = 2 * road;
    let ends = [(lane + 1, at), (lane, net.lane_len[lane as usize] - at)];
    (ends.iter())
        .all(|&(l, away)| away >= (net.junction_room(l) + END).max(net.end_room(l) + BAY_CLEAR))
}

impl World {
    fn site(net: &RoadNetwork, p: Point, reach: f32) -> Option<Site> {
        let f = frontage(net, p, reach)?;
        let road = f.road;
        let at = net.road_offset(road, f.on);
        Some(Site {
            on: f.on,
            road,
            at,
            light: Default::default(),
            more: Vec::new(),
        })
    }
    fn refusal(&self, net: &RoadNetwork, s: &Site, new: bool) -> u8 {
        let lane = 2 * s.road;
        if net.road_class(s.road) == RoadClass::Pedestrian {
            return 2;
        }
        if !has_room(net, s.road, s.at) {
            return 3;
        }
        if (-2..=2).any(|d| {
            self.land
                .needs_bridge(net.lane_point(lane, s.at + d as f32, 0.))
        }) {
            return 4;
        }
        if self.by_level_crossing(net, s.road, s.at, BY_TRACK) {
            return 9;
        }
        if new
            && self
                .crosswalks
                .sites
                .iter()
                .any(|other| dist(other.on, s.on) < GAP - 0.001)
        {
            return 5;
        }
        if self
            .active_stops()
            .any(|i| !self.transit.via[i as usize] && dist(self.transit.point(i), s.on) < STOP)
        {
            return 6;
        }
        if self.land.off_map(s.on) {
            return 8;
        }
        if new && !self.can_afford(COST) {
            return 7;
        }
        0
    }
    pub(super) fn validate_crosswalks(&self) -> crate::check::Check {
        crate::check::ensure(
            self.crosswalks.sites.iter().enumerate().all(|(i, s)| {
                self.roads.is_road_active(s.road)
                    && s.on.0.is_finite()
                    && s.on.1.is_finite()
                    && s.at.is_finite()
                    && self.crosswalks.index(s.on) == Some(i)
                    && s.light.valid()
                    && self.refusal(&self.roads, s, false) == 0
                    && (self.roads.road_offset(s.road, s.on) - s.at).abs() < 0.1
            }) && self.valid_walks()
                && self.valid_strolls(),
            "crosswalks",
        )
    }
    pub(super) fn place_crosswalk(&mut self, p: Point) -> bool {
        let Some(s) = Self::site(&self.roads, p, 20.) else {
            return false;
        };
        if self.refusal(&self.roads, &s, true) != 0 {
            return false;
        }
        self.treasury.balance -= COST;
        self.add_crosswalk(s);
        true
    }
    fn add_crosswalk(&mut self, site: Site) {
        self.crosswalks.sites.push(site);
        self.crosswalks.version = self.crosswalks.version.wrapping_add(1);
        self.fit_stage_lights();
        self.refresh_upkeep();
    }
    pub(super) fn restore_crosswalk(&mut self, p: Point) {
        if let Some(mut s) = Self::site(&self.roads, p, 0.6)
            && self.refusal(&self.roads, &s, false) == 0
        {
            s.on = p;
            self.add_crosswalk(s);
        }
    }
    pub(super) fn crosswalk_losses(&self, net: &RoadNetwork) -> Vec<Point> {
        self.crosswalks
            .sites
            .iter()
            .filter(|s| {
                Self::site(net, s.on, 0.6).is_none_or(|new| self.refusal(net, &new, false) != 0)
            })
            .map(|s| s.on)
            .collect()
    }
    pub(super) fn has_crosswalks(&self) -> bool {
        !self.crosswalks.sites.is_empty()
    }
    pub(super) fn lost_on(&self, road: RoadId) -> Vec<Point> {
        self.crosswalks
            .sites
            .iter()
            .filter(|s| s.road == road)
            .map(|s| s.on)
            .collect()
    }
    pub(super) fn refit_crosswalks(&mut self) {
        let mut sites = std::mem::take(&mut self.crosswalks.sites);
        sites.retain_mut(|s| {
            let Some(new) = Self::site(&self.roads, s.on, 0.6) else {
                return false;
            };
            if self.refusal(&self.roads, &new, false) != 0 {
                return false;
            }
            s.at = new.at;
            s.road = new.road;
            true
        });
        self.crosswalks.sites = sites;
        self.fit_stage_lights();
        self.prune_walks();
    }
    pub(super) fn remove_crosswalk(&mut self, i: usize) {
        self.crosswalks.sites.remove(i);
        self.crosswalks.version = self.crosswalks.version.wrapping_add(1);
        self.prune_walks();
        self.refresh_upkeep()
    }
    pub(super) fn crosswalk_at(&self, x: f32, y: f32) -> Option<Point> {
        self.pick_crosswalk(x, y)
            .map(|i| self.crosswalks.sites[i].on)
    }
    fn pick_crosswalk(&self, x: f32, y: f32) -> Option<usize> {
        self.crosswalks.sites.iter().position(|s| {
            let h = self.roads.lane_heading(s.road * 2, s.at);
            let (dx, dy) = (x - s.on.0, y - s.on.1);
            (dx * h.cos() + dy * h.sin()).abs() < 4.
                && (dx * h.sin() - dy * h.cos()).abs() < self.roads.road_class(s.road).kerb() + 1.
        })
    }
    pub(super) fn bulldoze_crosswalk(&mut self, x: f32, y: f32) -> bool {
        let Some(i) = self.pick_crosswalk(x, y) else {
            return false;
        };
        self.remove_crosswalk(i);
        true
    }
    pub(super) fn write_crosswalk_bulldoze(&self, x: f32, y: f32, out: &mut Vec<f32>) -> bool {
        let Some(i) = self.pick_crosswalk(x, y) else {
            return false;
        };
        self.outline(&self.crosswalks.sites[i], out);
        true
    }
    fn outline(&self, s: &Site, out: &mut Vec<f32>) {
        let k = self.roads.road_class(s.road).kerb();
        for (u, v) in [(-2., -k), (2., -k), (2., k), (-2., k), (-2., -k)] {
            let (x, y) = self.roads.lane_point(s.road * 2, s.at + u, v);
            out.extend([x, y]);
        }
    }
    pub fn crosswalk_preview(&self, x: f32, y: f32) -> Vec<f32> {
        let Some(s) = Self::site(&self.roads, (x, y), 20.) else {
            return vec![1.];
        };
        let mut out = vec![self.refusal(&self.roads, &s, true) as f32];
        self.outline(&s, &mut out);
        out
    }
    /// Price and hourly upkeep, in dollars.
    pub fn crosswalk_price(&self) -> [i32; 2] {
        [COST as i32, UPKEEP as i32]
    }
    /// `[x,y,heading,half width, car green, walk]` per stage of each crossing.
    pub fn crosswalk_snapshot(&self) -> Vec<f32> {
        self.crosswalks
            .sites
            .iter()
            .flat_map(|s| {
                let lane = 2 * s.road;
                let stages = self.stages(lane).into_iter().zip(s.lights());
                stages.flat_map(move |(stage, light)| {
                    let middle = (stage.lo + stage.hi) / 2.;
                    let (x, y) = self.roads.lane_point(lane, s.at, middle);
                    [
                        x,
                        y,
                        self.roads.lane_heading(lane, s.at),
                        (stage.hi - stage.lo) / 2.,
                        light.green() as u8 as f32,
                        light.walk() as u8 as f32,
                    ]
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests;
