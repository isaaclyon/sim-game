//! Where a station fits on the line, and what makes way for it (ADR 0120).

use super::World;
use super::stations::{APART_M, FROM_END_M, MOST, RAIL_STATION_COST, SNAP_M, TownStation};
use crate::block::Rect;
use crate::frontage::{frontage, taken};
use crate::geometry::{Point, dist};
use crate::poly;
use crate::power::Footprint;
use crate::rail::{FORECOURT, FROM_PLATFORM, HALF, PLATFORM, PLATFORM_WIDE, Station};
use crate::road::RoadClass;
use crate::zone::Zone;

impl World {
    /// Where a station for the cursor at `p` stands: on its side of the line.
    fn rail_station_spot(&self, p: Point) -> Option<Station> {
        let rail = &self.land.rail;
        rail.station()?;
        let near = rail.nearest(p).filter(|n| n.away <= SNAP_M)?;
        let (on, u) = rail.point(near.at);
        let left = u.0 * (p.1 - on.1) - u.1 * (p.0 - on.0) >= 0.0;
        Some(Station { at: near.at, left })
    }

    /// The ground of its two platforms as one band.
    fn platforms(&self, s: Station) -> Vec<[Point; 4]> {
        const PIECES: u32 = 6;
        let point = |k: u32| {
            let along = (k as f32 / PIECES as f32 * 2.0 - 1.0) * PLATFORM;
            self.land.rail.point(s.at + along).0
        };
        (0..PIECES)
            .map(|k| {
                let (a, b) = (point(k), point(k + 1));
                band(a, b, HALF + PLATFORM_WIDE)
            })
            .collect()
    }

    /// Why no station fits: 0 it does, 2 too near another or the line's end, 3 a road is in the way,
    /// 4 the land, 5 another piece, 6 money. 1 is no railway near.
    pub(super) fn rail_station_refusal(&self, s: Station) -> u8 {
        let rail = &self.land.rail;
        let apart = |at: f32| (at - s.at).abs() < APART_M;
        if rail.stations().any(|other| apart(other.at))
            || s.at < FROM_END_M
            || s.at > rail.length() - FROM_END_M
        {
            return 2;
        }
        let at = rail.building_of(s);
        let strips = self.platforms(s);
        let corners = || strips.iter().flatten().copied().chain(at.ring());
        if corners().any(|p| self.land.off_map(p)) {
            return 2;
        }
        if strips.iter().any(|ring| self.land.wets(ring)) || self.land.blocked_ring(&at.ring()) {
            return 4;
        }
        let clear = PLATFORM + FROM_PLATFORM + taken(RoadClass::Main);
        let crossed = |on: f32| (on - s.at).abs() < clear;
        let on_road = |p: Point| {
            frontage(&self.roads, p, SNAP_M).is_some_and(|f| dist(f.on, p) < f.kerb - 0.05)
        };
        if (self.railway.crossings.iter()).any(|c| crossed(c.on_line))
            || strips.iter().flatten().any(|&p| on_road(p))
            || !self.spot_fits(at, false) && self.spot_free(at)
        {
            return 3;
        }
        if !self.spot_free(at) || strips.iter().any(|r| self.sites().on_ring(r)) {
            return 5;
        }
        if self.can_afford(RAIL_STATION_COST) {
            0
        } else {
            6
        }
    }

    pub(in crate::world) fn place_rail_station(&mut self, x: f32, y: f32) -> bool {
        let Some(s) = self.rail_station_spot((x, y)) else {
            return false;
        };
        if self.railway.service.towns.len() >= MOST || self.rail_station_refusal(s) != 0 {
            return false;
        }
        self.treasury.balance -= RAIL_STATION_COST;
        self.add_rail_station(s);
        true
    }

    /// Where a recorded station stood, if one fits there again. Money is the caller's.
    pub(in crate::world) fn rail_station_again(&self, at: Footprint) -> Option<Station> {
        let s = self.rail_station_spot(at.centre)?;
        let why = self.rail_station_refusal(s);
        (matches!(why, 0 | 6) && self.railway.service.towns.len() < MOST).then_some(s)
    }

    pub(in crate::world) fn add_rail_station(&mut self, s: Station) {
        self.railway.service.towns.push(TownStation {
            at: s.at,
            left: s.left,
            opened: self.totals.tick,
            closed: None,
        });
        self.place_stations();
        // Nothing stands on the platforms, by the building or before its door, and no lot is there.
        let at = self.land.rail.building_of(s);
        let far = |m: f32| (at.centre.0 + at.front.0 * m, at.centre.1 + at.front.1 * m);
        let mut rings = self.platforms(s);
        rings.push(band(far(-at.half), far(at.half + FORECOURT), at.half + 3.0));
        let hits = |ring: &[Point]| rings.iter().any(|r| overlap(r, ring));
        self.clear_buildings(hits);
        let bounds = rings
            .iter()
            .flatten()
            .fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b: Rect, p| {
                [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)]
            });
        let cells: Vec<u32> = (self.zones.cells_in(bounds))
            .filter(|&c| {
                rings
                    .iter()
                    .any(|r| poly::contains(r, self.zones.centre(c)))
            })
            .collect();
        let changed = self.zones.set(&cells, Zone::None);
        if !changed.is_empty() {
            self.after_zoning(bounds, &changed);
        }
        self.refresh_upkeep();
    }

    /// Reason code (`rail_station_refusal`), then the closed footprint of the building and the platforms.
    /// Nothing but the code where no railway is near.
    pub fn write_rail_station_preview(&self, x: f32, y: f32, out: &mut Vec<f32>) {
        out.clear();
        let Some(s) = self.rail_station_spot((x, y)) else {
            out.push(1.0);
            return;
        };
        out.push(f32::from(self.rail_station_refusal(s)));
        out.extend(self.station_outline(s).iter().flat_map(|p| [p.0, p.1]));
    }

    /// Round the platforms and the building, closed.
    fn station_outline(&self, s: Station) -> Vec<Point> {
        let rail = &self.land.rail;
        let b = rail.building_of(s);
        let side = if s.left { 1.0 } else { -1.0 };
        let at = |along: f32, off: f32| {
            let (p, u) = rail.point(s.at + along);
            (p.0 - u.1 * off * side, p.1 + u.0 * off * side)
        };
        let edge = HALF + PLATFORM_WIDE;
        let back = dist(rail.point(s.at).0, b.centre) + b.half;
        let mut out = vec![
            at(-PLATFORM, -edge),
            at(PLATFORM, -edge),
            at(PLATFORM, edge),
            at(b.half, edge),
            at(b.half, back),
            at(-b.half, back),
            at(-b.half, edge),
            at(-PLATFORM, edge),
        ];
        out.push(out[0]);
        out
    }
}

/// The rectangle `half` wide to either side of the line from `a` to `b`.
fn band(a: Point, b: Point, half: f32) -> [Point; 4] {
    let length = dist(a, b).max(1e-3);
    let (x, y) = ((b.0 - a.0) / length * half, (b.1 - a.1) / length * half);
    [
        (a.0 + y, a.1 - x),
        (b.0 + y, b.1 - x),
        (b.0 - y, b.1 + x),
        (a.0 - y, a.1 + x),
    ]
}

fn overlap(a: &[Point], b: &[Point]) -> bool {
    let [a, b] = [a, b].map(|r| [poly::ring(r.iter().copied())]);
    let [p, q] = [&a, &b].map(|r| poly::bounds(&r[0]));
    crate::block::intersects(p, q) && poly::total(&poly::intersect(&a, &b)) > 0.05
}
