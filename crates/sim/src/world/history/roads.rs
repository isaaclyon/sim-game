//! Matching recorded roads to the network and putting them back (ADR 0051).

use super::{Record, RoadRecord};
use crate::block::{Rect, shape_rect, union};
use crate::geometry::{Point, Shape, dist};
use crate::land::Land;
use crate::road::{NodeId, RoadClass, RoadId, RoadNetwork};
use crate::snap::{self, EXACT_EPS};
use crate::world::clearance::Clearance;
use crate::world::sites::{Ground, Sites};

/// The road records in `list`.
fn roads(list: &[Record]) -> Vec<RoadRecord> {
    list.iter()
        .filter_map(|r| match *r {
            Record::Road(road) => Some(road),
            _ => None,
        })
        .collect()
}

/// What a step does to the ground roads take.
pub(super) struct Widths {
    /// Where the same road gets wider, and its class there.
    pub wider: Vec<(Shape, RoadClass)>,
    /// Whether no road comes, goes or moves.
    pub only_class: bool,
}

/// The ground a step clears on `after`, the roads once it is done: where roads come back or get
/// wider. They stood there before, with whatever they spare, so even a road that only gets
/// wider is not tested as strictly as when a player widens it (ADR 0086).
pub(super) fn cleared(after: &RoadNetwork, remove: &[Record], restore: &[Record]) -> Clearance {
    let mut legs = added(remove, restore);
    legs.extend(widths(remove, restore).wider);
    let mut out = Clearance::default();
    out.add_new(after, &legs);
    out
}

/// The roads in `restore` that stand where none in `remove` does.
fn added(remove: &[Record], restore: &[Record]) -> Vec<(Shape, RoadClass)> {
    /// Points along a road looked at.
    const STEPS: u32 = 8;
    let gone = roads(remove);
    let mut back = roads(restore);
    back.retain(|new| {
        let shape = new.shape();
        (0..=STEPS).any(|k| {
            let p = shape.point(k as f32 / STEPS as f32);
            !(gone.iter()).any(|old| dist(old.shape().point(old.shape().nearest(p)), p) < 0.05)
        })
    });
    back.into_iter().map(|r| (r.shape(), r.class)).collect()
}

/// Class changes include straight joins: a longer record on one side may cover two on
/// the other. Compare only the common stretch, not its already-wide neighbour (ADR 0079).
pub(super) fn widths(remove: &[Record], restore: &[Record]) -> Widths {
    let (gone, back) = (roads(remove), roads(restore));
    let mut wider = Vec::new();
    let mut widen = |shape, from: RoadClass, to: RoadClass| {
        if to.kerb() > from.kerb() {
            wider.push((shape, to));
        }
    };
    let mut only_class = true;
    let mut covered = vec![0.; back.len()];
    for old in &gone {
        let mut total = 0.;
        let shape = old.shape();
        for (i, new) in back.iter().enumerate() {
            if old.same_place(*new) {
                widen(shape, old.class, new.class);
                total = 1.;
                covered[i] = 1.;
                break;
            }
            if old.control.is_some() || new.control.is_some() {
                continue;
            }
            let other = new.shape();
            let (t, u) = (shape.nearest(new.a), shape.nearest(new.b));
            if t == u {
                continue;
            }
            let (a, b) = (shape.point(t), shape.point(u));
            if [a, b]
                .into_iter()
                .all(|p| dist(p, other.point(other.nearest(p))) < EXACT_EPS)
            {
                total += (t - u).abs();
                covered[i] += (other.nearest(a) - other.nearest(b)).abs();
                widen(shape.section(t.min(u), t.max(u)), old.class, new.class);
            }
        }
        only_class &= (total - 1.).abs() < 0.001;
    }
    only_class &= covered.into_iter().all(|n| (n - 1.).abs() < 0.001);
    Widths { wider, only_class }
}

/// The pieces among `sites` the roads in `restore` would cover (ADR 0085). One the roads in
/// `remove` cover already, in a city from before that rule, does not stop an edit beside it.
pub(super) fn sites_covered(sites: Sites, remove: &[Record], restore: &[Record]) -> Sites {
    let ground = |list| {
        let mut out = Ground::default();
        for road in roads(list) {
            out.road(road.shape(), road.class);
        }
        out
    };
    sites.under(&ground(restore)).clear_of(&ground(remove))
}

