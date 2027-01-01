//! The zone grid: what the player painted, one byte per square cell (ADR 0014).

mod chunks;
pub(crate) use chunks::Chunks;
use serde::{Deserialize, Serialize};

/// Side of one zone cell, metres.
pub const ZONE_CELL: f32 = 8.0;
/// Land past the starting road network that can still be zoned, metres.
pub const ZONE_MARGIN: f32 = 480.0;

/// A zone, including its density. The discriminant is the stored cell byte.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[repr(u8)]
pub enum Zone {
    None = 0,
    ResidentialLow = 1,
    ResidentialHigh = 2,
    CommercialLow = 3,
    CommercialHigh = 4,
    IndustrialLow = 5,
    IndustrialHigh = 6,
    /// A placed primary school's building (ADR 0055). Never painted: `from_u8` refuses it.
    PrimarySchool = 7,
    /// A placed high school's building (ADR 0055). Never painted.
    HighSchool = 8,
    /// Flats over shops (ADR 0067): people live there, work there and shop there.
    Mixed = 9,
    /// Offices (ADR 0075): only work, and sells nothing.
    Office = 10,
    /// Rows of narrow houses, wall to wall (ADR 0076): denser than houses, still on wells.
    Townhouse = 11,
    /// A public space (ADR 0082), never painted.
    PublicSpace = 12,
    /// Homes as dense as the place asks for (ADR 0109): what may grow there, never a building's use.
    Homes = 13,
    /// Two to four homes in one house. A building only, never painted.
    Plex = 14,
    /// Flats on three or four floors without a lift. A building only, never painted.
    WalkUp = 15,
    /// Shops as large as the place asks for (ADR 0110): what may grow there, never a building's use.
    Shops = 16,
    /// Workshops and factories, as the place asks for (ADR 0110). Never a building's use.
    Industry = 17,
    /// `Homes` and `Shops` that may have both in one building (ADR 0111). Never a building's use.
    HomesMixed = 18,
    ShopsMixed = 19,
}

impl Zone {
    /// One past the highest cell byte, for counts per zone.
    pub(crate) const BYTES: usize = Zone::ShopsMixed as usize + 1;

    pub fn from_u8(v: u8) -> Option<Zone> {
        Some(match v {
            0 => Zone::None,
            1 => Zone::ResidentialLow,
            2 => Zone::ResidentialHigh,
            3 => Zone::CommercialLow,
            4 => Zone::CommercialHigh,
            5 => Zone::IndustrialLow,
            6 => Zone::IndustrialHigh,
            9 => Zone::Mixed,
            10 => Zone::Office,
            11 => Zone::Townhouse,
            13 => Zone::Homes,
            16 => Zone::Shops,
            17 => Zone::Industry,
            18 => Zone::HomesMixed,
            19 => Zone::ShopsMixed,
            _ => return None,
        })
    }

    /// Somewhere people live.
    pub fn is_home(self) -> bool {
        matches!(
            self,
            Zone::ResidentialLow
                | Zone::Plex
                | Zone::Townhouse
                | Zone::WalkUp
                | Zone::ResidentialHigh
                | Zone::Mixed
                | Zone::Homes
                | Zone::HomesMixed
        )
    }

    /// Whether a building of use `built` may stay on land zoned this way. Denser homes that stood
    /// before land was zoned for houses stay, as they may in a real town, so painting a street for houses
    /// protects it (ADR 0109).
    pub fn keeps(self, built: Zone) -> bool {
        let is = |zone| self.base() == zone;
        self == built
            // Flats over shops stay where both may no longer share a building (ADR 0111).
            || built == Zone::Mixed && (is(Zone::Homes) || is(Zone::Shops))
            || (is(Zone::ResidentialLow) || is(Zone::Homes))
                && built.is_home()
                && built != Zone::Mixed
            // A corner shop among homes (ADR 0112).
            || is(Zone::Homes) && built == Zone::CommercialLow
            || is(Zone::Shops) && matches!(built, Zone::CommercialLow | Zone::CommercialHigh)
            || is(Zone::Industry) && matches!(built, Zone::IndustrialLow | Zone::IndustrialHigh)
    }

    /// Land where the town decides how large things get (ADR 0109, 0110).
    pub fn is_open(self) -> bool {
        matches!(
            self.base(),
            Zone::Homes | Zone::Shops | Zone::Industry | Zone::Office
        )
    }

    /// What land is zoned for, whether or not it may be mixed.
    pub fn base(self) -> Zone {
        match self {
            Zone::HomesMixed => Zone::Homes,
            Zone::ShopsMixed => Zone::Shops,
            zone => zone,
        }
    }

