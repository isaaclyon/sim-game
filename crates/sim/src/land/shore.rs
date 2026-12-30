//! How near the river a place is (ADR 0074): what makes the riverside worth something.
use super::Land;
use crate::geometry::{Point, dist, lerp, project};

/// Land value on the bank gains this, as a share of full value, fading to nothing over
/// `SHORE_REACH_M` metres.
const SHORE_BOOST: f32 = 0.15;
const SHORE_REACH_M: f32 = 128.0;
/// The same by the sea.
const SEA_BOOST: f32 = 0.22;
const SEA_REACH_M: f32 = 224.0;
/// The sea is this deep, and so no river, this near its shore, metres.
pub(super) const OFFSHORE_M: f32 = 60.0;
/// A boost from here on is worth naming on a home's card.
pub(crate) const SHORE_NOTABLE: f32 = 0.03;
/// A pump this near the river draws from it.
const PUMP_REACH_M: f32 = 60.0;

fn to_segment(p: Point, a: Point, b: Point) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len2 = dx * dx + dy * dy;
    let along = (p.0 - a.0) * dx + (p.1 - a.1) * dy;
    let t = if len2 > 0.0 {
        (along / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let (x, y) = (p.0 - a.0 - dx * t, p.1 - a.1 - dy * t);
    (x * x + y * y).sqrt()
}

impl Land {
    fn banks(&self) -> impl Iterator<Item = (Point, Point)> + '_ {
        self.rings
            .iter()
            .flat_map(|r| r.iter().zip(r.iter().cycle().skip(1)))
            .map(|(&a, &b)| (a, b))
    }

    /// Whether a pump here draws from the river. The sea is salt.
    pub(crate) fn feeds_pump(&self, p: Point) -> bool {
        let river = self.in_river(p) && !self.sea_within(p, OFFSHORE_M);
        river
            || self
                .banks()
                .any(|(a, b)| to_segment(p, a, b) <= PUMP_REACH_M && !self.is_seashore(a, b))
    }

    /// Whether this piece of bank is on the sea.
    fn is_seashore(&self, a: Point, b: Point) -> bool {
        self.sea_within(lerp(a, b, 0.5), OFFSHORE_M)
    }

    /// The point of the sea's sandy shore nearest `p`, within `reach` metres, and the way inland from
    /// it, evened out over `half` metres to both sides. No beach lies on rock (ADR 0107).
    pub(crate) fn seashore(&self, p: Point, reach: f32, half: f32) -> Option<(Point, Point)> {
        let near = |a: Point, b: Point| lerp(a, b, project(a, b, p));
        let pieces = self.rings.iter().enumerate().flat_map(|(r, ring)| {
            (0..ring.len()).map(move |k| (r, k, ring[k], ring[(k + 1) % ring.len()]))
        });
        let (_, on) = pieces
            .map(|(r, k, a, b)| (dist(p, near(a, b)), near(a, b), (r, k, a, b)))
            .filter(|&(d, _, (r, k, a, b))| {
                d <= reach && self.is_seashore(a, b) && self.sandy(r, k)
            })
            .map(|(d, on, _)| (d, on))
            .min_by(|a, b| a.0.total_cmp(&b.0))?;
        // Banks run with the water on their left.
        let (x, y) = self
            .banks()
            .filter(|&(a, b)| to_segment(on, a, b) <= half)
            .fold((0.0, 0.0), |(x, y), (a, b)| (x + b.1 - a.1, y + a.0 - b.0));
        let l = (x * x + y * y).sqrt();
        (l > 0.0).then(|| (on, (x / l, y / l)))
    }

    /// Whether the shore of the sea is within `reach` metres.
    pub(crate) fn by_the_sea(&self, p: Point, reach: f32) -> bool {
        self.sea_within(p, reach + OFFSHORE_M)
            && self
                .banks()
                .any(|(a, b)| to_segment(p, a, b) <= reach && self.is_seashore(a, b))
    }

    /// What the river adds to the land value of each cell of a row-major grid of `cols` by
    /// `rows` squares `cell` metres wide with a corner at `origin`; empty on a flat map.
    pub(crate) fn shore_boost(&self, origin: Point, cell: f32, [cols, rows]: [u32; 2]) -> Vec<f32> {
        if self.is_flat() {
            return Vec::new();
        }
        let centre = |c: u32, r: u32| {
            (
                origin.0 + (c as f32 + 0.5) * cell,
                origin.1 + (r as f32 + 0.5) * cell,
            )
        };
        let mut out: Vec<f32> = (0..cols * rows)
            .map(|i| match self.in_river(centre(i % cols, i / cols)) {
                true => SHORE_BOOST,
                false => 0.0,
            })
            .collect();
        for (a, b) in self.banks() {
            let (boost, reach) = match self.is_seashore(a, b) {
                true => (SEA_BOOST, SEA_REACH_M),
                false => (SHORE_BOOST, SHORE_REACH_M),
            };
            let range = |v: f32, w: f32, from: f32, n: u32| {
                let first = ((v.min(w) - reach - from) / cell).floor().max(0.0);
                let last = ((v.max(w) + reach - from) / cell).ceil().max(0.0);
                first as u32..(last as u32).min(n)
            };
            for r in range(a.1, b.1, origin.1, rows) {
                for c in range(a.0, b.0, origin.0, cols) {
                    let d = to_segment(centre(c, r), a, b);
                    let v = &mut out[(r * cols + c) as usize];
                    *v = v.max(boost * (1.0 - d / reach));
                }
            }
        }
        out
    }
}
