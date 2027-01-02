//! Roads keep off placed pieces (ADR 0085). A road may touch a piece's site, not overlap it:
//! pieces stand right beside their roads, so the test uses the strip as drawn, sidewalks
//! included, with no margin round it.
use super::World;
use crate::frontage::{kerb, taken};
use crate::geometry::{Point, Shape, dist};
use crate::poly::{self, Ring};
use crate::power::Footprint;
use crate::road::{NodeId, RoadClass, RoadId, RoadNetwork};
use crate::snap::{Join, Plan};

/// Overlap that still counts as touching, metres: rounding may cost a road run exactly along a
/// site this much.
const TOUCH: f32 = 0.05;
/// Road ends this close, metres, are the same place.
const SAME: f32 = 0.01;

/// The code of a road left too short for its junctions (`short_blocks`).
pub(super) const SHORT: f32 = -6.0;

/// Every placed piece as a refusal code (`write_clearance`) and the ground it stands on, and the
/// ground of roads too short for their junctions, once nothing else is in the way.
#[derive(Default)]
pub(super) struct Sites(Vec<(i8, Footprint)>, Vec<Vec<Point>>);

/// The ground roads take.
#[derive(Default)]
pub(super) struct Ground {
    /// One rectangle per straight piece.
    strips: Vec<[Point; 4]>,
    /// The round pad of each corner: its centre and radius.
    corners: Vec<(Point, f32)>,
}

impl World {
    /// The one list of pieces no road may cross and no other piece may overlap. A new kind of piece adds a line here, and its
    /// name to `blocked` in `web/src/ui/hints.ts`.
    pub(super) fn sites(&self) -> Sites {
        let (power, water, fire, schools) = (&self.power, &self.water, &self.fire, &self.schools);
        let mut all = Vec::new();
        all.extend(power.active_plants().map(|p| (-1, power.footprint(p))));
        all.extend(water.active_pieces().map(|p| (-2, water.footprint(p))));
        all.extend(fire.active_stations().map(|s| (-3, fire.footprint(s))));
        all.extend(schools.active_schools().map(|s| (-4, schools.footprint(s))));
        all.extend(self.parks.ids().map(|p| (-5, self.parks.footprint(p))));
        all.extend(
            self.parking
                .active_garages()
                .map(|g| (-7, self.parking.garage_footprint(g))),
        );
        all.extend(self.town_stations().map(|at| (-8, at)));
        Sites(all, Vec::new())
    }

    /// The pieces in the way of `plan` built as `class`; roads it only follows stand already.
    pub(super) fn pieces_under(&self, plan: &Plan, class: RoadClass) -> Sites {
        self.sites().under(&Ground::of(&self.roads, plan, class))
    }
}

