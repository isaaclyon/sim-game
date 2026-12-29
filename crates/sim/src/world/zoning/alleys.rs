//! Cutting blocks too deep to reach from their edges with alleys and connector streets
//! (ADR 0016), on the city's roads or on a copy to see what a zoning drag would cut.

use crate::block::{self, Blocks, Cell, LOT_REACH, MIN_DEEP_CELLS, Rect};
use crate::geometry::Shape;
use crate::land::Land;
use crate::road::{RoadClass, RoadId, RoadNetwork};
use crate::snap;
use crate::world::crosswalk::Crosswalks;
use crate::world::short_blocks;
use crate::world::sites::{Ground, Sites};
use crate::zone::{Zone, ZoneGrid};

/// Rounds of alley cuts one zoning command may make; each round can halve a deep block.
const ALLEY_ROUNDS: u32 = 6;

/// What was cut.
#[derive(Default)]
pub(super) struct Cuts {
    /// Bounds of the blocks divided.
    pub divided: Vec<Rect>,
    pub roads: Vec<Shape>,
}

/// Block `b`'s cells out of the river, where nothing can be zoned (ADR 0074).
pub(super) fn dry_cells(blocks: &Blocks, b: usize, zones: &ZoneGrid, land: &Land) -> Vec<Cell> {
    let mut cells = blocks.cells(b, zones);
    cells.retain(|c| !land.unbuildable(c.at));
    cells
}

/// Cuts blocks near `rect` that have enough zoned cells out of a road's reach, some of them
/// just `changed`, with alleys or connector streets; then the pieces, for a few rounds. `split`
/// hears of each road split. A cut over any of `kept`'s river or placed pieces is left out (ADR 0085). `blocks` must be current and may be out of date afterwards.
pub(super) fn cut(
    roads: &mut RoadNetwork,
    blocks: &mut Blocks,
    zones: &ZoneGrid,
    kept: (&Land, &Sites, &Crosswalks),
    rect: Rect,
    changed: &[u32],
    mut split: impl FnMut(RoadId, RoadId),
) -> Cuts {
    let (land, sites, crossings) = kept;
    let mut out = Cuts::default();
    let mut cut: Vec<Rect> = Vec::new();
    for round in 0..ALLEY_ROUNDS {
        if round > 0 {
            roads.rebuild_adjacency();
            *blocks = Blocks::find(roads);
        }
        let mut plans = Vec::new();
        for b in 0..blocks.len() {
            let br = blocks.rect(b);
            let eligible = if round == 0 {
                block::intersects(br, rect)
            } else {
                cut.iter().any(|&r| block::contains_rect(r, br, 0.5))
            };
            if !eligible {
                continue;
            }
            let cells = dry_cells(blocks, b, zones, land);
            let deep: Vec<u32> = cells
                .iter()
                .filter(|c| c.dist > LOT_REACH && zones.zone(c.index) != Zone::None)
                .map(|c| c.index)
                .collect();
            if deep.len() < MIN_DEEP_CELLS
                || (round == 0 && !deep.iter().any(|c| changed.binary_search(c).is_ok()))
            {
                continue;
            }
            plans.push((br, blocks.cuts(b, &cells, zones)));
        }
        cut.clear();
        for (br, options) in plans {
            for (shape, alley) in options {
                let class = if alley {
                    RoadClass::Alley
                } else {
                    RoadClass::Street
                };
                let Some(plan) = snap::plan(roads, shape, None) else {
                    continue;
                };
                // Nobody asked for the roads zoning adds, so they never cost a bridge.
                if land.refuses(roads, &plan).is_some() || land.bridged(roads, &plan) {
                    continue;
                }
                if !crossings.clear_cut(roads, &plan, class)
                    || !sites.under(&Ground::of(roads, &plan, class)).is_empty()
                    || !short_blocks::of_plan(roads, &plan, class).is_empty()
                {
                    continue;
                }
                snap::apply(roads, &plan, class, &mut split);
                out.roads.extend(&plan.legs);
                if round == 0 {
                    out.divided.push(br);
                }
                cut.push(br);
                break;
            }
        }
        if cut.is_empty() {
            break;
        }
    }
    out
}
