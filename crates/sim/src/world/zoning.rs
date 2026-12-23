//! Zoning commands and the alleys and lots that follow them.

use std::collections::{BTreeMap, BTreeSet};

use super::World;
use crate::block::{self, Blocks, CutSite, Rect};
use crate::geometry::Point;
use crate::lot::{LotId, Lots};
use crate::poly;
use crate::road::RoadId;
use crate::zone::Zone;

mod alleys;
mod sweep;

/// Which blocks a lot update looks at, by bounding box.
#[derive(Clone, Copy)]
pub(super) enum Scope<'a> {
    /// Blocks meeting this area: after a player's edit.
    Near(Rect),
    /// Blocks inside one of these blocks' bounds: the pieces of blocks just divided by alleys.
    Inside(&'a [Rect]),
}

impl Scope<'_> {
    fn has(&self, block: Rect) -> bool {
        match self {
            Scope::Near(area) => block::intersects(block, *area),
            Scope::Inside(blocks) => blocks.iter().any(|&b| block::contains_rect(b, block, 0.5)),
        }
    }
}

impl World {
    /// Sets the cells of the block containing `(x, y)`. See ADR 0016.
    pub(super) fn fill_block(&mut self, x: f32, y: f32, zone: Zone) -> bool {
        if !x.is_finite() || !y.is_finite() {
            return false;
        }
        self.refresh_blocks();
        let Some(b) = self.blocks.at((x, y)) else {
            return false;
        };
        let cells: Vec<u32> = alleys::dry_cells(&self.blocks, b, &self.zones, &self.land)
            .iter()
            .map(|c| c.index)
            .collect();
        let changed = self.zones.set(&cells, zone);
        if changed.is_empty() {
            return false;
        }
        self.after_zoning(self.blocks.rect(b), &changed);
        true
    }

    /// Sets the dry cells in the rectangle with these corners.
    pub(super) fn paint_zone(&mut self, ax: f32, ay: f32, bx: f32, by: f32, zone: Zone) -> bool {
        let land = &self.land;
        let changed = (self.zones).paint_where(ax, ay, bx, by, zone, |p| !land.in_river(p));
        if !changed.is_empty() {
            self.after_zoning([ax.min(bx), ay.min(by), ax.max(bx), ay.max(by)], &changed);
        }
        !changed.is_empty()
    }

    /// After a zoning command changed cells: alleys for deep blocks, then lots for newly zoned
    /// blocks. `changed` holds the cells whose zone changed, ascending; `rect` bounds them.
    pub(super) fn after_zoning(&mut self, rect: Rect, changed: &[u32]) {
        let (divided, split) = self.add_alleys(rect, changed);
        if !divided.is_empty() {
            // Lots across the street from an alley keep their ids; the road they front was
            // only split, so they move to the piece in front of them.
            self.refresh_blocks();
            follow_splits(&mut self.lots, &self.blocks, &split);
            self.update_lots(Scope::Inside(&divided), true);
        }
        self.update_lots(Scope::Near(rect), false);
    }

    /// Cuts deep blocks near `rect` open (`alleys::cut`). Returns the bounds of the blocks it
    /// divided and the roads it split.
    fn add_alleys(&mut self, rect: Rect, changed: &[u32]) -> (Vec<Rect>, Vec<RoadId>) {
        self.refresh_blocks();
        let sites = self.sites();
        let mut split = Vec::new();
        let junctions = &mut self.junctions;
        let cuts = alleys::cut(
            &mut self.roads,
            &mut self.blocks,
            &self.zones,
            (&self.land, &sites, &self.crosswalks),
            rect,
            changed,
            |road, rest| {
                junctions.remap_split(road, rest);
                split.push(road);
            },
        );
        if !cuts.divided.is_empty() {
            self.sync_roads();
            self.remove_cars_using(&split);
        }
        (cuts.divided, split)
    }

    /// Recuts lots in the blocks of `scope` (ADR 0016, ADR 0018). With `retire`, after a road
    /// edit: lots there that no longer match are retired. Either way, new lots are added where
    /// at least half their cells are zoned and no lot holds them yet.
    pub(super) fn update_lots(&mut self, scope: Scope, retire: bool) {
        if self.lots.active_lots().next().is_none() && !self.zones.any_zoned() {
            return;
        }
        self.refresh_blocks();
        // Empty blocks cut before blocks varied (ADR 0090) are cut afresh.
        let renewed = retire && self.renew_lots(scope, true);
        let built = self.buildings.clear_of(&self.roads);
        let changed = recut(
            &mut self.lots,
            &self.blocks,
            &self.zones,
            &self.land,
            self.cfg.seed,
            scope,
            retire.then_some(&built),
        );
        if self.lots.fit(&self.roads) || changed || renewed {
            self.lots.version = self.lots.version.wrapping_add(1);
        }
    }

