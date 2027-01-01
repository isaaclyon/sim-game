//! Splitting a strip of land zoned for townhouses into one narrow lot per house (ADR 0076).

use super::{Blocks, LOT_WIDTH, LotPlan, dist, left_of, lerp, sub, unit};
use crate::geometry::{Point, project};
use crate::lot::{LotId, Lots};
use crate::poly::{self, Ring};
use crate::road::RoadId;
use crate::zone::{Zone, ZoneGrid};

use super::lots::{CutSite, Piece};

/// From the road's centre line to a townhouse's front wall, metres: room for the pavement of any
/// road class, a front area and the stoop.
pub(crate) const ROW_SETBACK: f32 = 9.5;
/// Front wall to back wall, metres.
pub(crate) const ROW_DEPTH: f32 = 15.0;
/// Width of a townhouse a strip is divided for, metres.
const HOUSE_WIDTH: f32 = 5.6;
/// A house keeps this far from the centre line of a street beside it: clear of its pavement.
const SIDE_CLEAR: f32 = 6.6;
/// A house needs at least this much depth behind its front, metres; shallower ground at the end
/// of a strip is left as its yard.
const MIN_DEPTH: usize = 8;
/// Metres between the samples that measure where houses fit along a strip.
const STEP: f32 = 0.5;
/// Long enough to reach past any lot, metres.
const FAR: f32 = 300.0;

/// A strip of a block as it is cut before neighbours join or townhouses split it.
pub(crate) struct Strip {
    /// Its zone cells, ascending.
    pub cells: Vec<u32>,
    /// Cut now, it would become a row of townhouse lots.
    pub row: bool,
}

/// Zoned for townhouses, and at most half unzoned. A strip that is also partly zoned for
/// something else stays whole, so what grows there still fits.
fn wants_row(p: &Piece, grid: &ZoneGrid) -> bool {
    let count = |zone: Zone| p.cells.iter().filter(|&&c| grid.zone(c) == zone).count();
    let (homes, open) = (count(Zone::Townhouse), count(Zone::None));
    homes > 0 && homes + open == p.cells.len() && homes >= open
}

impl Blocks {
    /// Splits strips into townhouse lots where they are free and zoned for them, and wherever
    /// they were split before, so a recut finds the same lots.
    pub(super) fn split_rows(
        &self,
        pieces: Vec<Piece>,
        roads: &[RoadId],
        grid: &ZoneGrid,
        lots: &Lots,
    ) -> Vec<Piece> {
        let mut out = Vec::with_capacity(pieces.len());
        for p in pieces {
            let mut owners: Vec<_> = p.cells.iter().map(|&c| lots.owner(c)).collect();
            owners.dedup();
            let free = owners.iter().all(Option::is_none);
            let shared = !free && owners.len() > 1;
            if !(shared || free && wants_row(&p, grid)) {
                out.push(p);
                continue;
            }
            let mut row = self.row(&p, roads, grid);
            if shared {
                self.keep_cells(&p, &mut row, grid, lots);
            }
            let stands = |q: &Piece| lots.matching(&self.lot_plan(q)).is_some();
            if free || row.iter().any(stands) {
                out.extend(row);
            } else {
                out.push(p);
            }
        }
        out
    }

    /// The strips of block `i`, for telling whether its lots still suit their zone.
    pub(crate) fn strips(&self, i: usize, site: CutSite) -> Vec<Strip> {
        let roads = self.roads_near(self.rect[i]);
        let grid = site.zones;
        self.pieces(i, &roads, site)
            .into_iter()
            .map(|p| Strip {
                row: wants_row(&p, grid) && self.row(&p, &roads, grid).len() > 1,
                cells: p.cells,
            })
            .collect()
    }

    /// `lot` of block `i` as a row of townhouse lots (ADR 0109); empty if it is not a strip or several.
    pub(crate) fn split_lot(&self, i: usize, lot: LotId, site: CutSite) -> Vec<LotPlan> {
        let roads = self.roads_near(self.rect[i]);
        let mut own = self.pieces(i, &roads, site);
        own.retain(|p| !p.cells.is_empty());
        own.retain(|p| p.cells.iter().all(|&c| site.lots.owner(c) == Some(lot)));
        let Some(mut piece) = own.pop() else {
            return Vec::new();
        };
        // The lot as it stands, which may be several strips (ADR 0043).
        for p in own {
            piece.span = (piece.span.0.min(p.span.0), piece.span.1.max(p.span.1));
        }
        piece.ring = poly::ring(site.lots.parcel(lot).iter().copied());
        piece.rect = poly::bounds(&piece.ring);
        piece.cells = site.lots.cells(lot).to_vec();
        (self.row(&piece, &roads, site.zones).iter())
            .map(|p| self.lot_plan(p))
            .collect()
    }

