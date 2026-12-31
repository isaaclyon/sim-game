//! Dividing the ground into blocks: one street after another, each across the ground it halves.
//! Long, wide ground is first cut to a block's length, then into rows of a block's depth, so rows
//! turn from one part to the next and most streets end at another. Where a street starts and ends is
//! chosen from many places by how evenly it divides, how squarely it meets the streets there, how
//! far from other junctions, and how little it climbs.

use super::draft::{APART, Face, Rule};
use super::ground::overlap;
use super::kinds::Way;
use super::ring::{Frame, Loop, cross, dot, left, nearest, off, towards, unit};
use super::{Work, first};
use crate::block::Rect;
use crate::geometry::{Point, Shape, dist, lerp};
use crate::road::RoadClass;

/// Most streets one plan divides with.
const MOST: usize = 400;
/// Ways tried across one piece of ground before it is left as it is.
const TRIES: usize = 14;
/// The sines of the sharpest angle streets meet at, and of one that lots fill well.
const LEAST_SLANT: f32 = 0.6;
const SQUARE: f32 = 0.88;

/// A cut across some ground.
pub(super) struct Cut {
    /// Unit direction along which the ground is shared out.
    pub along: Point,
    /// How many pieces there will be along it.
    pub pieces: u32,
    pub way: Way,
    /// Extra sway of the street, metres.
    pub sway: f32,
    /// Where it is to pass near.
    pub by: Option<Point>,
}

struct Candidate {
    cost: f32,
    from: Point,
    to: Point,
    /// Unit directions into the ground at both ends.
    leave: Point,
    arrive: Point,
}