    /// Retires the lots of empty blocks in `scope` that a fresh cut would not make, for
    /// `update_lots` to replace: with `only_even`, just in blocks cut before blocks varied. True if
    /// any went.
    pub(super) fn renew_lots(&mut self, scope: Scope, only_even: bool) -> bool {
        self.refresh_blocks();
        let taken = |l| self.buildings.on_lot(l).is_some() || self.fire.ruined(l);
        let site = (&self.zones, &self.land, self.cfg.seed);
        let mut renewed = false;
        for b in (0..self.blocks.len()).filter(|&b| scope.has(self.blocks.rect(b))) {
            let lots = &mut self.lots;
            renewed |= renew_vacant(lots, &self.blocks, b, site, only_even, taken).unwrap_or(false);
        }
        renewed
    }

    /// What decides how blocks are cut into lots now.
    pub(super) fn cut_site(&self) -> CutSite<'_> {
        CutSite {
            zones: &self.zones,
            land: &self.land,
            lots: &self.lots,
            seed: self.cfg.seed,
        }
    }

    /// Traces the road network's blocks again if roads changed since the last time.
    pub(super) fn refresh_blocks(&mut self) {
        if self.blocks_version == Some(self.roads.version) {
            return;
        }
        self.roads.rebuild_adjacency();
        self.blocks = Blocks::find(&self.roads);
        self.blocks_version = Some(self.roads.version);
    }
}

/// If nothing stands in block `b`, retires its lots that a fresh cut would not make, for `recut`
/// to replace. The others stay, with what they remember. None if something stands, or
/// `only_even` is set and the block was not cut before blocks varied (ADR 0090).
pub(super) fn renew_vacant(
    lots: &mut Lots,
    blocks: &Blocks,
    b: usize,
    site: (&crate::zone::ZoneGrid, &crate::land::Land, u64),
    only_even: bool,
    taken: impl Fn(LotId) -> bool,
) -> Option<bool> {
    let (zones, land, seed) = site;
    let own: BTreeSet<LotId> = (blocks.cells(b, zones).iter())
        .filter_map(|c| lots.owner(c.index))
        .collect();
    if own.is_empty() || own.iter().any(|&l| taken(l)) {
        return None;
    }
    let cut_site = |lots| CutSite {
        zones,
        land,
        lots,
        seed,
    };
    if only_even && !blocks.is_even(b, cut_site(&*lots)) {
        return None;
    }
    let mut bare = lots.clone();
    own.iter().for_each(|&l| bare.retire(l));
    let fresh = blocks.cut(b, cut_site(&bare));
    let stay: BTreeSet<LotId> = fresh.iter().filter_map(|p| lots.matching(p)).collect();
    let mut changed = false;
    for &l in own.difference(&stay) {
        lots.retire(l);
        changed = true;
    }
    Some(changed)
}

/// Lots facing a road that was `split`, or joined again, move to the piece in front of them.
pub(super) fn follow_splits(lots: &mut Lots, blocks: &Blocks, split: &[RoadId]) {
    for lot in lots.active_lots().collect::<Vec<_>>() {
        let l = lot as usize;
        if split.contains(&lots.road[l])
            && let Some(road) = blocks.road_at((lots.front_x[l], lots.front_y[l]))
        {
            lots.road[l] = road;
        }
    }
}

/// Both paths keep a matched lot or a building that still stands clear on a road.
/// A preview asks the cheaper question first. Only a would-be loss needs the exact cut.
fn standing(
    lots: &Lots,
    lot: LotId,
    blocks: &Blocks,
    built: &dyn Fn(LotId) -> Option<Point>,
) -> Option<(Point, usize, RoadId)> {
    let at = built(lot)?;
    Some((at, blocks.at(at)?, blocks.fronting(lots.front(lot))?))
}

fn plans(
    lots: &Lots,
    blocks: &Blocks,
    zones: &crate::zone::ZoneGrid,
    land: &crate::land::Land,
    seed: u64,
    include: impl Fn(Rect) -> bool,
) -> Vec<(block::LotPlan, Rect)> {
    let site = CutSite {
        zones,
        land,
        lots,
        seed,
    };
    let mut plans = Vec::new();
    for b in 0..blocks.len() {
        let br = blocks.rect(b);
        if !include(br) {
            continue;
        }
        let cells = blocks.cells(b, zones);
        let has_lots = cells.iter().any(|c| lots.owner(c.index).is_some());
        if !has_lots && cells.iter().all(|c| zones.zone(c.index) == Zone::None) {
            continue;
        }
        plans.extend(blocks.cut(b, site).into_iter().map(|plan| (plan, br)));
    }
    plans
}

