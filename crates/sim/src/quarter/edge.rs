//! The street round a quarter. Roads that run along the edge already are taken as they are; new
//! street only closes the gaps between them.

use std::collections::VecDeque;

use super::draft::{APART, Rule};
use super::ground::{open_ground, overlap};
use super::kinds::Way;
use super::ring::{Loop, cross, dot, hit, nearest, off, towards};
use super::{QuarterRefusal, Work, first};
use crate::block::Blocks;
use crate::geometry::{Point, Shape, dist, lerp, project};
use crate::road::RoadClass;

/// A road this near the edge, metres, and this near to going its way (sine) is that edge.
const BESIDE: f32 = 55.0;
/// Unless it is right on the edge, it must be so for this many steps of the edge.
const A_WHILE: usize = 8;
const ALONGSIDE: f32 = 0.42;
/// A junction this near is used rather than a new one made.
const NEAR: f32 = 40.0;
/// Of a block of the roads there already, this share inside the outline makes all of it part.
const PART: f32 = 0.6;

/// How far the edge keeps from the roads there, metres, in the order tried; 0 = it uses them.
const STAND_OFF: [f32; 4] = [0.0, 48.0, 62.0, 80.0];
/// The share of the ground that has to end up enclosed.
const ENOUGH: f32 = 0.5;
/// Most separate parts of an outline that are laid out.
const PARTS: usize = 7;
/// The least ground on another bank that is laid out with no bridge to it, square metres.
const WORTH_A_BRIDGE: f32 = 16_000.0;

const EDGE: Rule = Rule {
    over: true,
    apart: APART - 6.0,
};

