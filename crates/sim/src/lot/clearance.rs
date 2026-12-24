//! ADR 0079. Keep the saved parcels for recutting and matching. Derive their usable ground
//! from all nearby road samples, not just frontage roads: even a dead end can reach a yard.
use super::{Lots, Rect, ZoneGrid};
use crate::block::intersects;
use crate::frontage::{kerb, road_band, street_band};
use crate::geometry::{Point, Shape, dist};
use crate::poly::{self, Ring};
use crate::road::RoadNetwork;

fn bands(roads: &RoadNetwork) -> impl Iterator<Item = (Rect, Ring)> + '_ {
    roads.active_roads().flat_map(|r| {
        let width = kerb(roads.road_class(r));
        roads.shape(r).segments().map(move |(_, a, _, b)| {
            let band = street_band(a, b, width);
            (poly::bounds(&band), band)
        })
    })
}

/// The bands of a road of `shape`, `width` metres to each side, as it is drawn: where it meets
/// others at a junction it stops there, and does not reach across to what is on the far side.
pub(crate) fn drawn_bands(roads: &RoadNetwork, shape: Shape, width: f32) -> Vec<(Rect, Ring)> {
    let joins = |p: Point| {
        let at = |n| dist((roads.node_x[n as usize], roads.node_y[n as usize]), p) < 0.1;
        let ends = |r| <[_; 2]>::from(roads.road_ends(r)).map(at);
        roads.active_roads().flat_map(ends).filter(|&e| e).count() > 2
    };
    with_caps(shape, width, [!joins(shape.a), !joins(shape.b)])
}

fn with_caps(shape: Shape, width: f32, caps: [bool; 2]) -> Vec<(Rect, Ring)> {
    let pieces: Vec<_> = shape.segments().collect();
    let last = pieces.len() - 1;
    (pieces.into_iter().enumerate())
        .map(|(i, (_, a, _, b))| {
            let band = road_band(a, b, width, [i > 0 || caps[0], i < last || caps[1]]);
            (poly::bounds(&band), band)
        })
        .collect()
}

/// The street bands meeting an area, by left edge.
pub(crate) struct Streets {
    bands: Vec<(Rect, Ring)>,
    /// The widest band's extent in x.
    span: f32,
}

impl Streets {
    pub(crate) fn near(roads: &RoadNetwork, rect: Rect) -> Self {
        Self::sorted(bands(roads).filter(|(b, _)| intersects(*b, rect)).collect())
    }

    fn sorted(mut bands: Vec<(Rect, Ring)>) -> Self {
        bands.sort_by(|(a, _), (b, _)| a[0].total_cmp(&b[0]));
        let span = bands.iter().map(|(b, _)| b[2] - b[0]).fold(0., f32::max);
        Self { bands, span }
    }

    /// Every road as it is drawn, for what a road may demolish.
    pub(crate) fn drawn(roads: &RoadNetwork) -> Self {
        // Count ends once for the whole city; testing every endpoint against all roads is quadratic.
        let mut degree = vec![0usize; roads.node_count()];
        let ends = |r| <[_; 2]>::from(roads.road_ends(r));
        for n in roads.active_roads().flat_map(ends) {
            degree[n as usize] += 1;
        }
        let all = |r| {
            let caps = ends(r).map(|n| degree[n as usize] <= 2);
            with_caps(roads.shape(r), kerb(roads.road_class(r)), caps)
        };
        Self::sorted(roads.active_roads().flat_map(all).collect())
    }

    /// Whether the streets are on `ring`.
    pub(crate) fn on(&self, ring: &[(f32, f32)]) -> bool {
        let ring = [poly::ring(ring.iter().copied())];
        let rect = poly::bounds(&ring[0]);
        let start = (self.bands).partition_point(|(b, _)| b[0] + self.span < rect[0]);
        let end = self.bands.partition_point(|(b, _)| b[0] <= rect[2]);
        self.bands[start..end.max(start)].iter().any(|(b, band)| {
            intersects(*b, rect)
                && poly::total(&poly::intersect(&ring, std::slice::from_ref(band))) > 0.5
        })
    }

    pub(crate) fn cover(&self, p: (f32, f32)) -> bool {
        let start = (self.bands).partition_point(|(b, _)| b[0] + self.span < p.0);
        let end = self.bands.partition_point(|(b, _)| b[0] <= p.0);
        self.bands[start..end.max(start)].iter().any(|(b, band)| {
            p.0 <= b[2] && (b[1]..=b[3]).contains(&p.1) && poly::inside_grid(band, p)
        })
    }

    /// What is left of `ring` between the streets, holes left out.
    pub(crate) fn clip(&self, ring: &[(f32, f32)]) -> Vec<Vec<(f32, f32)>> {
        let ring = poly::ring(ring.iter().copied());
        if ring.len() < 3 {
            return Vec::new();
        }
        let rect = poly::bounds(&ring);
        let nearby: Vec<Ring> = (self.bands.iter())
            .filter(|(b, _)| intersects(rect, *b))
            .map(|(_, band)| band.clone())
            .collect();
        poly::subtract(&[ring], &nearby)
            .into_iter()
            .filter_map(|area| Some(area.first()?.iter().map(|&p| poly::to_point(p)).collect()))
            .collect()
    }
}