impl Sites {
    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty() && self.1.is_empty()
    }

    /// Whether a piece overlaps a new one at `at`.
    pub(super) fn overlap(&self, at: Footprint) -> bool {
        self.0.iter().any(|&(_, site)| site.overlaps(at))
    }

    /// Whether a piece reaches into `ring`.
    pub(super) fn on_ring(&self, ring: &[Point]) -> bool {
        self.0.iter().any(|&(_, site)| site.hits_ring(ring))
    }

    /// Whether a piece stands on `p`.
    pub(super) fn cover(&self, p: Point) -> bool {
        self.0.iter().any(|&(_, site)| site.within(p, 1.0))
    }

    pub(super) fn centres(&self) -> impl Iterator<Item = Point> + '_ {
        self.0.iter().map(|(_, at)| at.centre)
    }

    /// Whether a piece stands in block `b`.
    pub(super) fn any_in(&self, blocks: &crate::block::Blocks, b: usize) -> bool {
        let mut all = self.0.iter();
        all.any(|&(_, at)| blocks.contains(b, at.centre))
    }

    /// Those that `ground` overlaps.
    pub(super) fn under(&self, ground: &Ground) -> Sites {
        let hit = self.0.iter().copied().filter(|&(_, at)| ground.meets(at));
        Sites(hit.collect(), Vec::new())
    }

    /// Those that `ground` does not overlap.
    pub(super) fn clear_of(mut self, ground: &Ground) -> Sites {
        let under = self.under(ground);
        self.0.retain(|site| !under.0.contains(site));
        self
    }

    /// With the roads `short` finds, if no piece is in the way.
    pub(super) fn or_short(mut self, short: impl FnOnce() -> Vec<Vec<Point>>) -> Sites {
        if self.is_empty() {
            self.1 = short();
        }
        self
    }

    /// The code of a piece in the way of a road once all of `reclass` have their new classes, if
    /// there is one. `road` is one of them.
    pub(super) fn under_widened(
        &self,
        net: &RoadNetwork,
        road: (RoadId, RoadClass),
        reclass: &[(RoadId, RoadClass)],
    ) -> Option<f32> {
        if self.0.is_empty() {
            return None;
        }
        let mut ground = Ground::default();
        ground.widened(net, road, &after(net, reclass));
        self.under(&ground).0.first().map(|&(code, _)| code.into())
    }

    /// Adds `more`, each piece once.
    pub(super) fn merge(&mut self, more: Sites) {
        for site in more.0 {
            if !self.0.contains(&site) {
                self.0.push(site);
            }
        }
    }

    /// The first piece's code, then `[n, x0, y0, …]` per piece's footprint; nothing if empty.
    /// Without pieces the same for the roads too short.
    pub(super) fn write(&self, out: &mut Vec<f32>) {
        if self.0.is_empty() && !self.1.is_empty() {
            out.push(SHORT);
            for ring in &self.1 {
                out.push(ring.len() as f32);
                out.extend(ring.iter().flat_map(|p| [p.0, p.1]));
            }
        }
        out.extend(self.0.first().map(|&(code, _)| f32::from(code)));
        for (_, at) in &self.0 {
            let ring = at.ring();
            out.push(ring.len() as f32);
            out.extend(ring.iter().flat_map(|p| [p.0, p.1]));
        }
    }
}

impl Ground {
    /// Whether a piece would stand on it.
    pub(super) fn meets(&self, at: Footprint) -> bool {
        let inside = Footprint {
            half: at.half - TOUCH,
            ..at
        };
        self.strips.iter().any(|ring| inside.hits_ring(ring))
            || self.corners.iter().any(|&(p, r)| inside.within(p, r))
    }

    /// The ground every road of `net` keeps clear of buildings, as `added`.
    pub(super) fn all(net: &RoadNetwork) -> Ground {
        let legs: Vec<_> = net
            .active_roads()
            .map(|r| (net.shape(r), net.road_class(r)))
            .collect();
        Self::added(net, &legs)
    }

    /// Where `legs`, all roads of `net`, leave no building (`taken`): their strips, and the round pad
    /// where one bends into just one other road.
    pub(super) fn added(net: &RoadNetwork, legs: &[(Shape, RoadClass)]) -> Ground {
        let mut out = Ground::default();
        let mut ends: Vec<(Point, Vec<f32>)> = Vec::new();
        for &(leg, class) in legs {
            out.strip(leg, taken(class));
            ends.extend([leg.a, leg.b].map(|p| (p, Vec::new())));
        }
        ends.sort_by(|a, b| a.0.0.total_cmp(&b.0.0));
        for r in net.active_roads() {
            let shape = net.shape(r);
            for p in [shape.a, shape.b] {
                let from = ends.partition_point(|e| e.0.0 < p.0 - SAME);
                for (at, meet) in &mut ends[from..] {
                    if at.0 > p.0 + SAME {
                        break;
                    }
                    if dist(*at, p) < SAME {
                        meet.push(taken(net.road_class(r)));
                    }
                }
            }
        }
        for (at, meet) in ends {
            if let [one, other] = meet[..] {
                out.corners.push((at, one.min(other)));
            }
        }
        out
    }

