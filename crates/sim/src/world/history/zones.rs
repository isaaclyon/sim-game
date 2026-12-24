//! Zoning in the history (ADR 0051, amended): the ground a drag changed, as rectangles of zone
//! cells. The alleys it cut are road records of the same step.

use super::Record;
use super::pieces::footprint;
use crate::block::Rect;
use crate::world::World;
use crate::zone::{ZONE_CELL, Zone, ZoneGrid};

/// The cells that differ between `old` and the grid, as they were and as they are. Rows with
/// the same run of cells share a record, so a plain block is one.
pub(super) fn diff(old: &[u8], grid: &ZoneGrid) -> (Vec<Record>, Vec<Record>) {
    let one = |cells: &[u8]| {
        let mut out: Vec<Record> = Vec::new();
        // Records that reach down to the row above, and to this one, by column.
        let (mut above, mut here): (Vec<usize>, Vec<usize>) = Default::default();
        for row in 0..grid.rows {
            let start = row * grid.cols;
            let change = |col: u32| {
                let c = (start + col) as usize;
                (old[c] != grid.cells[c]).then(|| cells[c])
            };
            let mut col = 0;
            while col < grid.cols {
                let Some(zone) = change(col) else {
                    col += 1;
                    continue;
                };
                let from = col;
                while col < grid.cols && change(col) == Some(zone) {
                    col += 1;
                }
                let zone = Zone::from_u8(zone).unwrap_or(Zone::None);
                let grows = above.iter().copied().find(|&i| {
                    matches!(out[i], Record::Zone { cell, cols, zone: z, .. }
                        if cell % grid.cols == from && cols == col - from && z == zone)
                });
                here.push(grows.unwrap_or(out.len()));
                match grows.map(|i| &mut out[i]) {
                    Some(Record::Zone { rows, .. }) => *rows += 1,
                    _ => out.push(Record::Zone {
                        cell: start + from,
                        cols: col - from,
                        rows: 1,
                        zone,
                    }),
                }
            }
            above = std::mem::take(&mut here);
        }
        out
    };
    (one(old), one(&grid.cells))
}

/// Whether the loaded records of each side of a step lie on the grid, name zones that can be
/// painted and never cover a cell twice, so replaying a side costs one pass of the grid at most.
pub(super) fn valid<'a>(sides: impl Iterator<Item = &'a [Record]>, grid: &ZoneGrid) -> bool {
    // The last side that covered each cell, from 1.
    let mut covered = Vec::new();
    for (side, records) in (1u32..).zip(sides) {
        for record in records {
            let Record::Zone {
                cell,
                cols,
                rows,
                zone,
            } = *record
            else {
                continue;
            };
            let on_grid = cols > 0
                && rows > 0
                && !zone.is_service()
                && cell < grid.cols * grid.rows
                && cols <= grid.cols - cell % grid.cols
                && rows <= grid.rows - cell / grid.cols;
            if !on_grid {
                return false;
            }
            covered.resize(grid.cells.len(), 0);
            for row in 0..rows {
                let from = (cell + row * grid.cols) as usize;
                for c in &mut covered[from..from + cols as usize] {
                    if std::mem::replace(c, side) == side {
                        return false;
                    }
                }
            }
        }
    }
    true
}

/// Whether a step places, takes or puts back a piece that unzones the ground under it.
pub(super) fn on_site(records: &[Record]) -> bool {
    records.iter().any(|&r| footprint(r).is_some())
}

/// Makes the ground in `restore` what it says. Where a piece in `remove` stood, only ground still
/// unzoned: anything else was zoned since. Returns the cells that changed, ascending.
pub(super) fn set(grid: &mut ZoneGrid, remove: &[Record], restore: &[Record]) -> Vec<u32> {
    let fill = on_site(remove);
    let mut changed = Vec::new();
    for record in restore {
        if let Record::Zone {
            cell,
            cols,
            rows,
            zone,
        } = *record
        {
            let cells: Vec<u32> = (0..rows)
                .flat_map(|r| (0..cols).map(move |c| (r, c)))
                .map(|(r, c)| cell + r * grid.cols + c)
                .filter(|&c| !fill || grid.zone(c) == Zone::None)
                .collect();
            changed.extend(grid.set(&cells, zone));
        }
    }
    changed.sort_unstable();
    changed
}

/// The area `records`' ground covers, if any.
pub(super) fn area(grid: &ZoneGrid, records: &[Record]) -> Option<Rect> {
    records
        .iter()
        .filter_map(|r| match *r {
            Record::Zone {
                cell, cols, rows, ..
            } => {
                let (x, y) = grid.centre(cell);
                let (x, y) = (x - ZONE_CELL / 2.0, y - ZONE_CELL / 2.0);
                Some([
                    x,
                    y,
                    x + cols as f32 * ZONE_CELL,
                    y + rows as f32 * ZONE_CELL,
                ])
            }
            _ => None,
        })
        .reduce(crate::block::union)
}

