//! A sparse, copy-on-write index over the flat save and snapshot grid. History holds
//! the old chunk handles across an edit. Only painted chunks have storage, and only
//! touched chunks need copying or comparing. Never use chunk order for game logic.
use super::{Zone, ZoneGrid};
use std::sync::Arc;

const SIDE: usize = 32; // 256 m

#[derive(Clone)]
struct Chunk {
    cells: [u8; SIDE * SIDE],
    painted: u16,
    open: u16,
    shops: u16,
}

impl Chunk {
    const EMPTY: Self = Self {
        cells: [0; SIDE * SIDE],
        painted: 0,
        open: 0,
        shops: 0,
    };
}

#[derive(Clone, Default)]
pub(crate) struct Chunks {
    across: usize,
    slots: Vec<Option<Arc<Chunk>>>,
}

impl Chunks {
    pub(super) fn new(cols: u32, rows: u32) -> Self {
        let across = (cols as usize).div_ceil(SIDE);
        Self {
            across,
            slots: vec![None; across * (rows as usize).div_ceil(SIDE)],
        }
    }

    pub(super) fn set(&mut self, cols: u32, cell: u32, zone: Zone) {
        let (x, y) = ((cell % cols) as usize, (cell / cols) as usize);
        let slot = &mut self.slots[y / SIDE * self.across + x / SIDE];
        let chunk = Arc::make_mut(slot.get_or_insert_with(|| Arc::new(Chunk::EMPTY)));
        let byte = &mut chunk.cells[y % SIDE * SIDE + x % SIDE];
        let old = Zone::from_u8(*byte).unwrap();
        chunk.painted =
            chunk.painted - u16::from(old != Zone::None) + u16::from(zone != Zone::None);
        chunk.open = chunk.open - u16::from(old.is_open()) + u16::from(zone.is_open());
        chunk.shops = chunk.shops - u16::from(old == Zone::CommercialLow)
            + u16::from(zone == Zone::CommercialLow);
        *byte = zone as u8;
        if chunk.painted == 0 {
            *slot = None;
        }
    }

    pub(crate) fn any_open(&self) -> bool {
        self.slots.iter().flatten().any(|c| c.open > 0)
    }

    pub(crate) fn needs_bustle(&self) -> bool {
        self.slots
            .iter()
            .flatten()
            .any(|c| c.open > 0 || c.shops > 0)
    }

    /// Visit differences in flat cell order, even where a rectangle crosses a seam.
    pub(crate) fn changes(&self, next: &Self, cols: u32) -> Vec<(u32, u8, u8)> {
        let mut out = Vec::new();
        let mut changed = Vec::new();
        for (band, (old, new)) in self
            .slots
            .chunks(self.across)
            .zip(next.slots.chunks(self.across))
            .enumerate()
        {
            changed.clear();
            for (x, (a, b)) in old.iter().zip(new).enumerate() {
                match (a, b) {
                    (None, None) => continue,
                    (Some(a), Some(b)) if Arc::ptr_eq(a, b) => continue,
                    _ => changed.push((
                        x,
                        a.as_deref().unwrap_or(&Chunk::EMPTY),
                        b.as_deref().unwrap_or(&Chunk::EMPTY),
                    )),
                }
            }
            if changed.is_empty() {
                continue;
            }
            for y in 0..SIDE {
                for &(x, a, b) in &changed {
                    let start = (band * SIDE + y) * cols as usize + x * SIDE;
                    for dx in 0..SIDE {
                        let i = y * SIDE + dx;
                        // Padding on the last row and column is always zero on both sides.
                        if a.cells[i] != b.cells[i] {
                            out.push(((start + dx) as u32, a.cells[i], b.cells[i]));
                        }
                    }
                }
            }
        }
        out
    }
}

impl ZoneGrid {
    /// Called once after validating a save, before any zoning migrations.
    pub(crate) fn index_chunks(&mut self) {
        self.chunks = Chunks::new(self.cols, self.rows);
        for (i, &byte) in self.cells.iter().enumerate() {
            if byte != 0 {
                self.chunks
                    .set(self.cols, i as u32, Zone::from_u8(byte).unwrap());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seams_partial_edges_and_rebuilt_chunks_match_flat_order() {
        let mut g = ZoneGrid::covering([0., 0., 9000., 9000.]);
        let blank = g.chunks.clone();
        let mut cells = [
            31,
            32,
            31 * g.cols + 31,
            31 * g.cols + 32,
            32 * g.cols + 31,
            32 * g.cols + 32,
            g.cols * g.rows - 1,
        ];
        cells.reverse();
        g.set(&cells, Zone::Homes);
        assert_eq!(g.chunks.slots.iter().flatten().count(), 5);
        let painted = g.chunks.clone();
        g.index_chunks();
        assert!(painted.changes(&g.chunks, g.cols).is_empty());
        assert!(g.chunks.any_open() && g.chunks.needs_bustle());
        let expected: Vec<_> = cells
            .iter()
            .rev()
            .map(|&i| (i, 0, Zone::Homes as u8))
            .collect();
        assert_eq!(blank.changes(&g.chunks, g.cols), expected);
        g.set(&cells, Zone::CommercialLow);
        assert!(!g.chunks.any_open() && g.chunks.needs_bustle());
        g.set(&cells, Zone::None);
        assert!(!g.chunks.needs_bustle());
        assert!(g.chunks.slots.iter().all(Option::is_none));
        assert_eq!(painted.changes(&g.chunks, g.cols).len(), cells.len());
    }
}
