//! Cutting a block into lots along its roads (ADR 0018).

use std::collections::BTreeSet;

use super::grouping;
use super::layout::MIN_STRIP;
use super::{
    Blocks, LOT_REACH, LotPlan, MAX_GAP_AREA, MIN_LOT_AREA, ROAD_HALF_WIDTH, Rect, contains_rect,
    cross, intersects, left_of, sub, unit, west_first,
};
use crate::geometry::Point;
use crate::land::Land;
use crate::lot::{LotId, Lots};
use crate::poly::{self, Ring};
use crate::road::{LaneId, RoadId};
use crate::zone::ZoneGrid;

/// Outline corners sharper than this cosine (about 10°) cutting off less than `SPIKE_AREA`
/// square metres are spikes: hair-thin strips where two lots' back lines nearly agree.
const SPIKE_COS: f32 = 0.985;
const SPIKE_AREA: f32 = 2.0;
/// Cosine of the largest turn, 30°, between pieces of one straight block side.
pub(super) const STRAIGHT_COS: f32 = 0.866;
/// Cosine of the largest turn away from 90°, 30°, at a corner of a rectangle-like block.
pub(super) const RIGHT_COS: f32 = 0.5;

/// A lot being cut, with its outline still on the polygon grid.
pub(super) struct Piece {
    pub(super) road: RoadId,
    pub(super) left: bool,
    /// The stretch of road the lot fronts, metres from the road's start.
    pub(super) span: (f32, f32),
    pub(super) ring: Ring,
    pub(super) rect: Rect,
    pub(super) cells: Vec<u32>,
    /// `Stretch::part`.
    pub(super) part: usize,
    /// Its own random number (`Stretch::roll`).
    pub(super) roll: u64,
    /// Its row of houses is measured from the span's end. Only for even strips, whose rows were
    /// measured from where the road was drawn from.
    pub(super) from_end: bool,
}

/// What decides how a block is cut, besides its streets.
#[derive(Clone, Copy)]
pub(crate) struct CutSite<'a> {
    pub zones: &'a ZoneGrid,
    pub land: &'a Land,
    pub lots: &'a Lots,
    pub seed: u64,
}

/// Joins `piece` to the lot of `lots` it shares the longest edge with, if any; false if none.
fn join(lots: &mut [Piece], piece: &Ring) -> bool {
    let pr = poly::bounds(piece);
    let mut best: Option<(f32, usize, Ring)> = None;
    for (j, p) in lots.iter().enumerate() {
        if !intersects(p.rect, pr) {
            continue;
        }
        let mut joined = poly::union(std::slice::from_ref(&p.ring), std::slice::from_ref(piece));
        // One piece with no hole: a piece wrapping around another lot can't join this one.
        if joined.len() != 1 || joined[0].len() != 1 {
            continue;
        }
        let ring = joined[0].swap_remove(0);
        let shared =
            (poly::perimeter(&p.ring) + poly::perimeter(piece) - poly::perimeter(&ring)) / 2.0;
        if shared > 0.1 && best.as_ref().is_none_or(|b| shared > b.0) {
            best = Some((shared, j, ring));
        }
    }
    let Some((_, j, ring)) = best else {
        return false;
    };
    lots[j].rect = poly::bounds(&ring);
    lots[j].ring = ring;
    true
}

/// `ring` without repeated points and corners sharper than `cos` that cut off less than `most`
/// square metres.
fn despike(mut ring: Vec<Point>, cos: f32, most: f32) -> Vec<Point> {
    let mut i = 0;
    let mut since = 0;
    while ring.len() > 3 && since < ring.len() {
        let n = ring.len();
        let (p, c, q) = (ring[(i + n - 1) % n], ring[i % n], ring[(i + 1) % n]);
        let (a, b) = (sub(p, c), sub(q, c));
        let (la, lb) = (a.0.hypot(a.1), b.0.hypot(b.1));
        let sharp = la * lb < 1e-9
            || ((a.0 * b.0 + a.1 * b.1) > cos * la * lb && cross(a, b).abs() / 2.0 < most);
        if sharp {
            ring.remove(i % n);
            i = (i + n - 2) % (n - 1);
            since = 0;
        } else {
            i = (i + 1) % n;
            since += 1;
        }
    }
    ring
}

/// The longer dry end of a strip of road `span` whose middle is over the river, to the metre.
fn dry_part(span: (f32, f32), dry: impl Fn(f32) -> bool) -> Option<(f32, f32)> {
    let steps = (span.1 - span.0) as u32;
    let run = |from: f32, way: f32| {
        let n = (0..=steps).take_while(|&k| dry(from + way * k as f32));
        n.last().unwrap_or(0) as f32
    };
    let (start, end) = (run(span.0, 1.0), run(span.1, -1.0));
    let part = if start >= end {
        (span.0, span.0 + start)
    } else {
        (span.1 - end, span.1)
    };
    (part.1 > part.0).then_some(part)
}