/// The zone records in `list`.
pub(super) fn only(list: &[Record]) -> impl Iterator<Item = Record> + '_ {
    (list.iter().copied()).filter(|r| matches!(r, Record::Zone { .. }))
}

impl World {
    /// What undo (or `redo`) would do to zoned ground: `zones`, `[x0, y0, x1, y1, zone]` per run
    /// of cells in sight with the zone it would get, and `closing`, `[height, n, x0, y0, …]` per
    /// building that would empty and close (ADR 0023). Buildings that would be demolished are
    /// in `write_history_preview`. Changes nothing.
    pub fn write_zone_history_preview(
        &self,
        redo: bool,
        zones: &mut Vec<f32>,
        closing: &mut Vec<f32>,
    ) {
        zones.clear();
        closing.clear();
        let Some((gone, back)) = self.next_step(redo) else {
            return;
        };
        let mut after = self.zones.clone();
        let mut cells = set(&mut after, gone, back);
        // Pieces that come back unzone their ground, whatever was zoned there since.
        let sites: Vec<_> = back.iter().copied().filter_map(footprint).collect();
        for &at in &sites {
            cells.extend(after.set(&self.cells_under(at), Zone::None));
        }
        if cells.is_empty() {
            return;
        }
        cells.sort_unstable();
        cells.dedup();
        let bounds = sites.iter().map(|at| at.bounds());
        let area = (area(&self.zones, back).into_iter().chain(bounds))
            .reduce(crate::block::union)
            .unwrap_or_default();
        let streets = crate::lot::clearance::Streets::near(&self.roads, area);
        let mut seen = cells.clone();
        seen.retain(|&c| !streets.cover(after.centre(c)));
        *zones = after.runs(&seen);
        let lots = self.lots_after(gone, back);
        for b in self.would_close(&cells, |c| after.zone(c)) {
            let lot = self.buildings.lot[b as usize] as usize;
            let ring = self.buildings.footprint(b);
            let cleared = sites.iter().any(|at| at.hits_ring(ring));
            if !cleared && lots.as_ref().is_none_or(|l| l.active[lot]) {
                closing.extend([self.buildings.height[b as usize], ring.len() as f32]);
                closing.extend(ring.iter().flat_map(|p| [p.0, p.1]));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_is_recorded_as_rectangles_and_set_back_exactly() {
        let mut grid = ZoneGrid::covering([0.0, 0.0, 200.0, 200.0]);
        grid.paint(0.0, 0.0, 80.0, 80.0, Zone::Mixed);
        let old = grid.cells.clone();
        grid.paint(40.0, 40.0, 160.0, 120.0, Zone::Office);
        let (before, after) = diff(&old, &grid);
        assert_eq!((before.len(), after.len()), (3, 1));
        let new = grid.cells.clone();
        set(&mut grid, &[], &before);
        assert_eq!(grid.cells, old);
        assert_eq!(set(&mut grid, &[], &after).len(), 150);
        assert_eq!(grid.cells, new);
    }

    #[test]
    fn ground_under_a_piece_is_filled_only_where_nothing_was_zoned_since() {
        let mut grid = ZoneGrid::covering([0.0, 0.0, 200.0, 200.0]);
        grid.paint(0.0, 0.0, 40.0, 40.0, Zone::Mixed);
        let old = grid.cells.clone();
        grid.paint(0.0, 0.0, 40.0, 40.0, Zone::None);
        let (before, _) = diff(&old, &grid);
        grid.paint(0.0, 0.0, 16.0, 40.0, Zone::Office);
        let station = Record::Station {
            centre: (20.0, 20.0),
            front: (0.0, 1.0),
        };
        assert!(!set(&mut grid, &[station], &before).is_empty());
        assert_eq!(grid.zone_at(4.0, 4.0), Some(Zone::Office));
        assert_eq!(grid.zone_at(36.0, 4.0), Some(Zone::Mixed));
    }

    #[test]
    fn a_damaged_record_is_refused() {
        let grid = ZoneGrid::covering([0.0; 4]);
        let record = |cell, cols, rows, zone| Record::Zone {
            cell,
            cols,
            rows,
            zone,
        };
        let (cols, rows) = (grid.cols, grid.rows);
        let ok = |sides: &[&[Record]]| valid(sides.iter().copied(), &grid);
        let whole = [record(0, cols, rows, Zone::Office)];
        assert!(ok(&[&whole, &whole]));
        let beside = [record(0, 2, 2, Zone::Office), record(2, 2, 2, Zone::Mixed)];
        assert!(ok(&[&beside]));
        let over = [beside[0], record(cols + 1, 2, 2, Zone::Mixed)];
        assert!(!ok(&[&over]), "overlapping");
        for bad in [
            record(0, 0, 1, Zone::Office),
            record(1, cols, 1, Zone::Office),
            record(cols, 1, rows, Zone::Office),
            record(cols * rows, 1, 1, Zone::Office),
            record(0, u32::MAX, u32::MAX, Zone::Office),
            record(0, 1, 1, Zone::PrimarySchool),
        ] {
            assert!(!ok(&[&[bad]]), "{bad:?}");
        }
    }
}
