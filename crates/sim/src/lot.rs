//! Lots: the pieces of blocks that buildings will stand on (ADR 0016, ADR 0018).
//!
//! A lot is a polygon cut along one road, plus the zone cells whose centre lies inside it.
//! Ids are append-only; a retired lot keeps its slot and record, like a deleted road
//! (ADR 0013).

pub(crate) mod clearance;

use crate::block::{LotPlan, Rect};
use crate::geometry::Point;
use crate::road::RoadId;
use crate::zone::{Zone, ZoneGrid};
use serde::de::{SeqAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A recut lot whose front and outline points all lie this close to an old lot's keeps its id,
/// metres.
const SAME_OUTLINE: f32 = 0.01;

pub type LotId = u32;
const NO_LOT: LotId = LotId::MAX;
/// Consecutive cells in one lazily allocated page of the reverse index.
const PAGE: usize = 128;

#[derive(Default, Clone)]
struct Owners {
    pages: Vec<Option<Box<[LotId; PAGE]>>>,
    /// Nonzero only between decoding a pre-v15 save and rebuilding the index.
    legacy_len: usize,
}

impl Owners {
    fn get(&self, cell: usize) -> LotId {
        self.pages
            .get(cell / PAGE)
            .and_then(Option::as_ref)
            .map_or(NO_LOT, |page| page[cell % PAGE])
    }

    fn set(&mut self, cell: usize, lot: LotId) {
        let p = cell / PAGE;
        if p >= self.pages.len() {
            self.pages.resize_with(p + 1, || None);
        }
        let page = self.pages[p].get_or_insert_with(|| Box::new([NO_LOT; PAGE]));
        page[cell % PAGE] = lot;
    }
}

// The old wire slot is an empty sequence in new saves. Read v12–14 one
// cell at a time: even a temporary dense Vec would raise the WASM heap's
// high-water mark by a full map, and WASM can't shrink it afterwards.
impl Serialize for Owners {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_seq((0..self.legacy_len).map(|i| self.get(i)))
    }
}

impl<'de> Deserialize<'de> for Owners {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Cells;
        impl<'de> Visitor<'de> for Cells {
            type Value = Owners;

            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a sequence of lot owners")
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut cells: A) -> Result<Owners, A::Error> {
                let mut owners = Owners::default();
                while let Some(id) = cells.next_element::<LotId>()? {
                    if id != NO_LOT {
                        owners.set(owners.legacy_len, id);
                    }
                    owners.legacy_len += 1;
                }
                Ok(owners)
            }
        }
        d.deserialize_seq(Cells)
    }
}

#[derive(Default, Clone, Serialize, Deserialize)]
pub struct Lots {
    /// The road the lot faces.
    pub road: Vec<RoadId>,
    /// Length of the stretch of road the lot was cut from, metres.
    pub frontage: Vec<f32>,
    /// Centreline point at the middle of the lot's stretch of road.
    pub front_x: Vec<f32>,
    pub front_y: Vec<f32>,
    /// Unit direction from the lot toward its road.
    pub facing_x: Vec<f32>,
    pub facing_y: Vec<f32>,
    pub active: Vec<bool>,
    /// Bounding box of the block the lot was cut from.
    block: Vec<Rect>,
    // CSR: lot l's outline is outline[outline_start[l]..outline_start[l + 1]].
    outline_start: Vec<u32>,
    outline: Vec<Point>,
    // CSR: lot l owns cells[cell_start[l]..cell_start[l + 1]].
    cell_start: Vec<u32>,
    cells: Vec<u32>,
    /// Reverse of active lots' cell lists (ADR 0063).
    owner: Owners,
    /// The usable part, derived from the saved parcel and today's road widths (ADR 0079).
    #[serde(skip)]
    usable: Vec<Vec<Point>>,
    /// Bumped on every change so the frontend knows when to redraw.
    pub version: u32,
}

/// The zone most of `cells` have; ties go to the lower zone value.
fn most_common(cells: &[u32], zone_of: impl Fn(u32) -> Zone) -> Zone {
    let mut counts = [0u32; Zone::BYTES];
    for &c in cells {
        counts[zone_of(c) as usize] += 1;
    }
    let best = (0..counts.len()).fold(0, |b, z| if counts[z] > counts[b] { z } else { b });
    Zone::from_u8(best as u8).unwrap_or(Zone::None)
}

impl Lots {
    pub(crate) fn remap(&mut self, removed: RoadId, kept: RoadId) {
        for road in &mut self.road {
            if *road == removed {
                *road = kept;
            }
        }
    }

    /// Allocated lot slots, including retired ones.
    pub fn len(&self) -> usize {
        self.active.len()
    }

    pub fn is_empty(&self) -> bool {
        self.active.is_empty()
    }

