//! Spreading point emissions over the grid.
use std::ops::Range;

/// Compute just one output rectangle. Include the sources within `radius` outside
/// every edge, in the same horizontal then vertical addition order as a full pass.
pub(super) fn window(
    src: &[f32],
    cols: usize,
    xs: Range<usize>,
    ys: Range<usize>,
    radius: usize,
) -> Vec<f32> {
    let weight = |d: usize| 1.0 - d as f32 / (radius + 1) as f32;
    let width = xs.len();
    let mut across = vec![0.; width];
    let mut out = vec![0.; width * ys.len()];
    let read = xs.start.saturating_sub(radius)..(xs.end + radius).min(cols);
    for r in ys.start.saturating_sub(radius)..(ys.end + radius).min(src.len() / cols) {
        across.fill(0.);
        let mut any = false;
        for c in read.clone() {
            let v = src[r * cols + c];
            if v == 0. {
                continue;
            }
            any = true;
            for x in c.saturating_sub(radius).max(xs.start)..(c + radius + 1).min(xs.end) {
                across[x - xs.start] += v * weight(c.abs_diff(x));
            }
        }
        if !any {
            continue;
        }
        for y in r.saturating_sub(radius).max(ys.start)..(r + radius + 1).min(ys.end) {
            let w = weight(r.abs_diff(y));
            let start = (y - ys.start) * width;
            for (o, v) in out[start..start + width].iter_mut().zip(&across) {
                *o += v * w;
            }
        }
    }
    out
}

// The original whole-grid calculation is an independent oracle for seams and rounding.
#[cfg(test)]
/// Spreads `src` (row-major, `cols` × `rows`) with a separable tent of `radius` cells: a cell
/// `d` cells away along each axis gets `(1 - d / (radius + 1))` of the emission per axis. The
/// peak weight is 1, so one source reads as its own emission in its own cell.
pub(super) fn spread(src: &[f32], cols: usize, rows: usize, radius: usize) -> Vec<f32> {
    let weight = |d: usize| 1.0 - d as f32 / (radius + 1) as f32;
    let mut across = vec![0.0; src.len()];
    for r in 0..rows {
        let row = r * cols;
        for c in 0..cols {
            let v = src[row + c];
            if v == 0.0 {
                continue;
            }
            for x in c.saturating_sub(radius)..(c + radius + 1).min(cols) {
                across[row + x] += v * weight(c.abs_diff(x));
            }
        }
    }
    // Row by row, so both rows are read and written in memory order.
    let mut out = vec![0.0; src.len()];
    for r in 0..rows {
        let from = &across[r * cols..(r + 1) * cols];
        if from.iter().all(|&v| v == 0.0) {
            continue;
        }
        for y in r.saturating_sub(radius)..(r + radius + 1).min(rows) {
            let w = weight(r.abs_diff(y));
            for (o, &v) in out[y * cols..(y + 1) * cols].iter_mut().zip(from) {
                *o += v * w;
            }
        }
    }
    out
}