    /// Whether homes and shops may share a building there (ADR 0111).
    pub fn allows_mixed(self) -> bool {
        self != self.base()
    }

    /// What land zoned this way is zoned for after the brush `zone` passes over it. The one for mixed use
    /// only adds to homes and shops of any size; any other zones afresh.
    pub(crate) fn after(self, zone: Zone) -> Zone {
        match self.base() {
            _ if !zone.allows_mixed() => zone,
            Zone::Homes => Zone::HomesMixed,
            Zone::Shops => Zone::ShopsMixed,
            _ => self,
        }
    }

    /// What land zoned for one size of building, by a brush that is gone, is zoned for now.
    pub(crate) fn opened_up(self) -> Zone {
        match self {
            Zone::Townhouse | Zone::ResidentialHigh => Zone::Homes,
            Zone::CommercialHigh => Zone::Shops,
            Zone::IndustrialHigh => Zone::Industry,
            Zone::Mixed => Zone::HomesMixed,
            zone => zone,
        }
    }

    /// Somewhere people shop.
    pub fn is_shop(self) -> bool {
        matches!(
            self,
            Zone::CommercialLow
                | Zone::CommercialHigh
                | Zone::Mixed
                | Zone::Shops
                | Zone::ShopsMixed
        )
    }

    /// A placed school's building rather than a zoned use (ADR 0055).
    pub fn is_school(self) -> bool {
        matches!(self, Zone::PrimarySchool | Zone::HighSchool)
    }

    pub fn is_service(self) -> bool {
        self.is_school() || self == Self::PublicSpace
    }
    /// High density: the uses that need water and wait for the town era (ADR 0052, 0059).
    pub fn is_dense(self) -> bool {
        matches!(
            self,
            Zone::ResidentialHigh
                | Zone::CommercialHigh
                | Zone::IndustrialHigh
                | Zone::Mixed
                | Zone::Office
        )
    }
}

/// What a zoning click or drag picks (ADR 0083).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Pick {
    /// Whole blocks.
    Block = 0,
    /// Every lot facing one street side of a block.
    Side = 1,
    /// Single lots, or where none stand yet, the strips they will be cut from.
    Lot = 2,
    /// Every cell of the rectangle between the ends of the path, for land no streets enclose.
    Area = 3,
}

impl Pick {
    pub fn from_u8(v: u8) -> Option<Pick> {
        [Pick::Block, Pick::Side, Pick::Lot, Pick::Area]
            .get(v as usize)
            .copied()
    }
}

/// A fixed, row-major grid of zone cells. Cell `(c, r)` covers
/// `[x0 + c * ZONE_CELL, x0 + (c + 1) * ZONE_CELL)` and likewise in y.
#[derive(Clone, Serialize, Deserialize)]
pub struct ZoneGrid {
    pub x0: f32,
    pub y0: f32,
    pub cols: u32,
    pub rows: u32,
    pub cells: Vec<u8>,
    /// Bumped on every change so the frontend knows when to redraw.
    pub version: u32,
    /// Cells with a zone other than `Zone::None`.
    zoned: u32,
    #[serde(skip)]
    pub(crate) chunks: Chunks,
}

impl ZoneGrid {
    /// A grid covering `[min_x, min_y, max_x, max_y]` plus `ZONE_MARGIN`, aligned to whole cells.
    /// Empty bounds (min > max, as for a network with no nodes) cover the margin around the origin.
    pub fn covering(bounds: [f32; 4]) -> Self {
        let [min_x, min_y, max_x, max_y] = if bounds[0] <= bounds[2] && bounds[1] <= bounds[3] {
            bounds
        } else {
            [0.0; 4]
        };
        let x0 = ((min_x - ZONE_MARGIN) / ZONE_CELL).floor() * ZONE_CELL;
        let y0 = ((min_y - ZONE_MARGIN) / ZONE_CELL).floor() * ZONE_CELL;
        let cols = ((max_x + ZONE_MARGIN - x0) / ZONE_CELL).ceil().max(1.0) as u32;
        let rows = ((max_y + ZONE_MARGIN - y0) / ZONE_CELL).ceil().max(1.0) as u32;
        Self {
            x0,
            y0,
            cols,
            rows,
            cells: vec![Zone::None as u8; cols as usize * rows as usize],
            version: 0,
            zoned: 0,
            chunks: Chunks::new(cols, rows),
        }
    }

    /// The zone of the cell containing `(x, y)`, or `None` outside the grid.
    pub fn zone_at(&self, x: f32, y: f32) -> Option<Zone> {
        Zone::from_u8(self.cells[self.index_at((x, y))? as usize])
    }