    pub fn active_lots(&self) -> impl Iterator<Item = LotId> + '_ {
        self.active
            .iter()
            .enumerate()
            .filter_map(|(l, &on)| on.then_some(l as LotId))
    }

    /// Painted cells assigned to this parcel. A road can mask the paint without changing
    /// its vote: widening must not rezone standing buildings or break a shared row (0076).
    pub fn cells(&self, lot: LotId) -> &[u32] {
        let l = lot as usize;
        &self.cells[self.cell_start[l] as usize..self.cell_start[l + 1] as usize]
    }

    /// `lot`'s outline, counter-clockwise, without repeating the first point.
    pub fn outline(&self, lot: LotId) -> &[Point] {
        self.usable
            .get(lot as usize)
            .map_or_else(|| self.parcel(lot), Vec::as_slice)
    }

    /// The saved lot before roads take their share (ADR 0079).
    pub fn parcel(&self, lot: LotId) -> &[Point] {
        let l = lot as usize;
        &self.outline[self.outline_start[l] as usize..self.outline_start[l + 1] as usize]
    }

    /// The active lot owning zone cell `index`.
    pub fn owner(&self, index: u32) -> Option<LotId> {
        let id = self.owner.get(index as usize);
        (id != NO_LOT).then_some(id)
    }

    /// The most common zone among the lot's cells; ties go to the lower zone value.
    pub fn zone(&self, lot: LotId, grid: &ZoneGrid) -> Zone {
        self.zone_by(lot, |c| grid.zone(c))
    }

    /// `zone`, were its cells zoned as `zone_of` says.
    pub(crate) fn zone_by(&self, lot: LotId, zone_of: impl Fn(u32) -> Zone) -> Zone {
        most_common(self.cells(lot), zone_of)
    }

    /// Active lots whose block bounds pass `hit`.
    pub(crate) fn active_in(&self, hit: impl Fn(Rect) -> bool) -> Vec<LotId> {
        self.active_lots()
            .filter(|&l| hit(self.block[l as usize]))
            .collect()
    }

    /// The point on its road the lot faces.
    pub(crate) fn front(&self, lot: LotId) -> Point {
        (self.front_x[lot as usize], self.front_y[lot as usize])
    }

    pub(crate) fn set_block(&mut self, lot: LotId, block: Rect) {
        self.block[lot as usize] = block;
    }

    /// The active lot identical to `plan`, if any: same road and cells, and a front point and
    /// outline the same to within `SAME_OUTLINE`.
    pub(crate) fn matching(&self, plan: &LotPlan) -> Option<LotId> {
        let lot = self.owner(*plan.cells.first()?)?;
        let l = lot as usize;
        let old = self.parcel(lot);
        let same = |a: Point, b: Point| {
            (a.0 - b.0).abs() <= SAME_OUTLINE && (a.1 - b.1).abs() <= SAME_OUTLINE
        };
        // The front is measured along the road, so a joined road (ADR 0040) moves it by rounding.
        (self.road[l] == plan.road
            && same((self.front_x[l], self.front_y[l]), plan.front)
            && self.cells(lot) == plan.cells
            && old.len() == plan.outline.len()
            && old.iter().zip(&plan.outline).all(|(&a, &b)| same(a, b)))
        .then_some(lot)
    }

    pub(crate) fn retire(&mut self, lot: LotId) {
        self.active[lot as usize] = false;
        let (start, end) = (
            self.cell_start[lot as usize] as usize,
            self.cell_start[lot as usize + 1] as usize,
        );
        for i in start..end {
            let cell = self.cells[i] as usize;
            if self.owner.get(cell) == lot {
                self.owner.set(cell, NO_LOT);
            }
        }
    }

    /// Cuts a lot down to `ring`, a piece of its parcel, and the cells in it. Leaves it alone,
    /// false, if that has none.
    pub(crate) fn clip(&mut self, lot: LotId, ring: Vec<Point>, zones: &ZoneGrid) -> bool {
        let l = lot as usize;
        let inside = |&c: &u32| crate::poly::contains(&ring, zones.centre(c));
        let mut keep = self.cells(lot).to_vec();
        let zone = self.zone(lot, zones);
        keep.retain(inside);
        // Losing cells must not change the lot's zone: that would close its building. If the rest
        // would outvote it, the lot keeps only the cells of its own zone (ADR 0086).
        if zone != Zone::None && most_common(&keep, |c| zones.zone(c)) != zone {
            keep.retain(|&c| zones.zone(c) == zone);
        }
        if keep.is_empty() {
            return false;
        }
        let mut drop = self.cells(lot).to_vec();
        drop.retain(|c| !keep.contains(c));
        for c in drop {
            self.owner.set(c as usize, NO_LOT);
        }
        fn replace<T>(starts: &mut [u32], list: &mut Vec<T>, l: usize, with: Vec<T>) {
            let (from, to) = (starts[l] as usize, starts[l + 1] as usize);
            let end = from + with.len();
            list.splice(from..to, with);
            for s in &mut starts[l + 1..] {
                *s = (*s as usize + end - to) as u32;
            }
        }
        replace(&mut self.cell_start, &mut self.cells, l, keep);
        replace(&mut self.outline_start, &mut self.outline, l, ring);
        true
    }

    /// Appends a lot unless one of its cells already has one. Returns whether it was added.
    pub(crate) fn push(&mut self, plan: LotPlan, block: Rect) -> bool {
        if self.cell_start.is_empty() {
            self.cell_start.push(0);
            self.outline_start.push(0);
        }
        if plan.cells.iter().any(|&c| self.owner(c).is_some()) {
            return false;
        }
        let id = self.active.len() as LotId;
        for &c in &plan.cells {
            self.owner.set(c as usize, id);
        }
        self.road.push(plan.road);
        self.frontage.push(plan.frontage);
        self.front_x.push(plan.front.0);
        self.front_y.push(plan.front.1);
        self.facing_x.push(plan.facing.0);
        self.facing_y.push(plan.facing.1);
        self.active.push(true);
        self.block.push(block);
        self.outline.extend_from_slice(&plan.outline);
        self.outline_start.push(self.outline.len() as u32);
        self.cells.extend_from_slice(&plan.cells);
        self.cell_start.push(self.cells.len() as u32);
        true
    }

    /// Writes `[n, x0, y0, …, x(n-1), y(n-1)]` per active lot: its outline's point count, then
    /// its points counter-clockwise.
    pub fn write_outlines(&self, out: &mut Vec<f32>) {
        out.clear();
        for lot in self.active_lots() {
            let ring = self.outline(lot);
            out.push(ring.len() as f32);
            out.extend(ring.iter().flat_map(|p| [p.0, p.1]));
        }
    }
}

