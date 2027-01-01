//! Grids that bend to the land's past (ADR 0113). A lattice point beside an old lane or field edge
//! slides onto it, so the street through it follows the line while it runs close and roughly the same way,
//! and the next one takes it over. That gives a grid its kinks where the land has some.

use std::collections::BTreeMap;

use super::Lattice;
use super::sliver::SLIVER;
use crate::geometry::Point;
use crate::past::Past;
use crate::road::RoadNetwork;
use crate::snap::{self, Join};

/// The farthest a point slides each way, as a share of a block.
const MOST: f32 = 0.28;

/// Where each lattice point ends up.
pub(super) fn points(
    net: &RoadNetwork,
    past: &Past,
    lattice: &Lattice,
) -> BTreeMap<(i32, i32), Point> {
    // Two streets side by side may slide towards each other, and must not come too close for lots.
    let most = (MOST * lattice.cell).min(0.45 * (lattice.cell - SLIVER));
    let (u, v) = (lattice.axis, (-lattice.axis.1, lattice.axis.0));
    let bend = |p: Point| {
        if !lattice.bend || most < 1.0 || !matches!(snap::snap_end(net, p.0, p.1).join, Join::New) {
            return p;
        }
        let by = |way| past.slide(p, way, most).unwrap_or(0.0);
        let (x, y) = (by(u), by(v));
        (p.0 + u.0 * x + v.0 * y, p.1 + u.1 * x + v.1 * y)
    };
    let (cols, rows) = (lattice.cols, lattice.rows);
    (cols.min(0)..=cols.max(0))
        .flat_map(|i| (rows.min(0)..=rows.max(0)).map(move |j| (i, j)))
        .map(|(i, j)| {
            let p = lattice.point(i, j);
            // The first corner stays where it was clicked.
            ((i, j), if (i, j) == (0, 0) { p } else { bend(p) })
        })
        .collect()
}
