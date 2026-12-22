//! How near the river a place is (ADR 0074): what makes the riverside worth something.
use super::Land;
use crate::geometry::Point;

/// Land value on the bank gains this, as a share of full value, fading to nothing over
/// `SHORE_REACH_M` metres.
const SHORE_BOOST: f32 = 0.15;
const SHORE_REACH_M: f32 = 128.0;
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
    fn edges(&self) -> impl Iterator<Item = (Point, Point)> + '_ {
        self.rings
            .iter()
            .flat_map(|r| r.iter().zip(r.iter().cycle().skip(1)))
            .map(|(&a, &b)| (a, b))
    }

    /// Whether a pump here draws from the river.
    pub(crate) fn feeds_pump(&self, p: Point) -> bool {
        self.in_river(p)
            || self
                .edges()
                .any(|(a, b)| to_segment(p, a, b) <= PUMP_REACH_M)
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
        let mut away: Vec<f32> = (0..cols * rows)
            .map(|i| match self.in_river(centre(i % cols, i / cols)) {
                true => 0.0,
                false => SHORE_REACH_M,
            })
            .collect();
        for (a, b) in self.edges() {
            let range = |v: f32, w: f32, from: f32, n: u32| {
                let first = ((v.min(w) - SHORE_REACH_M - from) / cell).floor().max(0.0);
                let last = ((v.max(w) + SHORE_REACH_M - from) / cell).ceil().max(0.0);
                first as u32..(last as u32).min(n)
            };
            for r in range(a.1, b.1, origin.1, rows) {
                for c in range(a.0, b.0, origin.0, cols) {
                    let d = &mut away[(r * cols + c) as usize];
                    *d = d.min(to_segment(centre(c, r), a, b));
                }
            }
        }
        away.into_iter()
            .map(|d| SHORE_BOOST * (1.0 - d / SHORE_REACH_M))
            .collect()
    }
}
