//! The kinds of map a new city can start on (ADR 0080), and making the land of each from a seed.

use super::canvas::Canvas;
use super::{check, coasts, courses, river, slopes};
use crate::block::Rect;
use crate::rng::{Rng, mix};

/// What water a map has. The numbers are the page's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum MapKind {
    Flat = 0,
    /// One river past the middle (ADR 0074).
    River = 1,
    /// The same, twice as wide.
    WideRiver = 2,
    /// A river that splits round islands, the middle on the biggest.
    Delta = 3,
    /// Two rivers that meet, the middle on the point between them.
    Confluence = 4,
    /// A river round three sides of the middle, with islands in it.
    RiverBend = 5,
    /// The first kind of river in a valley, with hills on either side (ADR 0100).
    Hills = 6,
    /// The sea along one side (ADR 0101).
    Coast = 7,
    /// The middle on a bay with an island in it, and a river that comes out beside it.
    Bay = 8,
    /// A bay with hills behind it.
    HillyCoast = 9,
    /// The sea on three sides.
    Peninsula = 10,
}

impl MapKind {
    pub const ALL: [Self; 11] = [
        Self::Flat,
        Self::River,
        Self::WideRiver,
        Self::Delta,
        Self::Confluence,
        Self::RiverBend,
        Self::Hills,
        Self::Coast,
        Self::Bay,
        Self::HillyCoast,
        Self::Peninsula,
    ];

    pub fn from_u8(v: u8) -> Option<Self> {
        Self::ALL.get(usize::from(v)).copied()
    }
}

/// How often a seed may try for land that `check` passes. Each try strays less from the plain
/// shape of its kind, and the last not at all; the tests check that one.
pub(super) const TRIES: u32 = 12;

/// Heights in centimetres on a `cols` × `rows` grid from the corner of `bounds`.
pub(super) fn heights(kind: MapKind, seed: u64, bounds: Rect, cols: u32, rows: u32) -> Vec<i16> {
    match kind {
        MapKind::Flat => Vec::new(),
        MapKind::River => river::heights(seed, bounds, cols, rows, &river::PLAIN),
        MapKind::WideRiver => river::heights(seed, bounds, cols, rows, &river::WIDE),
        MapKind::Hills => {
            let mut out = river::heights(seed, bounds, cols, rows, &river::PLAIN);
            slopes::raise(seed, &mut out, cols, rows);
            out
        }
        _ => {
            // Only a map much smaller than the game's can fail them all: it keeps the last.
            for k in 0..TRIES {
                let (mut heights, pieces) = attempt(kind, seed, k, bounds, cols, rows);
                if k + 1 == TRIES || check::playable(&heights, cols, rows, pieces).is_ok() {
                    if kind == MapKind::HillyCoast {
                        slopes::raise(seed, &mut heights, cols, rows);
                    }
                    return heights;
                }
            }
            unreachable!("the last try returns")
        }
    }
}

/// Try `k` of a seed, and how many pieces of land it should have.
pub(super) fn attempt(
    kind: MapKind,
    seed: u64,
    k: u32,
    bounds: Rect,
    cols: u32,
    rows: u32,
) -> (Vec<i16>, usize) {
    // A stream of its own for each kind and try: the land must not shift what the seed does in
    // the town.
    let stream = 0x6d61_7073 + ((kind as u64) << 32) + (u64::from(k) << 40);
    let mut rng = Rng::new(mix(seed, stream));
    let loose = 1.0 - k as f32 / (TRIES - 1) as f32;
    let plan = match kind {
        MapKind::Delta => courses::delta(&mut rng, loose),
        MapKind::Confluence => courses::confluence(&mut rng, loose),
        MapKind::Coast => coasts::open(&mut rng, loose),
        MapKind::Bay => coasts::bay(&mut rng, loose),
        MapKind::HillyCoast => coasts::cove(&mut rng, loose),
        MapKind::Peninsula => coasts::peninsula(&mut rng, loose),
        _ => courses::bend(&mut rng, loose),
    };
    let mut canvas = Canvas::new(bounds, cols, rows, rng.below(8));
    if let Some((coast, behind)) = &plan.sea {
        canvas.sea(coast, behind);
    }
    for course in &plan.rivers {
        canvas.river(course);
    }
    for course in &plan.islands {
        canvas.island(course);
    }
    (canvas.heights(), plan.pieces)
}