    /// `piece` divided into lots of one house each, along lines square to the road. Every house
    /// gets the same ground, so one beside a side street or in a mitred corner is wider.
    fn row(&self, piece: &Piece, roads: &[RoadId], grid: &ZoneGrid) -> Vec<Piece> {
        let whole = |p: &Piece| {
            vec![Piece {
                road: p.road,
                left: p.left,
                span: p.span,
                ring: p.ring.clone(),
                rect: p.rect,
                cells: p.cells.clone(),
                part: p.part,
                roll: p.roll,
                from_end: p.from_end,
            }]
        };
        let ground = self.house_ground(piece, roads);
        let zoned = (piece.cells.iter()).filter(|&&c| grid.zone(c) != Zone::None);
        let zoned = zoned.count();
        let total: f32 = ground.iter().map(|g| g.1).sum();
        let count = ((total / (HOUSE_WIDTH * ROW_DEPTH)).round() as usize).min(zoned);
        if count < 2 {
            let mut one = whole(piece);
            if let [first, .., last] = ground[..] {
                one[0].span = (first.0, last.0 + STEP);
            }
            return one;
        }
        // Where along the road each house starts, and where the last one ends.
        let mut at = vec![ground[0].0];
        let mut sum = 0.0;
        for &(s, area) in &ground {
            while at.len() < count && sum + area >= total * at.len() as f32 / count as f32 {
                let share = (total * at.len() as f32 / count as f32 - sum) / area;
                at.push(s + share * STEP);
            }
            sum += area;
        }
        at.push(ground[ground.len() - 1].0 + STEP);

        let mut cells = self
            .share_cells(piece, &piece.cells, count, grid)
            .into_iter();
        let mut rest = piece.ring.clone();
        let mut out = Vec::with_capacity(count);
        for k in 0..count {
            let ring = if k + 1 == count {
                std::mem::take(&mut rest)
            } else {
                let before = self.before(piece, at[k + 1]);
                let one = |mut areas: Vec<poly::Area>| {
                    (areas.len() == 1 && areas[0].len() == 1).then(|| areas[0].remove(0))
                };
                let part = one(poly::intersect(
                    std::slice::from_ref(&rest),
                    std::slice::from_ref(&before),
                ));
                let left = one(poly::subtract(&[rest], &[before]));
                let (Some(part), Some(left)) = (part, left) else {
                    return whole(piece);
                };
                rest = left;
                part
            };
            out.push(Piece {
                road: piece.road,
                left: piece.left,
                span: (at[k], at[k + 1]),
                rect: poly::bounds(&ring),
                ring,
                cells: cells.next().unwrap_or_default(),
                part: piece.part,
                roll: piece.roll,
                from_end: piece.from_end,
            });
        }
        out
    }

    /// Shares `cells` out to `count` houses in order along the road, since a house is narrower
    /// than a cell. Each gets more zoned cells than unzoned ones, so a strip painted only in
    /// part still grows a whole row; unzoned cells past that stay without a lot.
    fn share_cells(
        &self,
        piece: &Piece,
        cells: &[u32],
        count: usize,
        grid: &ZoneGrid,
    ) -> Vec<Vec<u32>> {
        let (mid, along) = self.smooth_at(piece.road, (piece.span.0 + piece.span.1) / 2.0);
        let place = |c: u32| {
            let d = sub(grid.centre(c), mid);
            // To 5 cm, so rounding does not order cells level with each other.
            let s = ((d.0 * along.0 + d.1 * along.1) * 20.0).round() as i32;
            if piece.from_end { -s } else { s }
        };
        let mut cells = cells.to_vec();
        cells.sort_by_key(|&c| (place(c), c));
        let (zoned, open): (Vec<u32>, Vec<u32>) =
            (cells.into_iter()).partition(|&c| grid.zone(c) != Zone::None);
        let part = |n: usize, k: usize| k * n / count..(k + 1) * n / count;
        let mut shares: Vec<Vec<u32>> = (0..count)
            .map(|k| {
                let mut own = zoned[part(zoned.len(), k)].to_vec();
                let room = own.len().saturating_sub(1);
                own.extend(open[part(open.len(), k)].iter().take(room));
                own.sort_unstable();
                own
            })
            .collect();
        if piece.from_end {
            shares.reverse();
        }
        shares
    }