/// The middle of each road in `list` that runs along none of `others`: for a zoning step, the
/// alleys it cut and not the streets they split.
pub(super) fn alone(list: &[Record], others: &[Record]) -> Vec<Point> {
    let others = roads(others);
    let on = |p| {
        let mut shapes = others.iter().map(|r| r.shape());
        shapes.any(|s| dist(s.point(s.nearest(p)), p) < EXACT_EPS)
    };
    let middles = roads(list).into_iter().map(|r| r.shape().point(0.5));
    middles.filter(|&p| !on(p)).collect()
}

/// The area the road records in both lists cover, if any.
pub(super) fn area(remove: &[Record], restore: &[Record]) -> Option<Rect> {
    roads(remove)
        .into_iter()
        .chain(roads(restore))
        .map(|r| shape_rect(r.shape()))
        .reduce(union)
}

/// Removes the roads `remove` names and builds the ones `restore` names, all exactly where
/// they stood. A road in both at the same place only changes class, in place. `split` hears of
/// each road split, with the road continuing it. Returns the roads removed, or None if a road
/// to remove is not on the map or one to restore does not fit; `net` is then half changed, so
/// callers try on a copy first.
pub(super) fn replay(
    net: &mut RoadNetwork,
    land: &Land,
    remove: &[Record],
    restore: &[Record],
    split: &mut impl FnMut(RoadId, RoadId),
) -> Option<Vec<RoadId>> {
    let (gone, back) = (roads(remove), roads(restore));
    let mut taken = vec![false; net.lane_count() / 2];
    let mut matched = Vec::with_capacity(gone.len());
    for &g in &gone {
        let ids = find(net, g, &taken)?;
        for &(id, _) in &ids {
            taken[id as usize] = true;
        }
        matched.push(ids);
    }
    let mut reclassed = vec![false; back.len()];
    let mut removed = Vec::new();
    for (g, ids) in gone.into_iter().zip(matched) {
        match (0..back.len()).find(|&j| !reclassed[j] && back[j].same_place(g)) {
            Some(j) => {
                reclassed[j] = true;
                for (id, along) in ids {
                    let class = back[j].class;
                    net.set_class(id, if along { class } else { class.flipped() });
                }
            }
            None => {
                for (id, _) in ids {
                    net.remove_road(id);
                    removed.push(id);
                }
            }
        }
    }
    for (b, done) in back.into_iter().zip(reclassed) {
        if !done {
            let plan = snap::exact_plan(net, b.shape())?;
            if land.refuses(net, &plan).is_some() {
                return None;
            }
            snap::apply(net, &plan, b.class, &mut *split);
        }
    }
    Some(removed)
}

/// Active roads of the record's class, not yet `taken`, that together run exactly along it
/// from end to end. Zoning may have cut alleys into it since, so it may be several pieces;
/// each comes with whether it runs the record's way.
fn find(net: &RoadNetwork, record: RoadRecord, taken: &[bool]) -> Option<Vec<(RoadId, bool)>> {
    let shape = record.shape();
    let r = shape_rect(shape);
    let inside = |p: Point| {
        r[0] - EXACT_EPS <= p.0
            && p.0 <= r[2] + EXACT_EPS
            && r[1] - EXACT_EPS <= p.1
            && p.1 <= r[3] + EXACT_EPS
    };
    let along = |p: Point| {
        let t = shape.nearest(p);
        (dist(shape.point(t), p) < EXACT_EPS).then_some(t)
    };
    let mut pieces: Vec<(f32, NodeId, NodeId, RoadId, bool)> = Vec::new();
    for road in net.active_roads() {
        let s = net.shape(road);
        if taken[road as usize] || !inside(s.a) {
            continue;
        }
        let (Some(t), Some(u), Some(_)) = (along(s.a), along(s.b), along(s.point(0.5))) else {
            continue;
        };
        let (a, b) = net.road_ends(road);
        let along = t <= u;
        if net.class_along(2 * road + u32::from(!along)) != record.class {
            continue;
        }
        pieces.push(if along {
            (t, a, b, road, along)
        } else {
            (u, b, a, road, along)
        });
    }
    pieces.sort_by(|p, q| p.0.total_cmp(&q.0));
    let node = |n: NodeId| (net.node_x[n as usize], net.node_y[n as usize]);
    let (first, last) = (pieces.first()?, pieces.last()?);
    let whole = dist(node(first.1), shape.a) < EXACT_EPS
        && dist(node(last.2), shape.b) < EXACT_EPS
        && pieces.windows(2).all(|w| w[0].2 == w[1].1);
    whole.then(|| pieces.into_iter().map(|p| (p.3, p.4)).collect())
}