/// A cut lot's outline: `ring` without spikes, never crossing itself.
pub(super) fn tidy(ring: &Ring) -> Ring {
    /// Edges shorter than these, metres, can hide the tip of a long thin tail from `despike`.
    const SPECKS: [f32; 3] = [0.1, 0.5, 1.5];
    /// Cosine of the sharpest corner left alone, about 4°.
    const NEEDLE_COS: f32 = 0.998;
    let needle = |o: &[Point]| {
        let n = o.len();
        (0..n).any(|i| {
            let a = unit(sub(o[(i + n - 1) % n], o[i]));
            let b = unit(sub(o[(i + 1) % n], o[i]));
            a.0 * b.0 + a.1 * b.1 > NEEDLE_COS
        })
    };
    let parts = |o: &[Point]| poly::union(&[poly::ring(o.iter().copied())], &[]);
    /// Square metres a needle that is left at the end may take with it.
    const NEEDLE_AREA: f32 = 20.0;
    let outline = ring.iter().map(|&q| poly::to_point(q)).collect();
    let mut outline = despike(outline, SPIKE_COS, SPIKE_AREA);
    for speck in SPECKS {
        if !needle(&outline) && parts(&outline).len() == 1 {
            return poly::ring(outline);
        }
        let mut less = outline.clone();
        let near = |a: Point, b: Point| (b.0 - a.0).hypot(b.1 - a.1) < speck;
        less.dedup_by(|b, a| near(*a, *b));
        while less.len() > 3 && near(less[less.len() - 1], less[0]) {
            less.pop();
        }
        less = despike(less, SPIKE_COS, SPIKE_AREA);
        if less.len() < 3 {
            break;
        }
        outline = less;
    }
    if needle(&outline) {
        outline = despike(outline, NEEDLE_COS, NEEDLE_AREA);
    }
    (parts(&outline).into_iter().map(|mut a| a.swap_remove(0)))
        .max_by(|a, b| poly::area(a).total_cmp(&poly::area(b)))
        .unwrap_or_else(|| poly::ring(outline))
}

/// How many of `ids` are strips joined together, or parts of one.
fn fitting(strips: &[Piece], ids: &[LotId], lots: &Lots) -> usize {
    /// Square metres of a strip or a lot that may lie outside the other.
    const LOOSE: f32 = 3.0;
    let fits = |&&lot: &&LotId| {
        let own = [poly::ring(lots.parcel(lot).iter().copied())];
        let (rect, all) = (poly::bounds(&own[0]), poly::area(&own[0]));
        strips.iter().filter(|p| intersects(p.rect, rect)).all(|p| {
            let shared = poly::total(&poly::intersect(&own, std::slice::from_ref(&p.ring)));
            shared <= LOOSE || shared >= all.min(poly::area(&p.ring)) - LOOSE
        })
    };
    ids.iter().filter(fits).count()
}

impl Blocks {
    /// Cuts block `i` into lots (ADR 0018): each strip of `stretches` runs back from its road to
    /// half way to the road behind (at most `LOT_REACH`), divided from its neighbours along
    /// corner bisectors and clipped to the land off the roads. Earlier lots keep land later
    /// ones would overlap. Slivers join the lot they share the longest edge with.
    pub(crate) fn cut(&self, i: usize, site: CutSite) -> Vec<LotPlan> {
        let roads = self.roads_near(self.rect[i]);
        let pieces = self.pieces(i, &roads, site);
        let pieces = self.split_rows(pieces, &roads, site.zones, site.lots);
        grouping::coalesce(pieces, site.zones, site.lots)
            .iter()
            .map(|p| self.lot_plan(p))
            .collect()
    }

    /// The strips `cut` starts from, each with its cells, before any join or split. A block whose
    /// lots were cut before blocks varied (ADR 0090) keeps the even strips they came from.
    pub(super) fn pieces(&self, i: usize, roads: &[RoadId], site: CutSite) -> Vec<Piece> {
        self.fitting_pieces(i, roads, site).0
    }

    /// Whether block `i` keeps the even strips blocks had before they varied.
    pub(crate) fn is_even(&self, i: usize, site: CutSite) -> bool {
        self.fitting_pieces(i, &self.roads_near(self.rect[i]), site)
            .1
    }

