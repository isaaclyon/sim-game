//! Laying out a quarter in the city (ADR 0108): the plan of `crate::quarter`, kept off all that
//! stands, priced, and built as one edit.

use std::cell::RefCell;
use std::collections::BTreeSet;

use super::{BUS_STOP_STRIDE, World, money, short_blocks};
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
const TRIES: usize = 6;
/// How far a new street keeps from a building whose lot a plan would have cut otherwise, metres.
const ROOM: f32 = 48.0;

/// Something a plan would have taken.
struct Spared {
    at: Point,
    rect: Rect,
    lot: Vec<Ring>,
    /// How far from it new streets stay, metres; 0 = only off its lot.
    room: f32,
}

impl Spared {
    fn hit(&self, shape: Shape, near: Rect, strips: &[Ring]) -> bool {
        intersects(self.rect, near) && !poly::intersect(strips, &self.lot).is_empty()
            || self.room > 0.0
                && crate::geometry::dist(shape.point(shape.nearest(self.at)), self.at) < self.room
    }
}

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
    /// Why it cannot be a growth area (ADR 0119), if it cannot.
    pub growth: Option<QuarterRefusal>,
}

impl World {
    /// The plan of a quarter and its price.
    pub(super) fn plan_quarter(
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
        let mut walls: Vec<(Rect, Ring)> = (self.buildings.active_buildings())
            .filter(|&b| self.buildings.lot[b as usize] != crate::building::NO_LOT)
            .map(|b| {
                let ring = poly::ring(self.buildings.footprint(b).iter().copied());
                (poly::bounds(&ring), ring)
            })
            .collect();
        walls.extend(self.farms.protected().map(|q| {
            let r = poly::ring(q);
            (poly::bounds(&r), r)
        }));
        let crossings: Vec<Point> = self.crosswalks.points().collect();
        // What earlier plans would have taken: new streets keep off it.
        let spared: RefCell<Vec<Spared>> = RefCell::default();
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
                && !(spared.borrow().iter()).any(|s| s.hit(shape, near, &strips))
                && !(walls.iter())
                    .filter(|(r, _)| intersects(*r, near))
                    .any(|(_, w)| !poly::intersect(&strips, std::slice::from_ref(w)).is_empty())
                && !crossings.iter().any(|&p| {
                    [shape.a, shape.b]
                        .iter()
                        .any(|&e| crate::geometry::dist(e, p) < 24.0)
                })
        };
        let taken =
            |p: Point| sites.cover(p) || self.farms.protected().any(|q| poly::contains(&q, p));
        let mut fronts: Vec<Point> = (self.buildings.active_buildings())
            .filter_map(|b| self.buildings.middle(self.buildings.lot[b as usize]))
            .collect();
        fronts.extend(sites.centres());
        fronts.extend(self.fire.ruin_lot.iter().map(|&l| self.lots.front(l)));
        let mut data = Vec::new();
        self.write_bus_stops(&mut data);
        let stops: Vec<Point> = (data.as_chunks::<BUS_STOP_STRIDE>().0.iter())
            .map(|s| (s[0], s[1]))
            .collect();
        let mut site = Site {
            net: &roads,
            land: &self.land,
            zones: &self.zones,
            era: self.era,
            clear: &clear,
            taken: &taken,
            fronts: &fronts,
            stops: &stops,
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
            let mut spared = spared.borrow_mut();
            for new in lost {
                // Off its lot first, then well off it, and at last its block is left as it is.
                match spared.iter_mut().find(|s| s.at == new.at) {
                    None => spared.push(new),
                    Some(old) if old.room < ROOM => old.room = ROOM,
                    Some(old) => whole.push(old.at),
                }
            }
        }
        Err(QuarterRefusal::Room)
    }

    /// Lots with buildings and crosswalks that a plan would take after all.
    fn lost_to(&self, plan: &QuarterPlan) -> Vec<Spared> {
        let plans: Vec<(&Plan, RoadClass)> = plan.roads.iter().map(|(p, c)| (p, *c)).collect();
        let (lots, crosswalks): (Option<BTreeSet<_>>, _) = self.preview_recut_of(&plans);
        let lots = (lots.into_iter().flatten()).filter_map(|l| {
            let lot = poly::ring(self.lots.parcel(l).iter().copied());
            Some(Spared {
                at: self.buildings.middle(l)?,
                rect: poly::bounds(&lot),
                lot: vec![lot],
                room: 0.0,
            })
        });
        let crosswalks = crosswalks.into_iter().map(|at| Spared {
            at,
            rect: [at.0, at.1, at.0, at.1],
            lot: Vec::new(),
            room: 30.0,
        });
        lots.chain(crosswalks).collect()
    }

    /// Whether a plan would take a building or a crosswalk.
    pub(super) fn takes_anything(&self, plan: &QuarterPlan) -> bool {
        !self.lost_to(plan).is_empty()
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
            growth: self.growth_refusal(kind, outline, seed),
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
