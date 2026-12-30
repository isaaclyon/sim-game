//! Changing every road built to one class at once (ADR 0096): one command, one payment and one
//! undo step. A road that cannot take the new class keeps its own, and the preview lists it.

use super::history::MAX_RECORDS;
use super::{World, money, short_blocks};
use crate::geometry::Point;
use crate::road::{Layout, RoadClass, RoadId, RoadNetwork};
use crate::snap::{self, Plan};
use std::f32::consts::{PI, TAU};

/// What `World::refit_roads` would do. Lists of shapes are `[n, x0, y0, …]` each.
#[derive(Default)]
pub struct Refit {
    /// How many roads change, and what that costs.
    pub roads: usize,
    pub cost: i64,
    pub affordable: bool,
    /// The centreline of each.
    pub reclass: Vec<f32>,
    /// `[code, x, y]` per road that keeps its class: the code of the piece in its way as in
    /// `write_clearance`, or of a road too short, and its middle.
    pub kept: Vec<f32>,
    /// Buildings and crossings lost, as in `write_clearance`.
    pub lost: Vec<f32>,
    /// Buildings cut off by car, as in `write_class_cut_off`.
    pub cut_off: Vec<f32>,
    /// Whether undo can take it back: the history holds only so many roads.
    pub undoable: bool,
}

/// Of the roads that `new` picks, the one that meets `road` at the smallest angle.
fn sharpest(net: &RoadNetwork, road: RoadId, new: impl Fn(RoadId) -> bool) -> Option<RoadId> {
    let mut best = None;
    for lane in [2 * road, 2 * road + 1] {
        let from = net.lane_heading(lane, 0.0);
        for &other in net.out_lanes(net.lane_from[lane as usize]) {
            if other == lane || !new(other / 2) {
                continue;
            }
            let turn = net.lane_heading(other, 0.0) - from;
            let angle = ((turn + PI).rem_euclid(TAU) - PI).abs();
            if best.is_none_or(|(least, _)| angle < least) {
                best = Some((angle, other / 2));
            }
        }
    }
    best.map(|(_, r)| r)
}

/// The roads to change with the class each gets, and those left alone with the reason.
type Chosen = (Vec<(RoadId, RoadClass)>, Vec<(RoadId, f32)>);

impl World {
    /// Gives every road of class `from`, whichever way it runs, the class `to`. Refused when there is
    /// none that can take it, and when the city cannot pay for all that can.
    pub(super) fn refit_roads(&mut self, from: RoadClass, to: RoadClass) -> bool {
        let (roads, _) = self.refits(from, to);
        let cost = self.refit_cost(&roads, to);
        self.build_plans(self.refit_plans(&roads), cost, to)
    }

    /// The roads of `from` that can take `to`. Those a placed piece stands in the way of are out;
    /// then, while junctions leave some road too short, so are the ones that make it so.
    fn refits(&self, from: RoadClass, to: RoadClass) -> Chosen {
        // The road from outside stays as it is (ADR 0104).
        if from == to || from.flipped() == to || from == RoadClass::Outside {
            return Chosen::default();
        }
        let all: Vec<_> = (self.roads.active_roads())
            .filter_map(|r| match self.roads.road_class(r) {
                c if c == from => Some((r, to)),
                c if c == from.flipped() => Some((r, to.flipped())),
                _ => None,
            })
            .collect();
        let (sites, mut kept) = (self.sites(), Vec::new());
        let mut roads = all.clone();
        roads.retain(|&road| {
            let code = sites.under_widened(&self.roads, road, &all);
            kept.extend(code.map(|code| (road.0, code)));
            code.is_none()
        });
        let mut old = self.roads.clone();
        old.rebuild_adjacency();
        while !roads.is_empty() && short_blocks::could(&old, to, &roads) {
            let mut net = old.clone();
            for &(r, to) in &roads {
                net.set_class(r, to);
            }
            let short = short_blocks::short_after(&old, &mut net);
            if short.is_empty() {
                break;
            }
            // Those of the new class that are too short themselves; else, for each other short road, the
            // one it meets that asks for the most room.
            let own = |r: RoadId| short.contains(&r);
            let mut out: Vec<_> = roads.iter().map(|&(r, _)| r).filter(|&r| own(r)).collect();
            if out.is_empty() {
                let new = |r: RoadId| roads.iter().any(|&(road, _)| road == r);
                out.extend(short.iter().filter_map(|&r| sharpest(&net, r, new)));
            }
            if out.is_empty() {
                // Nothing to leave out would help.
                out.extend(roads.iter().map(|&(r, _)| r));
            }
            roads.retain(|&(r, _)| {
                let stays = !out.contains(&r);
                if !stays {
                    kept.push((r, super::sites::SHORT));
                }
                stays
            });
        }
        kept.sort_by_key(|k| k.0);
        (roads, kept)
    }

    /// How many roads are built to `class`, whichever way they run.
    pub fn roads_of(&self, class: RoadClass) -> usize {
        let of = |&r: &RoadId| [class, class.flipped()].contains(&self.roads.road_class(r));
        self.roads.active_roads().filter(of).count()
    }

    fn refit_plans(&self, roads: &[(RoadId, RoadClass)]) -> Vec<Plan> {
        let plan = |&(r, to): &(RoadId, RoadClass)| snap::reclass_plan(&self.roads, r, to);
        roads.iter().filter_map(plan).collect()
    }

    fn refit_cost(&self, roads: &[(RoadId, RoadClass)], class: RoadClass) -> i64 {
        (self.refit_plans(roads).iter())
            .map(|p| money::plan_cost(&self.roads, &self.land, p, class, self.era))
            .sum()
    }

    /// What `RefitRoads` would do with every road of `from`, for a layout the city may not have
    /// yet. None for a layout that is no road. Changes nothing.
    pub fn refit_preview(&self, from: RoadClass, layout: &Layout) -> Option<Refit> {
        if self.design_fault(layout).is_some() {
            return None;
        }
        let number = self.design_number(layout);
        let number = number.unwrap_or(self.designs().count() as u16);
        let to = RoadClass::Custom(layout.clone().tidied().design(number));
        let (roads, kept) = self.refits(from, to);
        let plans = self.refit_plans(&roads);
        let cost = self.refit_cost(&roads, to);
        let mut out = Refit {
            roads: roads.len(),
            cost,
            affordable: self.can_afford(cost),
            undoable: 2 * roads.len() <= MAX_RECORDS,
            ..Refit::default()
        };
        for &(road, _) in &roads {
            let at = out.reclass.len();
            out.reclass.push(0.0);
            self.write_centreline(road, &mut out.reclass);
            out.reclass[at] = ((out.reclass.len() - at - 1) / 2) as f32;
        }
        for (road, code) in kept {
            let lane = 2 * road;
            let middle = self.roads.lane_len[lane as usize] / 2.0;
            let (x, y) = self.roads.lane_point(lane, middle, 0.0);
            out.kept.extend([code, x, y]);
        }
        let ground = self.ground_for(&plans, to);
        self.write_losses(|ring: &[Point]| ground.hits(ring), |_| false, &mut out.lost);
        for p in self.preview_recut(&plans, to).1 {
            super::crosswalk::write_loss(&mut out.lost, p);
        }
        if to.closes_lanes() {
            let mut net = self.roads.clone();
            for &(r, to) in &roads {
                net.set_class(r, to);
            }
            self.write_cut_off(net, &mut out.cut_off);
        }
        Some(out)
    }
}
