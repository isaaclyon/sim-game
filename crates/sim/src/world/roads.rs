//! Road editing: building, splitting and bulldozing roads.

use super::{Command, World, money};
use crate::block::{self, Rect};
use crate::geometry::{Point, Shape};
use crate::guide;
use crate::land::Refusal;
use crate::lot::LotId;
use crate::road::{NodeId, RoadClass, RoadId};
use crate::snap;
use crate::zone::{ZONE_CELL, Zone};
use std::borrow::Cow;
use std::collections::BTreeSet;

impl World {
    /// Guides raw `[x, y, snap]` points (ADR 0038). One trailing float is the snap reach in
    /// metres (`guide::draft_within`); without it the default reaches apply. Two trailing
    /// floats are ignored.
    pub(crate) fn draft(&self, raw: &[f32]) -> guide::Draft {
        let (records, rest) = raw.as_chunks::<3>();
        let points: Vec<_> = records.iter().map(|p| (p[0], p[1], p[2] as u8)).collect();
        let reach = match rest {
            &[reach] => reach,
            _ => 0.0,
        };
        // Where ground is zoned the old lines are no longer seen, so nothing should catch on them.
        let past = |(x, y): Point| {
            let near = ZONE_CELL / 2.0;
            let bare = (self
                .zones
                .cells_in([x - near, y - near, x + near, y + near]))
            .all(|c| self.zones.zone(c) == Zone::None);
            bare.then_some(&self.land.past)
        };
        guide::draft_over(&self.roads, past, &points, reach)
    }

    /// The command that builds the road through guided raw points: two for a straight road,
    /// three for a curve (start, control, end). None for any other count. A continuous
    /// curve's draft (`guide::CONTINUE` on its start) gives a `chain` piece (ADR 0051).
    pub fn draft_command(&self, raw: &[f32], class: RoadClass) -> Option<Command> {
        let chain = raw
            .get(2)
            .is_some_and(|&snap| snap as u8 & guide::CONTINUE != 0);
        match self.draft(raw).points[..] {
            [(ax, ay), (bx, by)] => Some(Command::BuildRoad {
                ax,
                ay,
                bx,
                by,
                class,
            }),
            [(ax, ay), (cx, cy), (bx, by)] => Some(Command::BuildCurve {
                ax,
                ay,
                cx,
                cy,
                bx,
                by,
                class,
                chain,
            }),
            _ => None,
        }
    }

    /// Builds a road of `class` along `snap::plan`: joining nodes near its ends, splitting
    /// the roads it crosses or ends beside so they meet at a junction, and giving the roads it
    /// follows its class (ADR 0048). Refused when the city cannot afford it (ADR 0036).
    pub(super) fn build_road(&mut self, shape: Shape, class: RoadClass) -> bool {
        match self.plan_road(shape, class) {
            Ok(plan) => self.build_plan(plan, class),
            Err(_) => false,
        }
    }

    /// The plan building `shape` as `class` would build, or why the land refuses it (ADR 0074);
    /// None for a road refused whatever the land.
    pub(super) fn plan_road(
        &self,
        shape: Shape,
        class: RoadClass,
    ) -> Result<snap::Plan, Option<Refusal>> {
        let plan = snap::plan(&self.roads, shape, Some(class)).ok_or(None)?;
        match self.land.refuses(&self.roads, &plan) {
            Some(why) => Err(Some(why)),
            None => Ok(plan),
        }
    }

    /// Gives the road nearest `(x, y)` in bulldoze reach `class`, in place (ADR 0050). Plans
    /// it as drawing over that whole road would, so cost, lanes, junctions and joins follow
    /// ADR 0048. Refused off roads, for a road already of `class`, or when unaffordable.
    pub(super) fn set_road_class(&mut self, x: f32, y: f32, class: RoadClass) -> bool {
        match self.class_plan(x, y, class) {
            Some(plan) => self.build_plan(plan, class),
            None => false,
        }
    }

    /// The plan `set_road_class` would build, or None if it would change nothing or the era
    /// has not unlocked `class` (ADR 0059).
    pub(super) fn class_plan(&self, x: f32, y: f32, class: RoadClass) -> Option<snap::Plan> {
        if !self.allows_road(class) {
            return None;
        }
        let road = snap::bulldoze_target(&self.roads, x, y)?;
        snap::reclass_plan(&self.roads, road, class)
    }