impl Work<'_> {
    /// Settles the ground and encloses what no road encloses yet.
    pub(super) fn enclose(&mut self, outline: &[Point]) -> Result<(), QuarterRefusal> {
        let blocks = Blocks::find(&self.draft.net);
        let (mut whole, mut others) = (Vec::new(), Vec::new());
        for b in 0..blocks.len() {
            let ring = blocks.outline(b).to_vec();
            let share = overlap(&ring, outline);
            if share >= PART {
                whole.push(ring);
            } else if share > 0.0 && super::ground::lived_in(&blocks, b, self.draft.site.fronts) {
                others.push(ring);
            }
        }
        let mut known: Vec<Vec<Point>> = whole.iter().chain(&others).cloned().collect();
        self.region = outline.to_vec();
        self.size = whole.iter().map(|r| super::ring::area(r)).sum();
        let mut parts = VecDeque::from(open_ground(&self.draft, outline, &known, 0.0));
        for _ in 0..PARTS {
            let Some(part) = parts.pop_front() else {
                break;
            };
            let before = self.draft.clone();
            let Some((ring, rest)) = self.enclose_part(outline, part, &known) else {
                continue;
            };
            parts.extend(rest);
            self.join_up(&ring, before.roads_here());
            // Streets nothing leads to are only right if there is no town at all, or on the far bank of a
            // river, where the player can build a bridge.
            let first = self.rims == 0 && whole.is_empty();
            if !first && self.cut_off(&ring) && !self.far_bank(&ring, &known) {
                self.draft = before;
                continue;
            }
            self.size += super::ring::area(&ring);
            known.push(ring);
            self.rims += 1;
        }
        if whole.is_empty() && self.rims == 0 {
            return Err(QuarterRefusal::Room);
        }
        Ok(())
    }

    /// Whether water, and ground worth a bridge, is between `rim` and the rest of the quarter.
    fn far_bank(&self, rim: &[Point], known: &[Vec<Point>]) -> bool {
        let closest = (known.iter().flatten())
            .flat_map(|&p| rim.iter().map(move |&q| (p, q)))
            .min_by(|a, b| dist(a.0, a.1).total_cmp(&dist(b.0, b.1)));
        super::ring::area(rim) >= WORTH_A_BRIDGE
            && closest.is_some_and(|(p, q)| {
                (1..40).any(|k| self.draft.site.land.in_river(lerp(p, q, k as f32 / 40.0)))
            })
    }

    /// Lays a street round `part` of the outline, with the roads there as part of the edge if that
    /// works out, or else at a distance from them, for streets to join up afterwards. Its line, and
    /// what else a road through the part leaves of it then.
    fn enclose_part(
        &mut self,
        outline: &[Point],
        part: Vec<Point>,
        known: &[Vec<Point>],
    ) -> Option<(Vec<Point>, Vec<Vec<Point>>)> {
        let before = self.draft.clone();
        // Along a stream only where nothing else will do.
        let ways = [false, true]
            .iter()
            .flat_map(|&along| STAND_OFF.map(|apart| (along, apart)));
        for (along, apart) in ways {
            let mut rings = if apart == 0.0 {
                vec![part.clone()]
            } else {
                open_ground(&before, outline, known, apart)
            };
            rings.retain(|r| apart == 0.0 || overlap(r, &part) > 0.5);
            if rings.is_empty() {
                continue;
            }
            let ring = rings.remove(0);
            self.draft.along_streams = along;
            self.close(&ring);
            self.draft.along_streams = false;
            // Nothing can be zoned that streets do not enclose.
            let enclosed: f32 = (self.draft.faces(&ring).iter())
                .map(|f| super::ring::area(&f.ring))
                .sum();
            if enclosed > ENOUGH * super::ring::area(&ring) && !self.draft.dangles() {
                return Some((ring, rings));
            }
            self.draft = before.clone();
        }
        None
    }

    /// The point of a road running alongside `p` in direction `d`, if there is one.
    fn beside(&self, lines: &[Vec<Point>], p: Point, d: Point) -> Option<Point> {
        let mut best: Option<(f32, Point)> = None;
        for w in lines.iter().flat_map(|l| l.windows(2)) {
            if cross(d, towards(w[0], w[1])).abs() > ALONGSIDE {
                continue;
            }
            let at = lerp(w[0], w[1], project(w[0], w[1], p));
            let gap = dist(at, p);
            // Past the end of a road it is no longer alongside.
            let slip = dot(towards(p, at), d).abs();
            if gap <= BESIDE && (gap < 3.0 || slip < 0.5) && best.is_none_or(|b| gap < b.0) {
                best = Some((gap, at));
            }
        }
        best.map(|b| b.1)
    }

    /// A junction near `p` along its road, which one more street may join, or `p`.
    fn at_junction(&self, p: Point) -> Point {
        (self.draft.joints(1).into_iter())
            .filter(|&j| dist(j, p) < NEAR && self.draft.arms(j) < 4)
            .min_by(|&a, &b| dist(a, p).total_cmp(&dist(b, p)))
            .unwrap_or(p)
    }

    /// `ring` with corners near a road moved onto it.
    fn pinned(&self, ring: &[Point], lines: &[Vec<Point>]) -> Vec<Point> {
        let mut out: Vec<Point> = (ring.iter())
            .map(|&p| match nearest_of(lines, p) {
                (d, q) if d < BESIDE => self.at_junction(q),
                _ => p,
            })
            .collect();
        out.dedup_by(|a, b| dist(*a, *b) < 20.0);
        if out.len() > 3 && dist(out[0], out[out.len() - 1]) < 20.0 {
            out.pop();
        }
        // Not if that turned it over or left nothing of it.
        if out.len() >= 3 && super::ring::area(&out) > 0.6 * super::ring::area(ring) {
            out
        } else {
            ring.to_vec()
        }
    }

    /// `ring` with a corner wherever a road crosses it.
    fn crossed(&self, ring: &[Point], lines: &[Vec<Point>]) -> Vec<Point> {
        let mut out = Vec::new();
        for (i, &a) in ring.iter().enumerate() {
            let b = ring[(i + 1) % ring.len()];
            let (d, len) = (towards(a, b), dist(a, b));
            let mut at: Vec<f32> = (lines.iter().flat_map(|l| l.windows(2)))
                .filter(|w| cross(d, towards(w[0], w[1])).abs() > ALONGSIDE)
                .filter_map(|w| hit(a, d, w[0], w[1], 24.0))
                .filter(|&t| t < len - 24.0)
                .collect();
            at.sort_by(f32::total_cmp);
            at.dedup_by(|a, b| (*a - *b).abs() < 30.0);
            out.push(a);
            out.extend(at.into_iter().map(|t| self.at_junction(off(a, d, t))));
        }
        out.dedup_by(|a, b| dist(*a, *b) < 1.0);
        out
    }

    fn close(&mut self, ring: &[Point]) {
        let class = first(self.kind.around, self.draft.site);
        let lines: Vec<Vec<Point>> = (self.draft.net.active_roads())
            .filter(|&r| self.draft.net.road_class(r) != RoadClass::Outside)
            .map(|r| self.draft.line(r))
            .collect();
        let ring = &self.crossed(&self.pinned(ring, &lines), &lines);
        let walk = Loop::new(ring);
        let n = walk.pts.len();
        let mut beside: Vec<Option<Point>> = (0..n)
            .map(|i| {
                let p = walk.pts[i];
                // Where a road crosses the edge, one stretch of new street ends and another starts.
                let on = ring.contains(&p) && nearest_of(&lines, p).0 < 1.0;
                on.then_some(p)
                    .or_else(|| self.beside(&lines, p, walk.dir(i)))
            })
            .collect();
        let on = |b: &[Option<Point>], i: usize| {
            b[i % n].is_some_and(|q| dist(q, walk.pts[i % n]) < 12.0)
        };
        for i in 0..n {
            if beside[i].is_none() || beside[(i + n - 1) % n].is_some() {
                continue;
            }
            let run = (0..n).take_while(|k| beside[(i + k) % n].is_some()).count();
            if run < A_WHILE && !(i..i + run).any(|k| on(&beside, k)) {
                (i..i + run).for_each(|k| beside[k % n] = None);
            }
        }
        let corner = |i: usize| ring.contains(&walk.pts[i]);
        let Some(start) = (0..n).find(|&i| beside[i].is_some() && beside[(i + 1) % n].is_none())
        else {
            if beside[0].is_none() {
                let path: Vec<Point> = ring.iter().chain(&ring[..1]).copied().collect();
                self.run(&path, class, true);
            }
            return;
        };
        let mut i = start;
        while i < start + n {
            if beside[i % n].is_none() || beside[(i + 1) % n].is_some() {
                i += 1;
                continue;
            }
            // A gap: from the road before it to the one after.
            let from = self.at_junction(beside[i % n].expect("checked"));
            let mut j = i + 1;
            while beside[j % n].is_none() {
                j += 1;
            }
            let to = self.at_junction(beside[j % n].expect("where the gap ends"));
            let turns: Vec<Point> = (i + 1..j)
                .map(|k| k % n)
                .filter(|&k| corner(k))
                .map(|k| walk.pts[k])
                .collect();
            let (near, far) = (walk.pts[(i + 1) % n], walk.pts[(j + n - 1) % n]);
            let path = |head: Option<Point>, tail: Option<Point>| {
                let mut p = vec![from];
                p.extend(head);
                p.extend(turns.iter().copied());
                p.extend(tail);
                p.push(to);
                // Corners crowded together would leave no road between them.
                let mut k = 1;
                while k + 1 < p.len() {
                    if dist(p[k - 1], p[k]) < 24.0 || dist(p[k], p[k + 1]) < 16.0 {
                        p.remove(k);
                    } else {
                        k += 1;
                    }
                }
                p
            };
            let ways = [
                path(None, None),
                path(Some(near), None),
                path(None, Some(far)),
                path(Some(near), Some(far)),
            ];
            if dist(from, to) > 12.0 || turns.len() > 1 {
                let done = ways.iter().any(|w| self.run(w, class, false));
                if !done {
                    self.run(&ways[0], class, true);
                }
            }
            i = j;
        }
    }

    /// Lays a street along `path`, its corners rounded. With `piecewise`, as much of it as can be.
    fn run(&mut self, path: &[Point], class: RoadClass, piecewise: bool) -> bool {
        let pieces = self.rounded(path);
        let plain: Vec<Shape> = (path.windows(2))
            .map(|w| Shape {
                a: w[0],
                b: w[1],
                control: None,
            })
            .collect();
        // Its own ends may come near each other.
        if self.draft.lay_loop(&pieces, class, EDGE) || self.draft.lay_loop(&plain, class, EDGE) {
            return true;
        }
        if piecewise {
            for piece in pieces {
                self.draft.lay(&[piece], class, EDGE);
            }
        }
        piecewise
    }

    fn rounded(&mut self, path: &[Point]) -> Vec<Shape> {
        let ring = path.len() > 3 && path[0] == path[path.len() - 1];
        let mut out = Vec::new();
        let last = path.len() - 1;
        // How far before and after each corner the curve round it begins.
        let room = |i: usize| {
            let (a, p, b) = match i {
                0 if ring => (path[last - 1], path[0], path[1]),
                i if i == last && ring => (path[last - 1], path[0], path[1]),
                0 => return None,
                i if i == last => return None,
                i => (path[i - 1], path[i], path[i + 1]),
            };
            let (u, v) = (towards(a, p), towards(p, b));
            let most = (dist(a, p).min(dist(p, b)) - 20.0) / 2.0;
            let t = self.kind.rounding.min(most);
            // Too slight a bend, or no room for one: the corner stays.
            (dot(u, v) < 0.97 && t >= 11.0).then(|| (off(p, u, -t), off(p, v, t)))
        };
        let corners: Vec<_> = (0..=last).map(room).collect();
        for i in 0..last {
            let a = corners[i].map_or(path[i], |c| c.1);
            let b = corners[i + 1].map_or(path[i + 1], |c| c.0);
            out.extend(self.stretch(a, b));
            if let Some((from, to)) = corners[i + 1] {
                out.push(Shape {
                    a: from,
                    control: Some(path[i + 1]),
                    b: to,
                });
            }
        }
        out
    }

    /// A stretch of the street round it: long ones bend a little where the kind's streets do.
    fn stretch(&mut self, a: Point, b: Point) -> Vec<Shape> {
        let len = dist(a, b);
        let share = match self.kind.way {
            Way::Bent(share) => share * 0.6,
            Way::Smooth => 0.03,
            Way::Straight => 0.0,
        };
        let straight = |a, b| Shape {
            a,
            b,
            control: None,
        };
        if share == 0.0 || len < 70.0 {
            return vec![straight(a, b)];
        }
        // Bends one way, then the other, so the street stays on the line drawn.
        let parts = (len / 130.0).round().max(1.0) as u32;
        let side = super::ring::left(towards(a, b));
        let mut way = if self.rng.below(2) == 0 { 1.0 } else { -1.0 };
        (0..parts)
            .map(|k| {
                let p = lerp(a, b, k as f32 / parts as f32);
                let q = lerp(a, b, (k + 1) as f32 / parts as f32);
                let by = 2.0 * share * dist(p, q) * self.rng.range(0.5, 1.0) * way;
                way = -way;
                Shape {
                    a: p,
                    b: q,
                    control: Some(off(lerp(p, q, 0.5), side, by)),
                }
            })
            .collect()
    }
}

/// The nearest of `lines` to `p`.
pub(super) fn nearest_of(lines: &[Vec<Point>], p: Point) -> (f32, Point) {
    (lines.iter())
        .map(|l| nearest(l, p))
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .unwrap_or((f32::MAX, p))
}