    /// The cell a point is in, or `None` off the grid.
    pub fn index_at(&self, (x, y): (f32, f32)) -> Option<u32> {
        let c = ((x - self.x0) / ZONE_CELL).floor();
        let r = ((y - self.y0) / ZONE_CELL).floor();
        (c >= 0.0 && r >= 0.0 && c < self.cols as f32 && r < self.rows as f32)
            .then(|| r as u32 * self.cols + c as u32)
    }

    /// Sets every cell whose centre lies inside the rectangle with corners `(ax, ay)` and
    /// `(bx, by)`, clipped to the grid. Returns the cells that changed, ascending.
    pub fn paint(&mut self, ax: f32, ay: f32, bx: f32, by: f32, zone: Zone) -> Vec<u32> {
        self.paint_where(ax, ay, bx, by, zone, |_| true)
    }

    /// `paint`, leaving cells alone whose centre is not `free`.
    pub(crate) fn paint_where(
        &mut self,
        ax: f32,
        ay: f32,
        bx: f32,
        by: f32,
        zone: Zone,
        free: impl Fn((f32, f32)) -> bool,
    ) -> Vec<u32> {
        if ![ax, ay, bx, by].iter().all(|v| v.is_finite()) {
            return Vec::new();
        }
        let rect = [ax.min(bx), ay.min(by), ax.max(bx), ay.max(by)];
        let cells: Vec<u32> = self
            .cells_in(rect)
            .filter(|&c| free(self.centre(c)))
            .collect();
        self.set(&cells, zone)
    }

    /// Sets the given cells (row-major indices) to `zone`. Returns the ones that changed, in
    /// the given order.
    pub fn set(&mut self, cells: &[u32], zone: Zone) -> Vec<u32> {
        let mut changed = Vec::new();
        for &i in cells {
            let cell = &mut self.cells[i as usize];
            if *cell == zone as u8 {
                continue;
            }
            changed.push(i);
            if *cell == Zone::None as u8 {
                self.zoned += 1;
            } else if zone == Zone::None {
                self.zoned -= 1;
            }
            self.chunks.set(self.cols, i, zone);
            *cell = zone as u8;
        }
        if !changed.is_empty() {
            self.version = self.version.wrapping_add(1);
        }
        changed
    }

    /// Whether any cell has a zone.
    pub fn any_zoned(&self) -> bool {
        self.zoned > 0
    }

    /// Indices of the cells whose centre lies inside `[min_x, min_y, max_x, max_y]`, row-major.
    pub fn cells_in(&self, rect: [f32; 4]) -> impl Iterator<Item = u32> + use<> {
        // Cell c's centre is x0 + (c + 0.5) * ZONE_CELL; keep the ones in [lo, hi].
        let span = |lo: f32, hi: f32, origin: f32, n: u32| {
            let first = ((lo - origin) / ZONE_CELL - 0.5).ceil().max(0.0);
            let last = ((hi - origin) / ZONE_CELL - 0.5)
                .floor()
                .min(n as f32 - 1.0);
            if first.is_nan() || last.is_nan() || first > last {
                return 0..0;
            }
            first as u32..last as u32 + 1
        };
        let cols = span(rect[0], rect[2], self.x0, self.cols);
        let rows = span(rect[1], rect[3], self.y0, self.rows);
        let width = self.cols;
        rows.flat_map(move |r| cols.clone().map(move |c| r * width + c))
    }

    /// Centre of cell `index`.
    pub fn centre(&self, index: u32) -> (f32, f32) {
        let (c, r) = (index % self.cols, index / self.cols);
        (
            self.x0 + (c as f32 + 0.5) * ZONE_CELL,
            self.y0 + (r as f32 + 0.5) * ZONE_CELL,
        )
    }

    /// The zone of cell `index`.
    pub fn zone(&self, index: u32) -> Zone {
        Zone::from_u8(self.cells[index as usize]).unwrap_or(Zone::None)
    }

    /// `[x0, y0, x1, y1, zone]` per run of `cells` side by side with one zone now.
    pub(crate) fn runs(&self, cells: &[u32]) -> Vec<f32> {
        let half = ZONE_CELL / 2.0;
        let row = |c: u32| c / self.cols;
        let mut out: Vec<f32> = Vec::new();
        let mut last = None;
        for &c in cells {
            let (x, y) = self.centre(c);
            let zone = self.cells[c as usize];
            let joins = last.is_some_and(|l: u32| {
                l + 1 == c && row(l) == row(c) && self.cells[l as usize] == zone
            });
            if joins {
                let end = out.len() - 3;
                out[end] = x + half;
            } else {
                out.extend([x - half, y - half, x + half, y + half, zone.into()]);
            }
            last = Some(c);
        }
        out
    }