    /// The same ground as polygons, a round pad with sixteen sides.
    pub(super) fn rings(&self) -> impl Iterator<Item = Ring> + '_ {
        let strips = self.strips.iter().map(|s| poly::ring(s.iter().copied()));
        let pads = self.corners.iter().map(|&((x, y), r)| {
            poly::ring((0..16).map(|k| {
                let (sin, cos) = (k as f32 * std::f32::consts::TAU / 16.0).sin_cos();
                (x + r * cos, y + r * sin)
            }))
        });
        strips.chain(pads)
    }

    /// What building `plan` as `class` on `net` newly covers: new legs, and roads it widens.
    pub(super) fn of(net: &RoadNetwork, plan: &Plan, class: RoadClass) -> Ground {
        let mut out = Ground::default();
        let after = after(net, &plan.reclass);
        for (leg, joins) in plan.new_legs(net) {
            out.road(leg, class);
            for (at, join) in [leg.a, leg.b].into_iter().zip(joins) {
                if let Join::Node(n) = join {
                    out.corner(at, kerb(class), roads_at(net, n, None).map(&after));
                }
            }
        }
        for &road in &plan.reclass {
            out.widened(net, road, &after);
        }
        out
    }

    /// Adds the ground of road `r` if `to` is wider than what it is now, where others are as wide as
    /// `after` says.
    fn widened(
        &mut self,
        net: &RoadNetwork,
        (r, to): (RoadId, RoadClass),
        after: &impl Fn(RoadId) -> f32,
    ) {
        if kerb(to) > kerb(net.road_class(r)) {
            let (shape, (a, b)) = (net.shape(r), net.road_ends(r));
            self.road(shape, to);
            for (at, n) in [(shape.a, a), (shape.b, b)] {
                self.corner(at, kerb(to), roads_at(net, n, Some(r)).map(after));
            }
        }
    }

    /// A road's strip as drawn: cut off square at its ends, so one that ends on another road
    /// takes nothing beyond it, with the outside of each bend of a curve filled.
    pub(super) fn road(&mut self, shape: Shape, class: RoadClass) {
        self.strip(shape, kerb(class));
    }

    fn strip(&mut self, shape: Shape, half: f32) {
        let chords: Vec<(Point, Point, Point)> = shape
            .segments()
            .filter_map(|(_, a, _, b)| {
                let (x, y) = (b.0 - a.0, b.1 - a.1);
                let len = x.hypot(y);
                (len > 0.0).then(|| (a, b, (x / len, y / len)))
            })
            .collect();
        // To where the outer kerbs of two chords meet: half the width times tan(turn / 2).
        let reach = |i: usize| match (i > 0).then(|| chords.get(i)).flatten() {
            Some(&(_, _, v)) => {
                let u = chords[i - 1].2;
                let (cross, dot) = (u.0 * v.1 - u.1 * v.0, u.0 * v.0 + u.1 * v.1);
                half * (cross.abs() / (1.0 + dot).max(1e-3)).min(1.0)
            }
            None => 0.0,
        };
        for (i, &(a, b, (x, y))) in chords.iter().enumerate() {
            let (s, e) = (reach(i), reach(i + 1));
            let (a, b) = ((a.0 - x * s, a.1 - y * s), (b.0 + x * e, b.1 + y * e));
            let (nx, ny) = (-y * half, x * half);
            self.strips.push([
                (a.0 - nx, a.1 - ny),
                (b.0 - nx, b.1 - ny),
                (b.0 + nx, b.1 + ny),
                (a.0 + nx, a.1 + ny),
            ]);
        }
    }

    /// The round outside of a corner where a road `half` wide each side meets just one `other`.
    fn corner(&mut self, at: Point, half: f32, mut others: impl Iterator<Item = f32>) {
        let (Some(other), None) = (others.next(), others.next()) else {
            return;
        };
        self.corners.push((at, half.min(other)));
    }
}

/// How wide each road is once those in `reclass` have their new classes.
fn after<'a>(
    net: &'a RoadNetwork,
    reclass: &'a [(RoadId, RoadClass)],
) -> impl Fn(RoadId) -> f32 + 'a {
    move |r| {
        let changed = reclass.iter().find(|&&(road, _)| road == r);
        kerb(changed.map_or(net.road_class(r), |&(_, to)| to))
    }
}

/// The active roads that end at `n`, but `skip`.
fn roads_at(
    net: &RoadNetwork,
    n: NodeId,
    skip: Option<RoadId>,
) -> impl Iterator<Item = RoadId> + '_ {
    net.active_roads().filter(move |&r| {
        let (a, b) = net.road_ends(r);
        (a == n || b == n) && Some(r) != skip
    })
}