impl Work<'_> {
    pub(super) fn split(&mut self) {
        let mut done: Vec<Rect> = Vec::new();
        for _ in 0..MOST {
            let next = (self.draft.faces(&self.region).into_iter())
                .find(|f| !done.iter().any(|r| same(*r, f.rect)));
            let Some(face) = next else {
                return;
            };
            // Where people live already and only part of it was asked for, it stays one block.
            let theirs = face.lived_in && overlap(&face.ring, &self.region) < 0.95;
            if face.whole || theirs || self.is_square(&face) || !self.divide(&face) {
                done.push(face.rect);
            }
        }
    }

    /// Lays one street in `face`, if it is larger than a block.
    fn divide(&mut self, face: &Face) -> bool {
        let k = self.kind;
        let ground = Loop::new(&face.ring);
        let f = ground.frame();
        if f.short <= k.deepest && f.long <= 1.5 * k.length {
            return false;
        }
        if !face.lived_in && self.crescent(&ground, &f) {
            return true;
        }
        // The street into its middle serves all of it.
        if !face.lived_in && self.close_in(&ground, &f) {
            return false;
        }
        let f = if k.regular {
            self.square_to(&ground)
        } else {
            f
        };
        let rows = f.short > k.deepest && f.short <= 1.4 * k.length;
        let unit = if rows { k.depth } else { k.length };
        let most = if rows { k.deepest } else { 1.5 * k.length };
        let pieces = |len: f32| {
            ((len / unit).round() as u32)
                .max((len / most).ceil() as u32)
                .max(2)
        };
        // Across the long side, or failing that the short one; the other way round for kinds that
        // run beside their main street.
        let street = first(k.street, self.draft.site);
        let cut = |along: Point, len: f32| Cut {
            along,
            pieces: pieces(len),
            way: k.way,
            sway: 0.0,
            by: None,
        };
        if k.lengthwise && f.short > k.deepest {
            let along = Cut {
                pieces: ((f.short / k.depth).round() as u32).max(2),
                ..cut(left(f.along), f.short)
            };
            if self.cut(&ground, &along, street).is_some() {
                return true;
            }
        }
        if self.cut(&ground, &cut(f.along, f.long), street).is_some() {
            return true;
        }
        f.short > k.deepest
            && self
                .cut(&ground, &cut(left(f.along), f.short), street)
                .is_some()
    }

    /// The frame of `ground` that lies along the first ground divided, for regular kinds.
    fn square_to(&mut self, ground: &Loop) -> Frame {
        let along = *self.grain.get_or_insert_with(|| ground.frame().along);
        super::ring::frame_along(&ground.pts, along)
    }

    /// Lays the best street across `ground` that the rules allow, and returns its line.
    pub(super) fn cut(&mut self, ground: &Loop, cut: &Cut, class: RoadClass) -> Option<Vec<Point>> {
        let mut ways = self.candidates(ground, cut);
        ways.sort_by(|a, b| a.cost.total_cmp(&b.cost));
        let mut tried: Vec<(Point, Point)> = Vec::new();
        for c in ways {
            if tried.len() >= TRIES {
                break;
            }
            // One a few metres over fails for the same reason.
            let near = |&(p, q): &(Point, Point)| dist(p, c.from) < 9.0 && dist(q, c.to) < 9.0;
            if tried.iter().any(near) {
                continue;
            }
            tried.push((c.from, c.to));
            let pieces = self.shapes(&c, cut);
            let line = line_of(&pieces);
            if !ground.holds(&line) {
                continue;
            }
            let rule = Rule {
                over: false,
                apart: APART.min(self.kind.depth * 0.55),
            };
            if self.draft.lay(&pieces, class, rule) {
                return Some(line);
            }
        }
        None
    }

    fn candidates(&mut self, ground: &Loop, cut: &Cut) -> Vec<Candidate> {
        let k = self.kind;
        let along = cut.along;
        // A block smaller than this is a sliver.
        let least = 0.55 * k.depth * k.depth / ground.area().max(1.0);
        let across = left(along);
        let (mut lo, mut hi) = (f32::MAX, f32::MIN);
        for p in &ground.pts {
            let x = dot(*p, along);
            (lo, hi) = (lo.min(x), hi.max(x));
        }
        let piece = (hi - lo) / cut.pieces as f32;
        // Near the middle, so that both halves can be divided evenly again.
        let half = cut.pieces / 2;
        let half = half
            + if cut.pieces % 2 == 1 {
                self.rng.below(2)
            } else {
                0
            };
        let share = half as f32 / cut.pieces as f32;
        let aim = lo + piece * half as f32;
        let near = |joints: &[Point], p: Point| {
            joints.iter().map(|&j| dist(j, p)).fold(f32::MAX, f32::min)
        };
        let mine = |p: &Point| {
            let r = 1.0;
            let line = &ground.pts;
            (0..line.len()).any(|i| {
                let (a, b) = (line[i], line[(i + 1) % line.len()]);
                dist(lerp(a, b, crate::geometry::project(a, b, *p)), *p) < r
            })
        };
        let joints: Vec<Point> = self.draft.joints(2).into_iter().filter(mine).collect();
        // More than four streets never meet.
        let meets: Vec<Point> = (self.draft.joints(3).into_iter())
            .filter(|&p| mine(&p) && self.draft.arms(p) == 3)
            .collect();
        let ends = self.dead_ends();
        let n = ground.pts.len();
        let mut out = Vec::new();
        for i in 0..n {
            let p = ground.pts[i];
            let x = dot(p, along);
            if (x - aim).abs() > 0.55 * piece {
                continue;
            }
            let inward = left(ground.dir(i));
            let end = ends.iter().any(|&e| dist(e, p) < 1.0);
            let joint = near(&joints, p);
            let meet = joint < 1.0 && near(&meets, p) < 1.0;
            if !end && !meet && joint < k.gap {
                continue;
            }
            if inward.0 * across.0 + inward.1 * across.1 == 0.0 {
                continue;
            }
            let side = if dot(inward, across) >= 0.0 {
                1.0
            } else {
                -1.0
            };
            let straight = (across.0 * side, across.1 * side);
            if dot(inward, straight) < 0.5 && !end && !meet {
                continue;
            }
            // Square to its own street, square to the ground, or between.
            let mid = unit((inward.0 + straight.0, inward.1 + straight.1));
            let ways: &[Point] = if k.regular {
                &[straight]
            } else {
                &[inward, mid, straight]
            };
            for &d in ways {
                let Some((mut j, mut q)) = ground.ray(p, d) else {
                    continue;
                };
                // A street that comes out near a junction goes to it, if it is one worth crossing.
                let gap = near(&joints, q);
                if gap < k.gap {
                    let to = (0..n)
                        .min_by(|&a, &b| dist(ground.pts[a], q).total_cmp(&dist(ground.pts[b], q)));
                    let goal = (meets.iter().chain(&ends))
                        .copied()
                        .find(|&m| dist(m, q) < k.gap);
                    let (Some(to), Some(goal)) = (to, goal) else {
                        continue;
                    };
                    (j, q) = (to, goal);
                }
                let len = dist(p, q);
                if len < 40.0 {
                    continue;
                }
                let d = towards(p, q);
                // At a corner of the ground, against both streets that meet there.
                let slant = |i: usize| {
                    let (a, b) = (ground.dir((i + n - 1) % n), ground.dir(i));
                    cross(d, a).abs().min(cross(d, b).abs())
                };
                let (slant_p, slant_q) = (slant(i), slant(j));
                let (crossing_p, crossing_q) = (meet && !end, near(&meets, q) < 1.0);
                if (slant_p < LEAST_SLANT && !end) || slant_q < LEAST_SLANT {
                    continue;
                }
                let part = ground.share(i, j, q);
                if part.min(1.0 - part) < least {
                    continue;
                }
                let even = (part - share).abs().min((1.0 - part - share).abs()) * cut.pieces as f32;
                let rise = self.draft.site.land.climb(Shape {
                    a: p,
                    b: q,
                    control: None,
                });
                let mut cost = 3.0 * even
                    + 2.5 * (2.0 - slant_p.max(if end { 1.0 } else { 0.0 }) - slant_q)
                    // Slight slants do no harm; sharper ones leave lots like slices of pie.
                    + 16.0 * (SQUARE - slant_p).max(0.0) * if end { 0.0 } else { 1.0 }
                    + 16.0 * (SQUARE - slant_q).max(0.0)
                    + 0.8 * len / piece.max(40.0) * 0.5
                    + 10.0 * (rise.0 + rise.1) / len
                    + if k.regular {
                        3.0 * cross(d, straight).abs()
                    } else {
                        0.0
                    }
                    + self.rng.unit() * (0.25 + 1.2 * k.uneven);
                for crossing in [crossing_p.then_some(p), crossing_q.then_some(q)] {
                    if crossing.is_some_and(|x| self.draft.was_there(x)) {
                        // A street of the town goes on.
                        cost -= 1.5;
                    } else if crossing.is_some() {
                        cost -= k.straight_on;
                    }
                }
                if let Some(by) = cut.by {
                    cost += (nearest(&[p, q], by).0 / 25.0).min(4.0);
                }
                // Better across a stream than along it.
                let line = Shape {
                    a: p,
                    b: q,
                    control: None,
                };
                cost += (self.draft.streams.under(line) - 30.0).max(0.0) / 15.0;
                // Out of the way of the corners.
                cost += [i, j].iter().filter(|&&k| ground.bends(k)).count() as f32 * 0.8;
                if end || ends.iter().any(|&e| dist(e, q) < 1.0) {
                    cost -= 2.5;
                }
                out.push(Candidate {
                    cost,
                    from: p,
                    to: q,
                    leave: if end || meet { d } else { inward },
                    arrive: if crossing_q {
                        (-d.0, -d.1)
                    } else {
                        left(ground.dir(j))
                    },
                });
            }
        }
        out
    }

    /// Dead ends of the roads there already.
    fn dead_ends(&self) -> Vec<Point> {
        (self.draft.tips.iter())
            .filter(|&&t| self.draft.net.out_lanes(t).len() == 1)
            .map(|&t| self.draft.node(t))
            .collect()
    }

    fn shapes(&mut self, c: &Candidate, cut: &Cut) -> Vec<Shape> {
        let len = dist(c.from, c.to);
        let line = |control| Shape {
            a: c.from,
            b: c.to,
            control,
        };
        let d = towards(c.from, c.to);
        match cut.way {
            Way::Straight => vec![line(None)],
            Way::Bent(share) => {
                let by = 2.0 * share * len * (self.rng.unit() * 2.0 - 1.0);
                // A bend nobody would see is a straight street.
                if by.abs() < 3.0 {
                    return vec![line(None)];
                }
                let at = self.rng.range(0.4, 0.6);
                vec![line(Some(off(lerp(c.from, c.to, at), left(d), by)))]
            }
            Way::Smooth => {
                let sway = |w: &mut Self| cut.sway * (w.rng.unit() * 2.0 - 1.0);
                let (a, b) = (sway(self), sway(self));
                let arm = 0.28 * len;
                let c1 = off(off(c.from, c.leave, arm), left(d), a);
                let c2 = off(off(c.to, c.arrive, arm), left(d), b);
                let aside = |p: Point| cross(d, (p.0 - c.from.0, p.1 - c.from.1)).abs();
                if aside(c1).max(aside(c2)) < 4.0 {
                    return vec![line(None)];
                }
                let middle = lerp(c1, c2, 0.5);
                vec![
                    Shape {
                        a: c.from,
                        control: Some(c1),
                        b: middle,
                    },
                    Shape {
                        a: middle,
                        control: Some(c2),
                        b: c.to,
                    },
                ]
            }
        }
    }

    /// Whether `f` is much larger than one block, for shapes that need room.
    pub(super) fn roomy(&self, f: &Frame) -> bool {
        f.short > 1.5 * self.kind.depth
    }
}

pub(super) fn line_of(pieces: &[Shape]) -> Vec<Point> {
    let mut line: Vec<Point> = pieces.first().map(|s| s.a).into_iter().collect();
    line.extend(
        pieces
            .iter()
            .flat_map(|s| s.segments().map(|(_, _, _, q)| q)),
    );
    line
}

pub(super) fn same(a: Rect, b: Rect) -> bool {
    (0..4).all(|i| (a[i] - b[i]).abs() < 0.5)
}