    /// Gives houses that already have a lot its cells back, whatever has been painted since, and
    /// shares the free ones out to the rest.
    fn keep_cells(&self, piece: &Piece, row: &mut [Piece], grid: &ZoneGrid, lots: &Lots) {
        let mut owners: Vec<_> = (piece.cells.iter())
            .filter_map(|&c| lots.owner(c))
            .collect();
        owners.sort_unstable();
        owners.dedup();
        let mut fresh = Vec::new();
        for (k, q) in row.iter_mut().enumerate() {
            let front = self.point_at(q.road, (q.span.0 + q.span.1) / 2.0).0;
            let same = |&&l: &&u32| {
                let at = (lots.front_x[l as usize], lots.front_y[l as usize]);
                lots.road[l as usize] == q.road && dist(at, front) < 0.5
            };
            match owners.iter().find(same) {
                Some(&l) => q.cells = lots.cells(l).to_vec(),
                None => fresh.push(k),
            }
        }
        let free: Vec<u32> = (piece.cells.iter().copied())
            .filter(|&c| lots.owner(c).is_none())
            .collect();
        let shares = self.share_cells(piece, &free, fresh.len().max(1), grid);
        for (k, cells) in fresh.into_iter().zip(shares) {
            row[k].cells = cells;
        }
    }

    /// Per `STEP` along the road, where it starts and the ground there that a house could
    /// stand on, square metres; from the first such step to the last.
    fn house_ground(&self, piece: &Piece, roads: &[RoadId]) -> Vec<(f32, f32)> {
        let ring: Vec<Point> = piece.ring.iter().map(|&q| poly::to_point(q)).collect();
        // Corner pieces that joined the strip reach past its stretch of road.
        let reach = 2.0 * LOT_WIDTH;
        let (from, to) = (
            (piece.span.0 - reach).max(0.0),
            (piece.span.1 + reach).min(self.road_len(piece.road)),
        );
        let clear = |p: Point| {
            roads.iter().filter(|&&r| r != piece.road).all(|&r| {
                self.road_points(r)
                    .windows(2)
                    .all(|w| dist(lerp(w[0], w[1], project(w[0], w[1], p)), p) >= SIDE_CLEAR)
            })
        };
        // Counted from the stretch's own start or end, so a road split elsewhere cuts the same lots.
        let base = if piece.from_end {
            piece.span.1
        } else {
            piece.span.0
        };
        let first = ((from - base) / STEP).ceil() as i32;
        let last = ((to - base) / STEP).floor() as i32;
        let mut out: Vec<(f32, f32)> = (first..last)
            .map(|k| {
                let s = base + k as f32 * STEP;
                let (p, back) = self.back_from(piece, s + STEP / 2.0);
                let deep = (0..ROW_DEPTH as u32)
                    .filter(|&d| {
                        let d = ROW_SETBACK + d as f32 + 0.5;
                        let q = (p.0 + back.0 * d, p.1 + back.1 * d);
                        poly::contains(&ring, q) && clear(q)
                    })
                    .count();
                (
                    s,
                    if deep < MIN_DEPTH {
                        0.0
                    } else {
                        deep as f32 * STEP
                    },
                )
            })
            .collect();
        while out.last().is_some_and(|g| g.1 == 0.0) {
            out.pop();
        }
        let bare = out.iter().take_while(|g| g.1 == 0.0).count();
        out.drain(..bare);
        out
    }

    /// The land before the line square to `piece`'s road, `s` metres along it.
    fn before(&self, piece: &Piece, s: f32) -> Ring {
        let (p, d) = self.smooth_at(piece.road, s);
        let n = left_of(d);
        let at = |x: f32, y: f32| (p.0 + d.0 * x + n.0 * y, p.1 + d.1 * x + n.1 * y);
        poly::ring([at(-FAR, -FAR), at(0.0, -FAR), at(0.0, FAR), at(-FAR, FAR)])
    }

    /// The point `s` metres along `piece`'s road and the unit direction from it into the lot.
    fn back_from(&self, piece: &Piece, s: f32) -> (Point, Point) {
        let (p, d) = self.smooth_at(piece.road, s);
        (p, if piece.left { left_of(d) } else { (d.1, -d.0) })
    }

    /// As `point_at`, with a direction that turns gradually along a curve.
    fn smooth_at(&self, road: RoadId, s: f32) -> (Point, Point) {
        const REACH: f32 = 2.0;
        let len = self.road_len(road);
        let ahead = self.point_at(road, (s + REACH).min(len)).0;
        let behind = self.point_at(road, (s - REACH).max(0.0)).0;
        (self.point_at(road, s).0, unit(sub(ahead, behind)))
    }

    /// The lot a finished piece becomes.
    pub(super) fn lot_plan(&self, p: &Piece) -> LotPlan {
        let (s0, s1) = p.span;
        let (front, dir) = self.point_at(p.road, (s0 + s1) / 2.0);
        // Facing the road: right of travel for lots on its left, and vice versa.
        let facing = if p.left {
            (dir.1, -dir.0)
        } else {
            (-dir.1, dir.0)
        };
        LotPlan {
            road: p.road,
            front,
            facing,
            frontage: s1 - s0,
            outline: p.ring.iter().map(|&q| poly::to_point(q)).collect(),
            cells: p.cells.clone(),
        }
    }
}
