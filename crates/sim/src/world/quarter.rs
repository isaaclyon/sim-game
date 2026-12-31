//! Laying out a quarter in the city (ADR 0108): the plan of `crate::quarter`, kept off all that
//! stands, priced, and built as one edit.

use std::collections::BTreeSet;

use super::{World, money, short_blocks};
use crate::block::{self, Rect, intersects};
use crate::frontage::kerb;
use crate::geometry::{Point, Shape};
use crate::poly::{self, Ring};
use crate::quarter::{self, QuarterKind, QuarterPlan, QuarterRefusal, Site};
use crate::road::RoadClass;
use crate::snap::{self, Plan};
use crate::world::sites::Ground;

/// Room between a new kerb and a wall, metres.
const WALL: f32 = 1.0;
/// Times a plan is made again round something it would have taken.
const TRIES: usize = 4;

/// What `Command::LayOut` would build, for the page: changes nothing.
#[derive(Clone, Debug, Default)]
pub struct QuarterDraft {
    /// Why there is no plan, if there is none.
    pub refusal: Option<QuarterRefusal>,
    pub cost: i64,
    pub affordable: bool,
    /// Metres of new street.
    pub length: f32,
    /// `[class, n, x0, y0, …]` per new road.
    pub roads: Vec<f32>,
    /// `[x0, y0, x1, y1, zone]` per run of cells that would be zoned.
    pub zones: Vec<f32>,
    /// The ground each zone takes, square metres.
    pub ground: Vec<(u8, f32)>,
}

impl World {
    /// The plan of a quarter and its price.
    fn plan_quarter(
        &self,
        kind: QuarterKind,
        outline: &[Point],
        seed: u32,
    ) -> Result<(QuarterPlan, i64), QuarterRefusal> {
        let mut roads = std::borrow::Cow::Borrowed(&self.roads);
        if self.blocks_version != Some(self.roads.version) {
            roads.to_mut().rebuild_adjacency();
        }
        let sites = self.sites();
        let walls: Vec<(Rect, Ring)> = (self.buildings.active_buildings())
            .filter(|&b| self.buildings.lot[b as usize] != crate::building::NO_LOT)
            .map(|b| {
                let ring = poly::ring(self.buildings.footprint(b).iter().copied());
                (poly::bounds(&ring), ring)
            })
            .collect();
        let crossings: Vec<Point> = self.crosswalks.points().collect();
        let clear = |shape: Shape, class: RoadClass| {
            let half = kerb(class) + WALL;
            let rect = block::shape_rect(shape);
            let near = [
                rect[0] - half,
                rect[1] - half,
                rect[2] + half,
                rect[3] + half,
            ];
            let mut ground = Ground::default();
            ground.road(shape, class);
            let strips: Vec<Ring> = strips(shape, half);
            sites.under(&ground).is_empty()
                && !(walls.iter())
                    .filter(|(r, _)| intersects(*r, near))
                    .any(|(_, w)| !poly::intersect(&strips, std::slice::from_ref(w)).is_empty())
                && !crossings.iter().any(|&p| {
                    [shape.a, shape.b]
                        .iter()
                        .any(|&e| crate::geometry::dist(e, p) < 24.0)
                })
        };
        let taken = |p: Point| sites.cover(p);
        let mut fronts: Vec<Point> = (self.buildings.active_buildings())
            .filter_map(|b| self.buildings.middle(self.buildings.lot[b as usize]))
            .collect();
        fronts.extend(sites.centres());
        fronts.extend(self.fire.ruin_lot.iter().map(|&l| self.lots.front(l)));
        let mut site = Site {
            net: &roads,
            land: &self.land,
            zones: &self.zones,
            era: self.era,
            clear: &clear,
            taken: &taken,
            fronts: &fronts,
            whole: &[],
            narrow: false,
        };
        let mut whole: Vec<Point> = Vec::new();
        for _ in 0..TRIES {
            let plan = quarter::plan(
                &Site {
                    whole: &whole,
                    ..site
                },
                kind,
                outline,
                seed,
            )?;
            let mut net = roads.clone().into_owned();
            let mut cost = 0;
            for (p, class) in &plan.roads {
                cost += money::plan_cost(&net, &self.land, p, *class, self.era);
                snap::apply(&mut net, p, *class, |_, _| {});
            }
            if !site.narrow
                && plan.roads.iter().any(|r| r.1.is_broad())
                && !short_blocks::after(&roads, &mut net.clone()).is_empty()
            {
                site.narrow = true;
                continue;
            }
            let lost = self.lost_to(&plan);
            if lost.is_empty() {
                return Ok((plan, cost));
            }
            whole.extend(lost);
        }
        Err(QuarterRefusal::Room)
    }