    fn fitting_pieces(&self, i: usize, roads: &[RoadId], site: CutSite) -> (Vec<Piece>, bool) {
        let varied = self.strip_pieces(i, roads, site, false);
        let mut lots: Vec<LotId> = (varied.iter().flat_map(|p| &p.cells))
            .filter_map(|&c| site.lots.owner(c))
            .collect();
        lots.sort_unstable();
        lots.dedup();
        let fits = fitting(&varied, &lots, site.lots);
        if fits == lots.len() {
            return (varied, false);
        }
        let even = self.strip_pieces(i, roads, site, true);
        if fitting(&even, &lots, site.lots) > fits {
            (even, true)
        } else {
            (varied, false)
        }
    }

    /// The strips of block `i`, varied or `even`.
    fn strip_pieces(&self, i: usize, roads: &[RoadId], site: CutSite, even: bool) -> Vec<Piece> {
        let (grid, ground) = (site.zones, site.land);
        let rect = self.rect[i];
        let land = self.land(i, roads, ground);
        if land.is_empty() {
            return Vec::new();
        }
        let mut lanes = self.ring_lanes(i).to_vec();
        for (probe, face) in &self.outer {
            let pr = [probe.0, probe.1, probe.0, probe.1];
            if contains_rect(rect, pr, 0.0) && self.at(*probe) == Some(i) {
                lanes.extend(face);
            }
        }
        lanes.sort_unstable();
        lanes.dedup();
        let frame = self.frame(i);
        let flanks: Vec<LaneId> = frame.as_ref().map_or(Vec::new(), |f| {
            [&f.sides[f.flank][..], &f.sides[f.flank + 2][..]].concat()
        });
        // Lots facing the fronts reach back to the facing front, past the flank roads and
        // roads beyond the block's corners.
        let rivals: Vec<RoadId> = if flanks.is_empty() {
            roads.to_vec()
        } else {
            let mut r: Vec<RoadId> = lanes
                .iter()
                .filter(|l| !flanks.contains(l))
                .map(|l| l / 2)
                .collect();
            r.dedup();
            r
        };
        // The widest four-sided blocks leave a strip a few metres wide down the middle that is out
        // of reach, too narrow to be the block's interior.
        let reach = if flanks.is_empty() || even {
            LOT_REACH
        } else {
            LOT_REACH + ROAD_HALF_WIDTH
        };
        let stretches = if even {
            self.even_stretches(&lanes, &flanks)
        } else {
            self.stretches(i, &lanes, frame.as_ref(), site.seed)
        };
        let mut lots: Vec<Piece> = Vec::new();
        let mut slivers: Vec<Piece> = Vec::new();
        let mut bank: Vec<Ring> = Vec::new();
        for on_lane in stretches.chunk_by(|a, b| a.lane == b.lane) {
            let lane = on_lane[0].lane;
            let road = lane / 2;
            if self.unfaced[road as usize] {
                continue;
            }
            let len = self.road_len(road);
            let mut marks: Vec<f32> = (on_lane.iter())
                .flat_map(|s| [s.span.0, s.span.1, s.reach.0, s.reach.1])
                .filter(|&s| s > 0.0 && s < len)
                .collect();
            marks.sort_by(f32::total_cmp);
            let offsets = if on_lane.iter().all(|s| s.land.is_some()) {
                Vec::new()
            } else {
                self.offsets(lane, &rivals, &marks, &flanks, reach)
            };
            for s in on_lane {
                // Nothing fronts a bridge (ADR 0074): a strip at the bank is cut off there.
                let dry = |s: f32| !ground.needs_bridge(self.point_at(road, s).0);
                let mut span = s.span;
                let mut fronts = dry((span.0 + span.1) / 2.0);
                if !fronts && !even {
                    if let Some(bank) = dry_part(span, dry) {
                        fronts = bank.1 - bank.0 >= MIN_STRIP;
                        span = bank;
                    } else {
                        continue;
                    }
                } else if !fronts {
                    continue;
                }
                let ribbon = match &s.land {
                    Some(land) => poly::ring(land.iter().copied()),
                    None => self.ribbon(lane, s.reach, &offsets, &flanks),
                };
                let rr = poly::bounds(&ribbon);
                let mut pieces = poly::intersect(&[ribbon], &land);
                let near: Vec<Ring> = lots
                    .iter()
                    .map(|p| &p.ring)
                    .chain(slivers.iter().map(|p| &p.ring))
                    .filter(|r| intersects(poly::bounds(r), rr))
                    .cloned()
                    .collect();
                if !near.is_empty() && !pieces.is_empty() {
                    let flat: Vec<Ring> = pieces.into_iter().flatten().collect();
                    pieces = poly::subtract(&flat, &near);
                }
                for mut piece in pieces {
                    let ring = piece.swap_remove(0);
                    let big = poly::area(&ring) >= MIN_LOT_AREA;
                    let rect = poly::bounds(&ring);
                    let piece = Piece {
                        road,
                        left: lane.is_multiple_of(2),
                        span,
                        ring,
                        rect,
                        cells: Vec::new(),
                        part: s.part,
                        roll: s.roll,
                        from_end: even && self.turned[road as usize],
                    };
                    if !fronts {
                        bank.push(piece.ring);
                    } else if big {
                        lots.push(piece);
                    } else {
                        slivers.push(piece);
                    }
                }
            }
        }
        // Small pieces join a lot, retrying those that only touch other small pieces. When
        // none can join, the biggest left (such as a whole tiny block) becomes a lot itself,
        // unless nothing could stand on it.
        while !slivers.is_empty() {
            let before = slivers.len();
            slivers.retain(|s| !join(&mut lots, &s.ring));
            if slivers.len() == before {
                let big = (0..slivers.len())
                    .max_by(|&a, &b| {
                        poly::area(&slivers[a].ring).total_cmp(&poly::area(&slivers[b].ring))
                    })
                    .unwrap_or(0);
                let sliver = slivers.remove(big);
                if even || lots.is_empty() || poly::area(&sliver.ring) >= MIN_LOT_AREA / 2.0 {
                    lots.push(sliver);
                }
            }
        }
        // Too little street at the bank for a lot: the land goes with a neighbour's, if any.
        for ring in &bank {
            join(&mut lots, ring);
        }
        // Gaps the lots leave, such as inside curves, join a lot too unless they are big
        // enough to be the block's interior.
        let all: Vec<Ring> = lots.iter().map(|p| p.ring.clone()).collect();
        for gap in poly::subtract(&land, &all) {
            if gap.len() == 1 && poly::area(&gap[0]) < MAX_GAP_AREA {
                join(&mut lots, &gap[0]);
            }
        }
        let mut claimed = BTreeSet::new();
        for p in &mut lots {
            p.ring = tidy(&p.ring);
            let outline: Vec<Point> = p.ring.iter().map(|&q| poly::to_point(q)).collect();
            p.cells = grid
                .cells_in(p.rect)
                .filter(|&c| poly::contains(&outline, grid.centre(c)) && claimed.insert(c))
                .collect();
            p.cells.sort_unstable();
        }
        lots
    }

