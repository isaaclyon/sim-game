//! The next quarter can take up a street where the last one left it, without either paying
//! for roads out into empty land. A T on a shared street becomes a crossing.

use super::draft::{Face, STREET};
use super::ring::{Loop, cross, dot, off, towards};
use super::{QuarterKind, Work, first};
use crate::geometry::{Point, Shape, dist};
use crate::road::{NodeId, RoadClass};
use crate::snap::Join;

impl Work<'_> {
    /// Direction of a dead end or the missing arm of a T, and whether its stem is a main road.
    pub(super) fn approach(&self, n: NodeId) -> Option<(Point, bool)> {
        let net = &self.draft.net;
        let lane = match *net.out_lanes(n) {
            [lane] if self.draft.tips.contains(&n) => lane,
            [a, b, c] => {
                let [x, y, z] = [a, b, c].map(|l| self.leaving(l));
                let (stem, straight) = [(a, dot(y, z)), (b, dot(x, z)), (c, dot(x, y))]
                    .into_iter()
                    .min_by(|a, b| a.1.total_cmp(&b.1))?;
                if straight > -0.9 {
                    return None;
                }
                stem
            }
            _ => return None,
        };
        let class = net.road_class(lane / 2);
        let d = self.leaving(lane);
        (class != RoadClass::Outside).then_some(((-d.0, -d.1), class.is_main()))
    }

    pub(super) fn through_streets(&mut self, kind: QuarterKind) {
        use QuarterKind::*;
        let limit = match kind {
            ShoppingCenter | StripMall => 0,
            WindingSuburb | IndustrialPark | CottageLanes | OfficePark => 1,
            Neighborhood | OldTown | Waterfront => 2,
            _ => 8,
        };
        if limit == 0 || self.draft.old().0 == 0 {
            return;
        }
        let mut starts = Vec::new();
        for n in 0..self.draft.net.node_count() as NodeId {
            if let Some((d, main)) = self.approach(n) {
                let p = self.draft.node(n);
                if crate::poly::contains(&self.region, off(p, d, 60.0)) {
                    starts.push((n, d, main));
                }
            }
        }
        // Give avenues first choice, then streets near the centre, not one end of a grid.
        let centre = super::ring::frame(&self.region).centre;
        let away = |n| dist(self.draft.node(n), centre);
        starts.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| away(a.0).total_cmp(&away(b.0))));
        // Failed approaches leave the blocks unchanged. Only find them again after a build.
        let mut faces = None;
        let mut made = 0;
        for (n, d, main) in starts {
            let mut p = self.draft.node(n);
            if self.draft.arms(p) >= 4 {
                continue;
            }
            let class = first(
                if main {
                    self.kind.main
                } else {
                    self.kind.street
                },
                self.draft.site,
            );
            // Continue across player-drawn streets one block at a time. Never jump an obstacle.
            let from = p;
            for _ in 0..12 {
                let blocks = faces.get_or_insert_with(|| self.draft.faces(&self.region));
                let Some(q) = self.across(blocks, p, d) else {
                    break;
                };
                let shape = Shape {
                    a: p,
                    b: q,
                    control: None,
                };
                if !self.draft.lay(&[shape], class, STREET) {
                    break;
                }
                faces = None;
                if main {
                    self.mains.push(vec![p, q]);
                }
                p = q;
                if self.draft.arms(p) != 3 {
                    break;
                }
            }
            if p != from {
                if self.kind.regular {
                    self.grain.get_or_insert(d);
                }
                made += 1;
                if made == limit {
                    break;
                }
            }
        }
    }

    fn across(&self, faces: &[Face], p: Point, d: Point) -> Option<Point> {
        let face = faces
            .iter()
            .find(|f| !f.whole && !f.lived_in && crate::poly::contains(&f.ring, off(p, d, 5.0)))?;
        let ground = Loop::new(&face.ring);
        let (j, q) = ground.ray(p, d)?;
        let (q, join) = self.draft.settled(q)?;
        if matches!(join, Join::New)
            || self.draft.arms(q) >= 4
            || dist(p, q) < 40.0
            || cross(towards(p, q), ground.dir(j)).abs() < 0.75
            || !ground.holds(&[p, q])
        {
            return None;
        }
        if self
            .draft
            .joints(2)
            .iter()
            .any(|&s| (1.0..self.kind.gap).contains(&dist(s, q)))
        {
            return None;
        }
        Some(q)
    }
}