    /// Where buildings stand and crosswalks lie that a plan would take after all.
    fn lost_to(&self, plan: &QuarterPlan) -> Vec<Point> {
        let plans: Vec<(&Plan, RoadClass)> = plan.roads.iter().map(|(p, c)| (p, *c)).collect();
        let (lots, crosswalks): (Option<BTreeSet<_>>, _) = self.preview_recut_of(&plans);
        (lots.into_iter().flatten())
            .filter_map(|l| self.buildings.middle(l))
            .chain(crosswalks)
            .collect()
    }

    /// `Command::LayOut`: all or nothing.
    pub(super) fn lay_out(&mut self, kind: QuarterKind, outline: &[Point], seed: u32) -> bool {
        self.refresh_blocks();
        let Ok((plan, cost)) = self.plan_quarter(kind, outline, seed) else {
            return false;
        };
        if !self.can_afford(cost) {
            return false;
        }
        if !plan.roads.is_empty() {
            self.add_plans(plan.roads, cost, false);
        }
        let mut changed: Vec<u32> = (plan.zones.iter())
            .flat_map(|(zone, cells)| self.zones.set(cells, *zone))
            .collect();
        changed.sort_unstable();
        let rect = (changed.iter()).fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |r, &c| {
            let (x, y) = self.zones.centre(c);
            block::union(r, [x, y, x, y])
        });
        if !changed.is_empty() {
            self.after_zoning(rect, &changed);
        }
        true
    }

    /// What `lay_out` would do. Changes nothing.
    pub fn quarter_draft(&self, kind: QuarterKind, outline: &[Point], seed: u32) -> QuarterDraft {
        let (plan, cost) = match self.plan_quarter(kind, outline, seed) {
            Ok(planned) => planned,
            Err(why) => {
                return QuarterDraft {
                    refusal: Some(why),
                    ..QuarterDraft::default()
                };
            }
        };
        let mut out = QuarterDraft {
            cost,
            affordable: self.can_afford(cost),
            ..QuarterDraft::default()
        };
        let mut net = self.roads.clone();
        for (p, class) in &plan.roads {
            for (leg, _) in p.new_legs(&net) {
                let line: Vec<Point> = std::iter::once(leg.a)
                    .chain(leg.segments().map(|(_, _, _, q)| q))
                    .collect();
                out.length += leg.lengths().last().copied().unwrap_or(0.0);
                out.roads
                    .extend([f32::from(class.code() as u16), line.len() as f32]);
                out.roads.extend(line.iter().flat_map(|&(x, y)| [x, y]));
            }
            snap::apply(&mut net, p, *class, |_, _| {});
        }
        for (zone, cells) in &plan.zones {
            let runs = self.zones.runs(cells);
            for r in runs.as_chunks::<5>().0 {
                out.zones
                    .extend([r[0], r[1], r[2], r[3], *zone as u8 as f32]);
            }
            let area = cells.len() as f32 * crate::zone::ZONE_CELL * crate::zone::ZONE_CELL;
            out.ground.push((*zone as u8, area));
        }
        out
    }
}

/// The ground within `half` metres of a road's middle, a rectangle per straight piece.
fn strips(shape: Shape, half: f32) -> Vec<Ring> {
    (shape.segments())
        .filter_map(|(_, a, _, b)| {
            let (x, y) = (b.0 - a.0, b.1 - a.1);
            let len = x.hypot(y);
            (len > 0.0).then(|| {
                let (u, v) = (
                    (x / len * half, y / len * half),
                    (-y / len * half, x / len * half),
                );
                poly::ring([
                    (a.0 - u.0 - v.0, a.1 - u.1 - v.1),
                    (b.0 + u.0 - v.0, b.1 + u.1 - v.1),
                    (b.0 + u.0 + v.0, b.1 + u.1 + v.1),
                    (a.0 - u.0 + v.0, a.1 - u.1 + v.1),
                ])
            })
        })
        .collect()
}
