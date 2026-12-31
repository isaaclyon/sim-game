//! Joining a quarter to the roads near by: dead ends that point at it are carried on into it, and
//! it gets a few links of its own if it has too few ways in.

use super::draft::STREET;
use super::edge::nearest_of;
use super::ring::{Loop, cross, dot, hit, left, nearest, off, towards, unit};
use super::{Work, closed, first};
use crate::geometry::{Point, Shape, dist};
use crate::road::{LaneId, NodeId, RoadClass, RoadId};
use crate::snap::Join;

/// Links stand at least this far apart, metres.
const SPACED: f32 = 130.0;
/// Between two points on a network's roads that could be the start of a link.
const EVERY: f32 = 14.0;

fn straight(a: Point, b: Point) -> Shape {
    Shape {
        a,
        b,
        control: None,
    }
}

impl Work<'_> {
    /// Joins the street round `rim`, whose roads are those from `since` on, to the others.
    pub(super) fn join_up(&mut self, rim: &[Point], since: RoadId) {
        let carried = self.carry_on();
        let mut spots = self.ways_in(rim, since);
        // Both the link and the rim are new, so ways_in only sees the city end,
        // which can be a whole block away. Don't fill that gap with duplicate links.
        let edge = closed(rim);
        for p in carried {
            if nearest(&edge, p).0 < 45.0 && spots.iter().all(|&q| dist(p, q) >= self.kind.gap) {
                spots.push(p);
            }
        }
        for _ in 0..self.kind.links {
            if spots.len() >= self.kind.links {
                break;
            }
            let Some(at) = self.link(rim, since, &spots) else {
                break;
            };
            spots.push(at);
        }
    }

    /// Whether no road leads from the street round `rim` to the town, or to the rest of the quarter.
    pub(super) fn cut_off(&self, rim: &[Point]) -> bool {
        let parts = self.parts();
        let net = &self.draft.net;
        let near = |r: &RoadId| nearest_of(&[self.draft.line(*r)], rim[0]).0;
        let Some(own) = (net.active_roads().filter(|&r| self.is_new(r)))
            .min_by(|a, b| near(a).total_cmp(&near(b)))
        else {
            return true;
        };
        let part = |r: RoadId| parts[net.road_ends(r).0 as usize];
        (net.active_roads()).all(|r| {
            part(r) != part(own) || nearest_of(&[closed(rim)], self.draft.line(r)[0]).0 < 45.0
        })
    }

    fn street(&self) -> RoadClass {
        first(self.kind.street, self.draft.site)
    }

    fn is_new(&self, r: RoadId) -> bool {
        r as usize >= self.draft.old().1
    }

    /// Carry dead ends and the stems of nearby T-junctions across a gap to the new edge.
    fn carry_on(&mut self) -> Vec<Point> {
        let mut ends = Vec::new();
        // Road IDs alone include the far halves of old streets split by the rim. Those
        // are not new streets to aim at, nor are links we add later in this loop.
        let new: Vec<Vec<Point>> = self
            .draft
            .laid
            .iter()
            .flat_map(|(plan, _)| &plan.legs)
            .map(|s| {
                std::iter::once(s.a)
                    .chain(s.segments().map(|(_, _, _, q)| q))
                    .collect()
            })
            .collect();
        for tip in 0..self.draft.old().0 as NodeId {
            let p = self.draft.node(tip);
            let Some((ahead, _)) = self.approach(tip) else {
                continue;
            };
            let junction = self.draft.net.out_lanes(tip).len() == 3;
            if junction && (self.kind.links < 2 || ends.len() >= self.kind.links) {
                continue;
            }
            // Dead ends inside are for the streets there to meet.
            if crate::poly::contains(&self.region, p) {
                continue;
            }
            let far = self.kind.link.min(150.0);
            let straight_on = (new.iter())
                .flat_map(|l| l.windows(2))
                .filter_map(|w| hit(p, ahead, w[0], w[1], 8.0))
                .min_by(f32::total_cmp)
                .filter(|&t| {
                    t <= far
                        && (!junction
                            || (!crate::poly::contains(&self.region, off(p, ahead, t * 0.5))
                                && crate::poly::contains(&self.region, off(p, ahead, t + 25.0))))
                })
                .map(|t| off(p, ahead, t));
            let (gap, aside) = nearest_of(&new, p);
            let aside =
                (!junction && gap <= far && dot(towards(p, aside), ahead) > 0.5).then_some(aside);
            for to in [straight_on, aside].into_iter().flatten() {
                if self.draft.lay(&[straight(p, to)], self.street(), STREET) {
                    ends.push(to);
                    break;
                }
            }
        }
        ends
    }

    /// The unit direction in which `lane` leaves its node.
    pub(super) fn leaving(&self, lane: LaneId) -> Point {
        let shape = self.draft.net.shape(lane / 2);
        let t = if lane.is_multiple_of(2) {
            shape.tangent(0.0)
        } else {
            let t = shape.tangent(1.0);
            (-t.0, -t.1)
        };
        unit(t)
    }

    /// Per node, its network: those the city joins somewhere else count as one.
    fn parts(&self) -> Vec<u32> {
        let mut parts = self.draft.net.walk_components();
        for (i, &p) in self.draft.parts.iter().enumerate() {
            // The first node of the same city network names both.
            let same = (self.draft.parts.iter())
                .position(|&q| q == p)
                .expect("itself");
            let (from, to) = (parts[i], parts[same]);
            if from != to {
                parts
                    .iter_mut()
                    .filter(|q| **q == from)
                    .for_each(|q| *q = to);
            }
        }
        parts
    }

    /// Where the plan's roads meet the city's.
    fn ways_in(&self, rim: &[Point], since: RoadId) -> Vec<Point> {
        let rim = closed(rim);
        let net = &self.draft.net;
        (0..net.node_count() as NodeId)
            .filter(|&n| {
                let lanes = net.out_lanes(n);
                let new = lanes.iter().filter(|&&l| l / 2 >= since).count();
                new > 0 && new < lanes.len()
            })
            .map(|n| self.draft.node(n))
            .filter(|&p| nearest(&rim, p).0 < 45.0)
            .collect()
    }

    /// One street from the quarter's edge out to the city, away from those it has.
    fn link(&mut self, rim: &[Point], since: RoadId, spots: &[Point]) -> Option<Point> {
        let edge = Loop::new(rim);
        let joined = !spots.is_empty();
        let city: Vec<(Vec<Point>, bool)> = (0..since)
            .filter(|&r| self.draft.net.is_road_active(r))
            .map(|r| (self.draft.line(r), self.draft.net.road_class(r).is_main()))
            .collect();
        let mut ways = Vec::new();
        for i in (0..edge.pts.len()).step_by(2) {
            let d = edge.dir(i);
            let p = edge.pts[i];
            // A shared edge needs no link back through a block of the old town.
            if spots.iter().any(|&s| dist(s, p) < SPACED)
                || city.iter().any(|(line, _)| nearest(line, p).0 < 12.0)
            {
                continue;
            }
            let out = (d.1, -d.0);
            for (w, main) in (city.iter()).flat_map(|(l, m)| l.windows(2).map(move |w| (w, *m))) {
                let Some(t) = hit(p, out, w[0], w[1], 12.0).filter(|&t| t <= self.kind.link) else {
                    continue;
                };
                let square = cross(out, towards(w[0], w[1])).abs();
                if square > 0.55 {
                    // A second way in is not worth as long a road as the first.
                    let cost = t + 120.0 * (1.0 - square) - if main { 60.0 } else { 0.0 };
                    if !joined || t < 0.5 * self.kind.link {
                        ways.push((cost, p, off(p, out, t)));
                    }
                }
            }
        }
        let class = first(self.kind.around, self.draft.site);
        self.first_that_fits(ways, class).or_else(|| {
            // None straight across: the shortest way at all.
            if joined {
                return None;
            }
            let lines: Vec<Vec<Point>> = city.iter().map(|c| c.0.clone()).collect();
            let ways = (edge.pts.iter())
                .map(|&p| (p, nearest_of(&lines, p)))
                .filter(|(_, (d, _))| (12.0..=self.kind.link).contains(d))
                .map(|(p, (d, q))| (d, p, q))
                .collect();
            self.first_that_fits(ways, class)
        })
    }

    /// Lays the cheapest of `ways` that can be. Its start, or None.
    fn first_that_fits(
        &mut self,
        mut ways: Vec<(f32, Point, Point)>,
        class: RoadClass,
    ) -> Option<Point> {
        ways.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, p, q) in ways.into_iter().take(60) {
            let ends = (self.draft.settled(p), self.draft.settled(q));
            if let (Some((p, from)), Some((q, to))) = ends
                // From a street to a street, never out into the open.
                && from != Join::New
                && to != Join::New
                && self.draft.lay(&[straight(p, q)], class, STREET)
            {
                return Some(p);
            }
        }
        None
    }

    /// Roads inside that nothing joins to the rest get a street or two to it.
    pub(super) fn join_islands(&mut self) {
        for _ in 0..12 {
            let parts = self.parts();
            let net = &self.draft.net;
            let part = |r: RoadId| parts[net.road_ends(r).0 as usize];
            let Some(home) = net
                .active_roads()
                .filter(|&r| self.is_new(r))
                .map(part)
                .next()
            else {
                return;
            };
            let (mut inside, mut rest) = (Vec::new(), Vec::new());
            for r in net.active_roads() {
                let line = self.draft.line(r);
                if part(r) == home {
                    rest.push(line);
                } else if line.iter().all(|&p| crate::poly::contains(&self.region, p)) {
                    inside.push((line, part(r)));
                }
            }
            let Some(&(_, island)) = inside.first() else {
                return;
            };
            let mut ways = Vec::new();
            for (line, _) in inside.iter().filter(|i| i.1 == island) {
                for w in line.windows(2) {
                    let d = towards(w[0], w[1]);
                    let n = (dist(w[0], w[1]) / EVERY).ceil().max(1.0) as u32;
                    for k in 0..=n {
                        let p = crate::geometry::lerp(w[0], w[1], k as f32 / n as f32);
                        let near = [left(d), (d.1, -d.0), d, (-d.0, -d.1)];
                        for d in near {
                            let best = (rest.iter().flat_map(|l| l.windows(2)))
                                .filter_map(|w| hit(p, d, w[0], w[1], 12.0))
                                .min_by(f32::total_cmp);
                            ways.extend(best.map(|t| (t, p, off(p, d, t))));
                        }
                    }
                }
            }
            if self.first_that_fits(ways, self.street()).is_none() {
                return;
            }
        }
    }
}