    /// The class the road `SetRoadClass` at this point would change has now, or None if it
    /// would change nothing.
    pub fn class_from(&self, x: f32, y: f32, class: RoadClass) -> Option<RoadClass> {
        let plan = self.class_plan(x, y, class)?;
        Some(self.roads.road_class(plan.reclass[0].0))
    }

    /// Charges for and builds a plan of `class`; refused when the city cannot afford it.
    fn build_plan(&mut self, plan: snap::Plan, class: RoadClass) -> bool {
        let cost = money::plan_cost(&self.roads, &self.land, &plan, class, self.era);
        self.build_plans(vec![plan], cost, class)
    }

    /// Charges `cost` for `plans` of `class` and builds them in order, all or nothing; each
    /// was planned against the network with the ones before it built. Refused when empty or
    /// unaffordable.
    pub(super) fn build_plans(
        &mut self,
        plans: Vec<snap::Plan>,
        cost: i64,
        class: RoadClass,
    ) -> bool {
        if plans.is_empty() || !self.can_afford(cost) {
            return false;
        }
        // Grids always add. A class-only edit moves kerbs, not parcel boundaries.
        let only_class = (plans.iter()).all(|p| p.new_legs(&self.roads).next().is_none());
        if plans.len() == 1 && !self.in_the_way(&plans[0], class).is_empty() {
            return false;
        }
        self.ground_for(&plans, class).clear(self, only_class);
        let plans = plans.into_iter().map(|p| (p, class)).collect();
        self.add_plans(plans, cost, only_class);
        true
    }

    /// Charges `cost` and builds `plans`, at least one, on ground cleared for them.
    pub(super) fn add_plans(
        &mut self,
        plans: Vec<(snap::Plan, RoadClass)>,
        cost: i64,
        only_class: bool,
    ) {
        self.treasury.balance -= cost;
        let before = self.take_blocks();
        // What developers build unasked joins no road of the player's, or undo would not know it.
        let existing = if self.growth.autopilot.building {
            (0..self.roads.node_count() as NodeId).collect()
        } else {
            self.roads.two_road_nodes()
        };
        let mut split = Vec::new();
        let mut rect: Option<Rect> = None;
        for (plan, class) in plans {
            let r = self.add_plan(plan, class, &mut split);
            rect = Some(rect.map_or(r, |q| block::union(q, r)));
        }
        let rect = rect.expect("at least one plan");
        split.extend(self.join_straight_roads(&existing));
        self.sync_roads();
        self.remove_cars_using(&split);
        if only_class {
            self.refit_lots();
        } else {
            self.recut_edited(&before, rect);
        }
    }

    pub(super) fn refit_lots(&mut self) {
        if self.lots.fit(&self.roads) {
            self.lots.version = self.lots.version.wrapping_add(1);
        }
    }

    /// Occupied lots and crosswalks lost on building `plans` in order. No lot recut on a class change.
    pub(super) fn preview_recut(
        &self,
        plans: &[snap::Plan],
        class: RoadClass,
    ) -> (Option<BTreeSet<LotId>>, Vec<Point>) {
        let plans: Vec<_> = plans.iter().map(|p| (p, class)).collect();
        self.preview_recut_of(&plans)
    }

    /// The same for plans that each have a class.
    pub(super) fn preview_recut_of(
        &self,
        plans: &[(&snap::Plan, RoadClass)],
    ) -> (Option<BTreeSet<LotId>>, Vec<Point>) {
        let adds = |p: &snap::Plan| p.new_legs(&self.roads).next().is_some();
        let cut = !self.lots.is_empty() && plans.iter().any(|p| adds(p.0));
        if plans.is_empty() || (!cut && !self.has_crosswalks()) {
            return (None, Vec::new());
        }
        let mut roads = self.roads.clone();
        let mut rect = area(plans[0].0);
        for &(plan, class) in plans {
            snap::apply(&mut roads, plan, class, |_, _| {});
            for &(r, to) in &plan.reclass {
                roads.set_class(r, to);
            }
            rect = block::union(rect, area(plan));
        }
        let lost = cut.then(|| self.recut_on(&mut roads, rect));
        roads.rebuild_adjacency();
        (lost, self.crosswalk_losses(&roads))
    }

