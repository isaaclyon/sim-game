//! What has to go for a wider road (ADR 0079). Work on sampled road geometry, not frontage
//! IDs: the other side of a corner, a dead end and the inside of a bend all matter.
use super::World;
use crate::block::{Rect, intersects};
use crate::building::Buildings;
use crate::frontage::kerb;
use crate::geometry::{Point, Shape};
use crate::lot::LotId;
use crate::lot::clearance::{Streets, drawn_bands};
use crate::poly::{self, Ring};
use crate::road::{RoadClass, RoadNetwork};
use crate::snap::Plan;
use crate::zone::{ZONE_CELL, Zone};

#[derive(Default)]
pub(super) struct Clearance(Vec<(Rect, Ring)>);

impl Clearance {
    pub(super) fn add(
        &mut self,
        roads: &RoadNetwork,
        shape: Shape,
        from: RoadClass,
        to: RoadClass,
    ) {
        if kerb(to) > kerb(from) {
            self.0.extend(drawn_bands(roads, shape, kerb(to)));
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

    pub(super) fn clear(&self, w: &mut World, only_class: bool) {
        if self.0.is_empty() {
            return;
        }
        if !only_class {
            w.clear_for_recut(|ring| self.hits(ring));
        } else {
            w.clear_buildings(|ring| self.hits(ring));
        }
    }
}

impl Buildings {
    /// The middle of a lot's building, if it has one and no road lies on it.
    pub(crate) fn clear_of(&self, roads: &RoadNetwork) -> impl Fn(LotId) -> Option<Point> {
        let streets = Streets::drawn(roads);
        move |lot| {
            let ring = self.footprint(self.on_lot(lot)?);
            self.middle(lot).filter(|_| !streets.on(ring))
        }
    }

    pub(super) fn middle(&self, lot: LotId) -> Option<Point> {
        let ring = self.footprint(self.on_lot(lot)?);
        let n = ring.len() as f32;
        Some((
            ring.iter().map(|p| p.0).sum::<f32>() / n,
            ring.iter().map(|p| p.1).sum::<f32>() / n,
        ))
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
            width.add(
                &self.roads,
                self.roads.shape(r),
                self.roads.road_class(r),
                to,
            );
        }
        width
    }

    /// Two coordinates for a click; otherwise a guided draft request. The code of
    /// a placed piece in the way (negative; `sites`), or the count of buildings and crossings lost to
    /// the road; then `[n,x,y,...]` per footprint. Empty for no change on the ground.
    /// Crosswalks use a one-point footprint (ADR 0088).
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
        self.in_the_way(&plan, class).write(out);
        if !out.is_empty() {
            return;
        }
        let width = self.widening(&plan);
        let (recut, crosswalks) = self.preview_recut(std::slice::from_ref(&plan), class);
        if !width.0.is_empty() || recut.is_some() {
            self.write_losses(
                |ring| width.hits(ring),
                |l| recut.as_ref().is_some_and(|lost| lost.contains(&l)),
                out,
            );
        }
        for p in crosswalks {
            super::crosswalk::write_loss(out, p);
        }
    }

    pub(super) fn write_losses(
        &self,
        hits: impl Fn(&[Point]) -> bool,
        lost: impl Fn(LotId) -> bool,
        out: &mut Vec<f32>,
    ) {
        for b in self.buildings.active_buildings() {
            let lot = self.buildings.lot[b as usize];
            if lot == crate::building::NO_LOT {
                continue;
            }
            let ring = self.buildings.footprint(b);
            if hits(ring) || lost(lot) {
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