impl Lots {
    /// Internal consistency of loaded lots (ADR 0033).
    pub(crate) fn check(&self, grid_cells: usize, roads: usize) -> crate::check::Check {
        use crate::check::{below, csr, ensure, lens};
        let n = self.len();
        let fields = [
            self.road.len(),
            self.frontage.len(),
            self.front_x.len(),
            self.front_y.len(),
            self.facing_x.len(),
            self.facing_y.len(),
            self.block.len(),
        ];
        lens(&fields, n, "lot fields")?;
        csr(&self.outline_start, n, self.outline.len(), "lot outlines")?;
        csr(&self.cell_start, n, self.cells.len(), "lot cells")?;
        below(&self.cells, grid_cells, "lot cell ids")?;
        below(&self.road, roads, "lot roads")?;
        ensure(
            self.owner.legacy_len == 0 || self.owner.legacy_len == grid_cells,
            "cell owners",
        )
    }

    /// Only after checking the offsets and cell IDs. Retired lots can overlap their successors.
    pub(crate) fn restore_owners(&mut self, legacy: bool) -> crate::check::Check {
        use crate::check::ensure;
        let dense = self.owner.legacy_len > 0;
        ensure(dense == (legacy && !self.is_empty()), "cell owners")?;
        let mut owners = Owners::default();
        for lot in self.active_lots() {
            for &cell in self.cells(lot) {
                let c = cell as usize;
                ensure(owners.get(c) == NO_LOT, "overlapping lots")?;
                owners.set(c, lot);
            }
        }
        // Both indexes were built from scratch, so only occupied pages exist.
        ensure(!dense || self.owner.pages == owners.pages, "cell owner ids")?;
        self.owner = owners;
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn save_dense_owners(&mut self, cells: usize) {
        self.owner.legacy_len = cells;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn owner_pages_are_sparse_and_retired_lots_do_not_reclaim_cells() {
        let mut lots = Lots::default();
        let block = [0., 0., 100., 100.];
        let plan = || LotPlan {
            road: 0,
            frontage: 10.,
            front: (0., 0.),
            facing: (0., 1.),
            outline: vec![(0., 0.), (10., 0.), (10., 10.)],
            cells: vec![127, 128, 1_000_000],
        };
        assert!(lots.push(plan(), block));
        assert_eq!(lots.owner.pages.iter().flatten().count(), 3);
        assert_eq!(lots.owner(500_000), None);
        assert_eq!(lots.owner(u32::MAX), None);
        assert!(!lots.push(plan(), block));
        lots.retire(0);
        assert_eq!(lots.owner(128), None);
        assert!(lots.push(plan(), block));
        let mut restored: Lots =
            postcard::from_bytes(&postcard::to_allocvec(&lots).unwrap()).unwrap();
        restored.check(1_000_001, 1).unwrap();
        restored.restore_owners(false).unwrap();
        assert_eq!(restored.owner(127), Some(1));
        assert_eq!(restored.owner(128), Some(1));
        assert_eq!(restored.owner(1_000_000), Some(1));
        // A well-shaped old grid must still agree with the active lot IDs.
        restored.save_dense_owners(1_000_001);
        restored.owner.set(128, 0);
        assert_eq!(restored.restore_owners(true), Err("cell owner ids"));
        restored.save_dense_owners(0);
        restored.active[0] = true;
        assert_eq!(restored.restore_owners(false), Err("overlapping lots"));
    }
}