    /// Occupied lots lost when `delete_road` takes `road`.
    pub(super) fn losses_without(&self, road: RoadId) -> BTreeSet<LotId> {
        let mut roads = self.roads.clone();
        roads.remove_road(road);
        let rect = block::shape_rect(self.roads.shape(road));
        self.recut_on(&mut roads, rect)
    }

    /// As on build, join newly straight roads. Only a join needs a copy of the lots.
    fn recut_on(&self, roads: &mut crate::road::RoadNetwork, rect: Rect) -> BTreeSet<LotId> {
        let mut lots = Cow::Borrowed(&self.lots);
        let existing = self.roads.two_road_nodes();
        for n in roads.two_road_nodes() {
            if existing.binary_search(&n).is_ok() {
                continue;
            }
            if let Some(j) = roads.join_straight(n) {
                lots.to_mut().remap(j.removed, j.kept);
            }
        }
        roads.rebuild_adjacency();
        self.losses_in(&lots, roads, rect)
    }

    /// Adds a plan's roads, pushing the ones it splits onto `split`. Returns the area it
    /// changed. The caller syncs the network and removes affected cars.
    fn add_plan(&mut self, plan: snap::Plan, class: RoadClass, split: &mut Vec<RoadId>) -> Rect {
        let junctions = &mut self.junctions;
        snap::apply(&mut self.roads, &plan, class, |road, rest| {
            junctions.remap_split(road, rest);
            split.push(road);
        });
        let rect = area(&plan);
        // Lanes and shapes stay, so cars on these roads keep their routes, unless a one-way
        // street closes one to them (`leave_closed_lanes`).
        for (road, class) in plan.reclass {
            self.roads.set_class(road, class);
        }
        rect
    }

    /// Brings everything derived from the roads up to date with them.
    pub(super) fn sync_roads(&mut self) {
        if self.junctions.is_stale(&self.roads) {
            self.refresh_calm();
        }
        self.roads.rebuild_adjacency();
        self.traffic.ensure_lanes(self.roads.lane_count());
        // Tracks are only lost with a change to the roads, so an ordinary tick looks for none.
        if self.junctions.is_stale(&self.roads) {
            self.traffic
                .merge_lost_tracks(&self.roads, &mut self.agents);
        }
        if self.junctions.sync(&self.roads) {
            self.leave_closed_lanes();
            self.find_doors();
            self.settle_turns();
            self.traffic.wake_all();
        }
    }

    /// Only after crosswalks have been refitted and stops have found their new lanes can
    /// parking tell which kerbs still have room. Never evict a car halfway through an edit.
    pub(super) fn sync_roadside(&mut self) {
        self.ensure_transit();
        self.sync_parking_curbs();
    }

    pub(super) fn delete_road(&mut self, x: f32, y: f32) -> bool {
        let Some(road) = snap::bulldoze_target(&self.roads, x, y) else {
            return false;
        };
        let before = self.take_blocks();
        let existing = self.roads.two_road_nodes();
        self.roads.remove_road(road);
        let mut changed = self.join_straight_roads(&existing);
        changed.push(road);
        self.remove_cars_using(&changed);
        self.sync_roads();
        self.recut_edited(&before, block::shape_rect(self.roads.shape(road)));
        true
    }

    /// Join newly formed straight pairs (0040). Keep old nodes even once both roads
    /// have the same width: merging changes the parcel cut (0079). Their lots
    /// move to the kept road. Returns the roads changed, whose cars the caller removes.
    pub(super) fn join_straight_roads(&mut self, existing: &[NodeId]) -> Vec<RoadId> {
        let mut changed = Vec::new();
        for n in self.roads.two_road_nodes() {
            if existing.binary_search(&n).is_ok() {
                continue;
            }
            let Some(j) = self.roads.join_straight(n) else {
                continue;
            };
            self.junctions.remap_lanes(&j.lanes);
            self.lots.remap(j.removed, j.kept);
            changed.extend([j.kept, j.removed]);
        }
        changed
    }
}

fn area(plan: &snap::Plan) -> Rect {
    plan.legs
        .iter()
        .copied()
        .map(block::shape_rect)
        .reduce(block::union)
        .expect("road plan has legs")
}
