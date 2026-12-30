//! The grids the land is worked out on: the whole landscape round the map coarsely first, then the
//! map and a margin again on ever finer ones, so what crosses the map's edge is made in one piece.

use super::super::LAND_CELL;

/// One pass over a grid.
pub(super) struct Pass {
    /// How far past the map, and how far apart its points are, metres.
    pub past: f32,
    pub cell: f32,
    pub rounds: u32,
    pub time: f32,
    pub luck: f32,
    /// As in `Bent`.
    pub push: f32,
}

const fn pass(past: f32, cell: f32, rounds: u32, time: f32, luck: f32, push: f32) -> Pass {
    Pass {
        past,
        cell,
        rounds,
        time,
        luck,
        push,
    }
}

pub(super) const PASSES: [Pass; 5] = [
    pass(22_000.0, 256.0, 60, 1.0, 0.9, 2.4),
    pass(11_000.0, 128.0, 20, 1.0, 0.9, 2.4),
    pass(6_500.0, 64.0, 20, 1.0, 0.9, 2.4),
    pass(2_800.0, 32.0, 12, 1.0, 0.6, 2.4),
    // Its points are the map's.
    pass(640.0, LAND_CELL, 7, 0.7, 0.4, 0.0),
];
/// Enough of them for a picture of the map, or for scenery round a level one: the same valleys,
/// less finely.
pub(super) const ROUGH: usize = 3;
