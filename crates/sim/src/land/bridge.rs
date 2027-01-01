//! Bridges (ADR 0074): roads over the river. Whether a planned road may stand where it does,
//! and what its bridges cost.

use super::Land;
use crate::geometry::{Point, Shape};
use crate::road::{RoadClass, RoadNetwork};
use crate::snap::{Join, Plan};

/// Why the land refuses a road, as the page reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Refusal {
    /// It would end over the river.
    End = 1,
    /// It would bend over the river.
    Bend = 2,
    /// It would meet another road over the river.
    Junction = 3,
    /// It would leave a map that has an edge.
    OffMap = 4,
    /// It would cross an unbuildable cliff (ADR 0102).
    Cliff = 5,
    /// It would get in the way of the trains (ADR 0118).
    Railway = 6,
}

/// How much more than a main road's the bridge of a road wider than one costs.
fn share(class: RoadClass) -> f64 {
    1.0 + f64::from(class.wider_m()) / f64::from(RoadClass::Main.kerb())
}

/// Dollars per metre of bridge, on top of the road on it. The same in every era.
pub(crate) fn build_rate(class: RoadClass) -> f64 {
    if class.section().is_wide() {
        1000.0 * share(class)
    } else {
        500.0
    }
}

/// Dollars per metre of bridge per clock hour, on top of the road's own upkeep.
pub(crate) fn upkeep_rate(class: RoadClass) -> f64 {
    if class.section().is_wide() {
        2.0 * share(class)
    } else {
        1.0
    }
}

impl Land {
    /// Why the new roads of `plan` against `net` cannot stand on this land, if they cannot.
    /// Roads it follows stand already.
    pub(crate) fn refuses(&self, net: &RoadNetwork, plan: &Plan) -> Option<Refusal> {
        if self.is_flat() && self.around.is_none() && self.rail.is_empty() {
            return None;
        }
        plan.new_legs(net).find_map(|(leg, joins)| {
            let ends = [leg.a, leg.b].into_iter().zip(joins);
            for (p, join) in ends {
                match join {
                    _ if self.off_map(p) => return Some(Refusal::OffMap),
                    Join::New if self.needs_bridge(p) => return Some(Refusal::End),
                    Join::Split(_) if self.needs_bridge(p) => return Some(Refusal::Junction),
                    _ => {}
                }
            }
            if self.crosses_cliff(leg) {
                return Some(Refusal::Cliff);
            }
            let split = [leg.a, leg.b].into_iter().zip(joins).any(|(p, join)| {
                matches!(join, Join::Split(r) if self.rail.crossed_near(net.shape(r), p))
            });
            if split || self.rail.bars(leg) || self.meets_rail_on_bridge(leg) {
                return Some(Refusal::Railway);
            }
            leg.control?;
            if leg.segments().any(|(_, _, _, p)| self.off_map(p)) {
                return Some(Refusal::OffMap);
            }
            (self.bridge_m(leg) > 0.0).then_some(Refusal::Bend)
        })
    }

    /// Trains and cars meet on dry ground only.
    fn meets_rail_on_bridge(&self, leg: Shape) -> bool {
        leg.segments().any(|(_, a, _, b)| {
            (self.rail.crossings(a, b).iter())
                .any(|&(t, ..)| self.needs_bridge(crate::geometry::lerp(a, b, t)))
        })
    }

    /// Whether any new road of `plan` against `net` needs a bridge.
    pub(crate) fn bridged(&self, net: &RoadNetwork, plan: &Plan) -> bool {
        plan.new_legs(net).any(|(leg, _)| self.bridge_m(leg) > 0.0)
    }

    /// `[ax, ay, bx, by]` per bridge on a road of this shape, in its direction.
    pub(crate) fn write_bridges(&self, shape: Shape, out: &mut Vec<[Point; 2]>) {
        if self.is_flat() || shape.control.is_some() {
            return;
        }
        let at = |t: f64| crate::geometry::lerp(shape.a, shape.b, t as f32);
        let parts = self.bridges(shape.a, shape.b);
        out.extend(parts.into_iter().map(|(from, to)| [at(from), at(to)]));
    }
}
