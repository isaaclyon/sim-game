//! Old lanes and field edges catch the cursor as a road's guide lines do (ADR 0111).

use super::{Line, project, unit};
use crate::geometry::{Point, dist};
use crate::past::Past;
use crate::road::RoadNetwork;
use crate::snap::{self, Join, SNAP_RADIUS};

pub(super) enum Caught {
    Corner(Point),
    Line(Line),
    Nothing,
}

pub(super) fn catch(
    net: &RoadNetwork,
    past: &Past,
    anchor: Option<Point>,
    cursor: Point,
    reach: f32,
) -> Caught {
    // Not the corner the road starts from, nor one a road is joined at.
    let free = |p: &Point| {
        anchor.is_none_or(|a| dist(a, *p) > reach.max(SNAP_RADIUS))
            && matches!(snap::snap_end(net, p.0, p.1).join, Join::New)
    };
    if let Some(corner) = past.corner(cursor, reach).filter(free) {
        return Caught::Corner(corner);
    }
    let Some(([a, b], off)) = past.piece(cursor, reach) else {
        return Caught::Nothing;
    };
    let line = Line {
        origin: a,
        dir: unit((b.0 - a.0, b.1 - a.1)),
        off,
        reach,
    };
    // A road that starts on it keeps to it.
    let on = anchor.is_some_and(|a| dist(a, project(line, a)) < 1.0);
    Caught::Line(Line {
        off: if on { 0.0 } else { off },
        ..line
    })
}