/// `ring`, counter-clockwise, without the needles a road leaves where it cuts a parcel at a slant.
/// Only cuts ground off, so the rest still keeps clear of the road.
fn unspike(mut ring: Vec<Point>) -> Vec<Point> {
    /// Cosine of the sharpest corner left alone, about 4°.
    const NEEDLE_COS: f32 = 0.998;
    /// Edges shorter than this, metres, can hide the tip of a needle.
    const SHORT: f32 = 0.1;
    /// Square metres a corner may take with it. A whole lot can be a wedge.
    const MOST: f32 = 20.0;
    let cross =
        |a: Point, b: Point, c: Point| (b.0 - a.0) * (c.1 - b.1) - (b.1 - a.1) * (c.0 - b.0);
    let needle = |ring: &[Point], i: usize| {
        let n = ring.len();
        let at = |k: usize| ring[(i + k) % n];
        let c = at(0);
        let far = |p: &Point| dist(*p, c) > SHORT;
        let (Some(p), Some(q)) = (
            (1..n).map(|k| at(n - k)).find(far),
            (1..n).map(at).find(far),
        ) else {
            return true;
        };
        let along = (p.0 - c.0) * (q.0 - c.0) + (p.1 - c.1) * (q.1 - c.1);
        // Two points within a centimetre are one corner.
        let twice = dist(c, at(1)).min(dist(c, at(n - 1))) < 0.01;
        let sharp =
            along > NEEDLE_COS * dist(p, c) * dist(q, c) && cross(p, c, q).abs() / 2.0 < MOST;
        cross(at(n - 1), c, at(1)) >= 0.0 && (twice || sharp)
    };
    // Cutting a long needle back can cross the points along it, so take what is inside both, and
    // look again at what that leaves.
    for _ in 0..3 {
        let whole = poly::ring(ring.iter().copied());
        let points = ring.len();
        while ring.len() > 3
            && let Some(i) = (0..ring.len()).find(|&i| needle(&ring, i))
        {
            ring.remove(i);
        }
        if ring.len() == points {
            break;
        }
        let left = poly::intersect(&[poly::ring(ring.iter().copied())], &[whole]);
        let best =
            (left.into_iter()).max_by(|a, b| poly::area(&a[0]).total_cmp(&poly::area(&b[0])));
        let Some(mut best) = best else { break };
        ring = best
            .swap_remove(0)
            .into_iter()
            .map(poly::to_point)
            .collect();
    }
    ring
}

impl Lots {
    pub(crate) fn fit(&mut self, roads: &RoadNetwork) -> bool {
        if self.is_empty() {
            return false;
        }
        // Index bands by left edge, so a lot need not scan the city's entire network.
        let mut roads: Vec<_> = bands(roads).collect();
        roads.sort_by(|(a, _), (b, _)| a[0].total_cmp(&b[0]));
        let span = roads.iter().map(|(b, _)| b[2] - b[0]).fold(0., f32::max);
        let mut sites = vec![Vec::new(); self.len()];
        for l in self.active_lots() {
            let land = poly::ring(self.parcel(l).iter().copied());
            if land.len() < 3 {
                continue;
            }
            let rect = poly::bounds(&land);
            let start = roads.partition_point(|(b, _)| b[0] + span < rect[0]);
            let end = roads.partition_point(|(b, _)| b[0] <= rect[2]);
            let nearby: Vec<_> = roads[start..end]
                .iter()
                .filter(|(b, _)| intersects(rect, *b))
                .map(|(_, r)| r.clone())
                .collect();
            let best = poly::subtract(&[land], &nearby)
                .into_iter()
                .filter(|a| a.len() == 1)
                .max_by(|a, b| poly::area(&a[0]).total_cmp(&poly::area(&b[0])));
            if let Some(mut area) = best {
                let ring = area.remove(0).into_iter().map(poly::to_point).collect();
                sites[l as usize] = unspike(ring);
            }
        }
        let changed = sites != self.usable;
        self.usable = sites;
        changed
    }
}

/// The paint under roads is still there when a class narrows or a road goes away.
pub(crate) fn visible(roads: &RoadNetwork, zones: &ZoneGrid) -> Vec<u8> {
    let mut cells = zones.cells.clone();
    if zones.any_zoned() {
        for (rect, band) in bands(roads) {
            for c in zones.cells_in(rect) {
                if cells[c as usize] != 0 && poly::inside_grid(&band, zones.centre(c)) {
                    cells[c as usize] = 0;
                }
            }
        }
    }
    cells
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn needles_go_and_notches_stay() {
        let square = [(0.0, 0.0), (30.0, 0.0), (30.0, 30.0), (0.0, 30.0)];
        assert_eq!(unspike(square.to_vec()), square);
        // A needle off one side, sharp or with a blunt tip a few centimetres wide.
        let mut sharp = square.to_vec();
        sharp.splice(2..2, [(30.0, 14.0), (50.0, 14.1), (30.0, 14.2)]);
        let mut blunt = square.to_vec();
        blunt.splice(
            2..2,
            [(30.0, 14.0), (50.0, 14.1), (50.0, 14.15), (30.0, 14.3)],
        );
        for ring in [sharp, blunt] {
            let left = unspike(ring);
            assert!(left.iter().all(|p| p.0 <= 30.0), "{left:?}");
            assert!(square.iter().all(|p| left.contains(p)), "{left:?}");
        }
        // The road's side of a cut is never given back.
        let mut notch = square.to_vec();
        notch.splice(2..2, [(30.0, 14.0), (10.0, 14.1), (30.0, 14.2)]);
        assert!(unspike(notch).contains(&(10.0, 14.1)));
    }
}