    /// `[origin_x, origin_y, cell_size, cols, rows]`.
    pub fn layout(&self) -> [f32; 5] {
        [
            self.x0,
            self.y0,
            ZONE_CELL,
            self.cols as f32,
            self.rows as f32,
        ]
    }
}

impl ZoneGrid {
    /// Internal consistency of a loaded grid (ADR 0033).
    pub(crate) fn check(&self) -> crate::check::Check {
        use crate::check::ensure;
        let cells = (self.cols as usize).checked_mul(self.rows as usize);
        ensure(cells == Some(self.cells.len()), "zone grid size")?;
        ensure(
            self.cells.iter().all(|&c| Zone::from_u8(c).is_some()),
            "zone cells",
        )?;
        let zoned = self
            .cells
            .iter()
            .filter(|&&c| c != Zone::None as u8)
            .count();
        ensure(zoned == self.zoned as usize, "zoned count")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid() -> ZoneGrid {
        // 0..100 plus the margin on each side.
        ZoneGrid::covering([0.0, 0.0, 100.0, 100.0])
    }

    #[test]
    fn covers_bounds_plus_margin_on_whole_cells() {
        let g = grid();
        assert_eq!((g.x0, g.y0), (-ZONE_MARGIN, -ZONE_MARGIN));
        assert_eq!(
            g.cols,
            ((100.0 + 2.0 * ZONE_MARGIN) / ZONE_CELL).ceil() as u32
        );
        assert_eq!(g.cells.len(), (g.cols * g.rows) as usize);
        assert_eq!(g.zone_at(50.0, 50.0), Some(Zone::None));
        assert_eq!(g.zone_at(-ZONE_MARGIN - 1.0, 0.0), None);
        let empty = ZoneGrid::covering([f32::MAX, f32::MAX, f32::MIN, f32::MIN]);
        assert_eq!(empty.cols, (2.0 * ZONE_MARGIN / ZONE_CELL) as u32);
    }

    #[test]
    fn paints_cells_whose_centres_are_inside_either_corner_order() {
        let mut g = grid();
        // Cells with centres 4, 12, 20 (x) and 4 (y) are inside; 28 is not.
        assert!(
            !g.paint(24.0, 6.0, 0.0, 0.0, Zone::CommercialHigh)
                .is_empty()
        );
        assert_eq!(g.zone_at(1.0, 1.0), Some(Zone::CommercialHigh));
        assert_eq!(g.zone_at(23.0, 7.0), Some(Zone::CommercialHigh));
        assert_eq!(g.zone_at(25.0, 1.0), Some(Zone::None));
        assert_eq!(g.zone_at(1.0, 9.0), Some(Zone::None));
        assert_eq!(g.version, 1);
    }

    #[test]
    fn repainting_the_same_zone_changes_nothing_and_unzone_clears() {
        let mut g = grid();
        assert!(
            !g.paint(0.0, 0.0, 40.0, 40.0, Zone::ResidentialLow)
                .is_empty()
        );
        assert!(
            g.paint(0.0, 0.0, 40.0, 40.0, Zone::ResidentialLow)
                .is_empty()
        );
        assert_eq!(g.version, 1);
        assert!(
            !g.paint(0.0, 0.0, 40.0, 40.0, Zone::ResidentialHigh)
                .is_empty()
        );
        assert_eq!(g.zone_at(10.0, 10.0), Some(Zone::ResidentialHigh));
        assert!(!g.paint(0.0, 0.0, 40.0, 40.0, Zone::None).is_empty());
        assert_eq!(g.zone_at(10.0, 10.0), Some(Zone::None));
    }

    #[test]
    fn clips_to_the_grid_and_ignores_bad_input() {
        let mut g = grid();
        assert!(
            !g.paint(-1e6, -1e6, 1e6, 1e6, Zone::IndustrialLow)
                .is_empty()
        );
        assert!(g.cells.iter().all(|&c| c == Zone::IndustrialLow as u8));
        let mut g = grid();
        assert!(g.paint(1e6, 1e6, 2e6, 2e6, Zone::IndustrialLow).is_empty());
        assert!(
            g.paint(f32::NAN, 0.0, 10.0, 10.0, Zone::IndustrialLow)
                .is_empty()
        );
        assert!(
            g.paint(0.0, 0.0, f32::INFINITY, 10.0, Zone::IndustrialLow)
                .is_empty()
        );
        // A rectangle smaller than a cell that misses every centre paints nothing.
        assert!(g.paint(0.5, 0.5, 1.5, 1.5, Zone::IndustrialLow).is_empty());
        assert_eq!(g.version, 0);
    }
}