impl World {
    /// The occupied lots the recut would retire. No clipping, retiring or creating lots on hover.
    pub(super) fn losses_in(
        &self,
        lots: &Lots,
        roads: &crate::road::RoadNetwork,
        scope: Scope,
    ) -> BTreeSet<LotId> {
        let mut lost: BTreeSet<_> = lots
            .active_in(|r| scope.has(r))
            .into_iter()
            .filter(|&l| self.buildings.on_lot(l).is_some())
            .collect();
        if lost.is_empty() {
            return lost;
        }
        let blocks = Blocks::find(roads);
        let built = self.buildings.clear_of(roads);
        lost.retain(|&lot| standing(lots, lot, &blocks, &built).is_none());
        if lost.is_empty() {
            return lost;
        }
        // A match has the very same outline (within a centimetre). Allow for rounding
        // on the polygon grid too. A lot cut inside a block cannot extend beyond it.
        let bounds: Vec<_> = lost
            .iter()
            .map(|&l| poly::bounds(&poly::ring(lots.parcel(l).iter().copied())))
            .collect();
        let possible = |r| scope.has(r) && bounds.iter().any(|&b| block::contains_rect(r, b, 0.5));
        for (plan, _) in plans(
            lots,
            &blocks,
            &self.zones,
            &self.land,
            self.cfg.seed,
            possible,
        ) {
            if let Some(lot) = lots.matching(&plan) {
                lost.remove(&lot);
            }
        }
        lost
    }
}

/// Also used on scratch roads and lots for a draft that widens a road and adds new legs.
pub(super) fn recut(
    lots: &mut Lots,
    blocks: &Blocks,
    zones: &crate::zone::ZoneGrid,
    land: &crate::land::Land,
    seed: u64,
    scope: Scope,
    retire: Option<&dyn Fn(LotId) -> Option<Point>>,
) -> bool {
    let old = lots.active_in(|r| scope.has(r));
    let cut = |lots: &Lots| plans(lots, blocks, zones, land, seed, |r| scope.has(r));
    let mut plans = cut(lots);
    let mut kept = BTreeSet::new();
    for (plan, br) in &plans {
        if let Some(lot) = lots.matching(plan) {
            // Its block may have grown or shrunk around it.
            lots.set_block(lot, *br);
            kept.insert(lot);
        }
    }
    let mut changed = false;
    let mut odd = Vec::new();
    let mut ground = BTreeMap::new();
    for lot in old {
        if kept.contains(&lot) {
            continue;
        }
        // A building with a road in front and none on it keeps its lot, or what is left of it.
        let keeps = match retire {
            None => true,
            Some(built) => standing(lots, lot, blocks, built).is_some_and(|(at, b, road)| {
                let open = ground.entry(b).or_insert_with(|| blocks.open_land(b, land));
                let usable = [poly::ring(lots.outline(lot).iter().copied())];
                if poly::total(&poly::subtract(&usable, open)) >= 1.0 {
                    let parcel = [poly::ring(lots.parcel(lot).iter().copied())];
                    let ring = (poly::intersect(&parcel, open).into_iter())
                        .map(|mut a| a.swap_remove(0).into_iter().map(poly::to_point).collect())
                        .find(|ring: &Vec<Point>| poly::contains(ring, at));
                    changed |= ring.is_some_and(|ring| lots.clip(lot, ring, zones));
                }
                lots.road[lot as usize] = road;
                lots.set_block(lot, blocks.rect(b));
                true
            }),
        };
        if keeps {
            odd.push(poly::ring(lots.parcel(lot).iter().copied()));
            continue;
        }
        lots.retire(lot);
        changed = true;
    }
    if changed {
        // Reconstruction only preserves matching IDs. Once changed lots release their
        // cells, cut replacements by the current zone, not the retired site's grouping.
        plans = cut(lots);
    }
    for (mut plan, br) in plans {
        let zoned = plan
            .cells
            .iter()
            .filter(|&&c| zones.zone(c) != Zone::None)
            .count();
        if zoned > 0 && 2 * zoned >= plan.cells.len() && clip_beside(&mut plan, &odd) {
            changed |= lots.push(plan, br);
        }
    }
    changed
}

/// Whether a new lot is off the lots that stay. One a hair's breadth over a border is cut there.
fn clip_beside(plan: &mut block::LotPlan, stay: &[poly::Ring]) -> bool {
    let ring = [poly::ring(plan.outline.iter().copied())];
    let shared = poly::total(&poly::intersect(&ring, stay));
    if shared >= 1.0 {
        return false;
    }
    if shared > 0.0 {
        let left = poly::subtract(&ring, stay).into_iter();
        let best = left.max_by(|a, b| poly::area(&a[0]).total_cmp(&poly::area(&b[0])));
        let Some(mut best) = best else { return false };
        plan.outline = (best.swap_remove(0).into_iter())
            .map(poly::to_point)
            .collect();
    }
    true
}