    /// Block `i`'s land off the roads: its outline without road strips, the blocks inside
    /// it and the river.
    pub(super) fn land(&self, i: usize, roads: &[RoadId], ground: &Land) -> Vec<Ring> {
        // From its western corner, and the roads below in order of place: where the clipping's
        // rounding falls can depend on either.
        let mut outline = self.outline(i).to_vec();
        let first = (1..outline.len()).fold(0, |a, b| {
            if west_first(outline[b], outline[a]) {
                b
            } else {
                a
            }
        });
        outline.rotate_left(first);
        let outline = poly::ring(outline);
        let mut roads = roads.to_vec();
        let ends = |r: RoadId| (self.lane_start(2 * r), self.lane_start(2 * r + 1));
        roads.sort_by(|&a, &b| {
            let ((a0, a1), (b0, b1)) = (ends(a), ends(b));
            (a0.0.total_cmp(&b0.0).then(a0.1.total_cmp(&b0.1)))
                .then(a1.0.total_cmp(&b1.0).then(a1.1.total_cmp(&b1.1)))
        });
        let mut clip: Vec<Ring> = self
            .nested(i)
            .into_iter()
            .map(|j| poly::ring(self.outline(j).iter().copied()))
            .collect();
        clip.extend_from_slice(ground.river_in(self.rect[i]));
        clip.extend(ground.rail.rings_in(self.rect[i]));
        // Just under half a road, so cells exactly `ROAD_HALF_WIDTH` away stay on the land.
        let h = ROAD_HALF_WIDTH - 0.01;
        for r in roads {
            for w in self.road_points(r).windows(2) {
                let d = unit(sub(w[1], w[0]));
                let n = left_of(d);
                let (a, b) = (
                    (w[0].0 - d.0 * h, w[0].1 - d.1 * h),
                    (w[1].0 + d.0 * h, w[1].1 + d.1 * h),
                );
                clip.push(poly::ring([
                    (a.0 - n.0 * h, a.1 - n.1 * h),
                    (b.0 - n.0 * h, b.1 - n.1 * h),
                    (b.0 + n.0 * h, b.1 + n.1 * h),
                    (a.0 + n.0 * h, a.1 + n.1 * h),
                ]));
            }
        }
        poly::subtract(&[outline], &clip)
            .into_iter()
            .flatten()
            .collect()
    }
}
