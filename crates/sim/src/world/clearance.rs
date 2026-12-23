//! What has to go for a wider road (ADR 0079). Work on sampled road geometry, not frontage
//! IDs: the other side of a corner, a dead end and the inside of a bend all matter.
use super::World;
use crate::block::{Rect, intersects};
use crate::frontage::{kerb, street_band};
use crate::geometry::{Point, Shape};
use crate::poly::{self, Ring};
use crate::road::RoadClass;
use crate::snap::Plan;
use crate::zone::{ZONE_CELL, Zone};

#[derive(Default)]
pub(super) struct Clearance(Vec<(Rect, Ring)>);

impl Clearance {
    pub(super) fn add(&mut self, shape: Shape, from: RoadClass, to: RoadClass) {
        if kerb(to) > kerb(from) {
            for (_, a, _, b) in shape.segments() {
                let ring = street_band(a, b, kerb(to));
                self.0.push((poly::bounds(&ring), ring));
            }
        }
    }

    pub(super) fn hits(&self, points: &[Point]) -> bool {
        let rect = points
            .iter()
            .fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, &(x, y)| {
                [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)]
            });
        self.0.iter().any(|(b, band)| {
            intersects(*b, rect)
                && !poly::intersect(
                    &[poly::ring(points.iter().copied())],
                    std::slice::from_ref(band),
                )
                .is_empty()
        })
    }

    /// Stops follow their kerb. Service sites stay put. Negative values name the blocker.
    pub(super) fn blocked(&self, w: &World) -> Option<i8> {
        if self.0.is_empty() {
            return None;
        }
        if w.power
            .active_plants()
            .any(|p| self.hits(&w.power.footprint(p).ring()))
        {
            Some(-1)
        } else if w
            .water
            .active_pieces()
            .any(|p| self.hits(&w.water.footprint(p).ring()))
        {
            Some(-2)
        } else if w
            .fire
            .active_stations()
            .any(|p| self.hits(&w.fire.footprint(p).ring()))
        {
            Some(-3)
        } else if w
            .schools
            .active_schools()
            .any(|p| self.hits(&w.schools.footprint(p).ring()))
        {
            Some(-4)
        } else if w
            .parks
            .ids()
            .any(|p| self.hits(&w.parks.footprint(p).ring()))
        {
            Some(-5)
        } else {
            None
        }
    }

    pub(super) fn clear(&self, w: &mut World) {
        if !self.0.is_empty() {
            w.clear_buildings(|ring| self.hits(ring));
        }
    }
}

impl World {
    pub fn visible_zones(&self) -> Vec<u8> {
        crate::lot::clearance::visible(&self.roads, &self.zones)
    }

    /// The zone of each active lot, in the order of `write_lot_outlines`: what its land is
    /// painted, whatever stands on it (ADR 0083).
    pub fn lot_zones(&self) -> Vec<u8> {
        (self.lots.active_lots())
            .map(|l| self.lots.zone(l, &self.zones) as u8)
            .collect()
    }

    /// `visible_zones` for drawing under the lots, which are drawn by their outlines: without
    /// the cells of zoned lots that border unzoned ground, where they would stick out.
    pub fn loose_zones(&self) -> Vec<u8> {
        let mut cells = self.visible_zones();
        for l in self.lots.active_lots() {
            if self.lots.zone(l, &self.zones) != Zone::None {
                for &c in self.lots.cells(l) {
                    let (x, y) = self.zones.centre(c);
                    let around = [
                        x - 1.1 * ZONE_CELL,
                        y - 1.1 * ZONE_CELL,
                        x + 1.1 * ZONE_CELL,
                        y + 1.1 * ZONE_CELL,
                    ];
                    if (self.zones.cells_in(around)).any(|n| self.zones.zone(n) == Zone::None) {
                        cells[c as usize] = 0;
                    }
                }
            }
        }
        cells
    }

    pub(super) fn widening(&self, plan: &Plan) -> Clearance {
        let mut width = Clearance::default();
        for &(r, to) in &plan.reclass {
            width.add(self.roads.shape(r), self.roads.road_class(r), to);
        }
        width
    }

    /// Two coordinates for a click; otherwise a guided draft request. Negative refusal, or
    /// building count and `[n,x,y,...]` per footprint. Empty for no change on the ground.
    pub fn write_clearance(&self, raw: &[f32], class: RoadClass, out: &mut Vec<f32>) {
        out.clear();
        if !self.allows_road(class) {
            return;
        }
        let plan = if let &[x, y] = raw {
            self.class_plan(x, y, class)
        } else {
            let (a, b, control) = match self.draft(raw).points[..] {
                [a, b] => (a, b, None),
                [a, c, b] => (a, b, Some(c)),
                _ => return,
            };
            self.plan_road(Shape { a, b, control }, class).ok()
        };
        let Some(plan) = plan else {
            return;
        };
        if plan.reclass.is_empty() {
            return;
        }
        let width = self.widening(&plan);
        if let Some(reason) = width.blocked(self) {
            out.push(reason as f32);
            return;
        }
        let recut = self.preview_recut(&plan, class);
        if !width.0.is_empty() || recut.is_some() {
            self.write_losses(|ring| width.hits(ring), recut.as_ref(), out);
        }
    }

    pub(super) fn write_losses(
        &self,
        hits: impl Fn(&[Point]) -> bool,
        recut: Option<&crate::lot::Lots>,
        out: &mut Vec<f32>,
    ) {
        for b in self.buildings.active_buildings() {
            let lot = self.buildings.lot[b as usize];
            if lot == crate::building::NO_LOT {
                continue;
            }
            let ring = self.buildings.footprint(b);
            if hits(ring) || recut.is_some_and(|lots| !lots.active[lot as usize]) {
                if out.is_empty() {
                    out.push(0.);
                }
                out[0] += 1.;
                out.push(ring.len() as f32);
                out.extend(ring.iter().flat_map(|&(x, y)| [x, y]));
            }
        }
    }
}
