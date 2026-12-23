//! Cutting a block into lots along its roads (ADR 0018).

use std::collections::BTreeSet;

use super::grouping;
use super::{
    Blocks, LotPlan, MAX_GAP_AREA, MIN_LOT_AREA, ROAD_HALF_WIDTH, Rect, contains_rect, cross,
    intersects, left_of, sub, unit,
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

/// `ring` without spikes and repeated points.
fn despike(mut ring: Vec<Point>) -> Vec<Point> {
    let mut i = 0;
    let mut since = 0;
    while ring.len() > 3 && since < ring.len() {
        let n = ring.len();
        let (p, c, q) = (ring[(i + n - 1) % n], ring[i % n], ring[(i + 1) % n]);
        let (a, b) = (sub(p, c), sub(q, c));
        let (la, lb) = (a.0.hypot(a.1), b.0.hypot(b.1));
        let sharp = la * lb < 1e-9
            || ((a.0 * b.0 + a.1 * b.1) > SPIKE_COS * la * lb
                && cross(a, b).abs() / 2.0 < SPIKE_AREA);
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
        let stretches = if even {
            self.even_stretches(&lanes, &flanks)
        } else {
            self.stretches(i, &lanes, frame.as_ref(), site.seed)
        };
        let mut lots: Vec<Piece> = Vec::new();
        let mut slivers: Vec<Piece> = Vec::new();
        for on_lane in stretches.chunk_by(|a, b| a.lane == b.lane) {
            let lane = on_lane[0].lane;
            let road = lane / 2;
            let len = self.road_len(road);
            let mut marks: Vec<f32> = (on_lane.iter())
                .flat_map(|s| [s.span.0, s.span.1, s.reach.0, s.reach.1])
                .filter(|&s| s > 0.0 && s < len)
                .collect();
            marks.sort_by(f32::total_cmp);
            let offsets = if on_lane.iter().all(|s| s.land.is_some()) {
                Vec::new()
            } else {
                self.offsets(lane, &rivals, &marks, &flanks)
            };
            for s in on_lane {
                // Nothing fronts a bridge (ADR 0074).
                let (front, _) = self.point_at(road, (s.span.0 + s.span.1) / 2.0);
                if ground.needs_bridge(front) {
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
                        span: s.span,
                        ring,
                        rect,
                        cells: Vec::new(),
                        part: s.part,
                        roll: s.roll,
                    };
                    if big {
                        lots.push(piece);
                    } else {
                        slivers.push(piece);
                    }
                }
            }
        }
        // Small pieces join a lot, retrying those that only touch other small pieces. When
        // none can join, the biggest left (such as a whole tiny block) becomes a lot itself.
        while !slivers.is_empty() {
            let before = slivers.len();
            slivers.retain(|s| !join(&mut lots, &s.ring));
            if slivers.len() == before {
                let big = (0..slivers.len())
                    .max_by(|&a, &b| {
                        poly::area(&slivers[a].ring).total_cmp(&poly::area(&slivers[b].ring))
                    })
                    .unwrap_or(0);
                lots.push(slivers.remove(big));
            }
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
            let outline = despike(p.ring.iter().map(|&q| poly::to_point(q)).collect());
            p.cells = grid
                .cells_in(p.rect)
                .filter(|&c| poly::contains(&outline, grid.centre(c)) && claimed.insert(c))
                .collect();
            p.cells.sort_unstable();
            p.ring = poly::ring(outline);
        }
        lots
    }

    /// Block `i`'s land off the roads: its outline without road strips, the blocks inside
    /// it and the river.
    pub(super) fn land(&self, i: usize, roads: &[RoadId], ground: &Land) -> Vec<Ring> {
        let outline = poly::ring(self.outline(i).iter().copied());
        let mut clip: Vec<Ring> = self
            .nested(i)
            .into_iter()
            .map(|j| poly::ring(self.outline(j).iter().copied()))
            .collect();
        clip.extend_from_slice(ground.river_in(self.rect[i]));
        // Just under half a road, so cells exactly `ROAD_HALF_WIDTH` away stay on the land.
        let h = ROAD_HALF_WIDTH - 0.01;
        for &r in roads {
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
