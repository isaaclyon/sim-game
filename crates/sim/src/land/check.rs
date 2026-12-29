//! Whether made land is worth playing on (ADR 0080).

use super::{BED, BRINK, EDGE, LAND_CELL};

/// The middle of the map is dry this far each way, metres: room for the first streets.
const SITE: f32 = 250.0;
/// The piece of land the middle is on has at least this many square metres.
const START_AREA: f32 = 1_800_000.0;
/// No piece of land is smaller, square metres.
const LEAST_AREA: f32 = 18_000.0;
/// Every piece of land is within a bridge this long of another, metres.
const LONGEST_BRIDGE: f32 = 260.0;
/// Rivers leave the map this far from its corners, and dry land between them is this wide.
const MOUTH_GAP: f32 = 300.0;

/// Whether the land has `pieces` pieces and the promises above; why not, if not.
pub(super) fn playable(
    heights: &[i16],
    cols: u32,
    rows: u32,
    pieces: usize,
) -> Result<(), &'static str> {
    let (cols, rows) = (cols as usize, rows as usize);
    let metres = |n: usize| n as f32 * LAND_CELL;
    let cell_area = LAND_CELL * LAND_CELL;
    let land: Vec<bool> = heights.iter().map(|&h| h >= BRINK).collect();
    let (piece, sizes) = parts(&land, cols, rows);
    if sizes.len() != pieces {
        return Err("pieces of land");
    }
    if sizes.iter().any(|&n| (n as f32) * cell_area < LEAST_AREA) {
        return Err("a scrap of land");
    }
    let river: Vec<bool> = heights.iter().map(|&h| h < EDGE).collect();
    if parts(&river, cols, rows).1.len() != 1 {
        return Err("a pond");
    }
    let (ci, cj) = (cols / 2, rows / 2);
    let r = (SITE / LAND_CELL) as usize;
    if ci < r || cj < r {
        return Err("a small map");
    }
    if !(cj - r..=cj + r).all(|j| (ci - r..=ci + r).all(|i| land[j * cols + i])) {
        return Err("a wet site");
    }
    let start = piece[cj * cols + ci];
    if (sizes[start as usize] as f32) * cell_area < START_AREA {
        return Err("little land to start on");
    }
    // Round the edge of the map from a corner.
    let rim: Vec<usize> = (0..cols - 1)
        .chain((0..rows - 1).map(|j| j * cols + cols - 1))
        .chain((1..cols).rev().map(|i| (rows - 1) * cols + i))
        .chain((1..rows).rev().map(|j| j * cols))
        .collect();
    let corners = [0, cols - 1, cols + rows - 2, 2 * cols + rows - 3, rim.len()];
    let mut last = None;
    for k in (0..rim.len()).filter(|&k| !land[rim[k]]) {
        // The sea leaves where it likes, its shallows included.
        let near = k.saturating_sub(8)..(k + 9).min(rim.len());
        let sea = near.into_iter().any(|k| heights[rim[k]] < BED);
        if !sea && corners.iter().any(|&c| metres(c.abs_diff(k)) < MOUTH_GAP) {
            return Err("a river leaving by a corner");
        }
        if last.is_some_and(|l| k - l > 1 && metres(k - l) < MOUTH_GAP) {
            return Err("rivers leaving close together");
        }
        last = Some(k);
    }
    // Straight over the water along the grid, from dry to dry.
    let mut joined: Vec<u32> = (0..sizes.len() as u32).collect();
    let mut cross = |line: &mut dyn Iterator<Item = usize>| {
        let mut last: Option<(usize, u32)> = None;
        for (k, at) in line.enumerate().filter(|&(_, at)| land[at]) {
            let here = piece[at];
            if let Some((from, there)) = last
                && there != here
                && metres(k - from) <= LONGEST_BRIDGE
            {
                let (old, new) = (joined[there as usize], joined[here as usize]);
                joined
                    .iter_mut()
                    .filter(|j| **j == old)
                    .for_each(|j| *j = new);
            }
            last = Some((k, here));
        }
    };
    for j in 0..rows {
        cross(&mut (0..cols).map(|i| j * cols + i));
    }
    for i in 0..cols {
        cross(&mut (0..rows).map(|j| j * cols + i));
    }
    if joined.iter().any(|&j| j != joined[0]) {
        return Err("land no bridge reaches");
    }
    Ok(())
}

/// The connected parts of the grid points `on` marks: which one each is in, `u32::MAX` for
/// none, and how many points each has.
fn parts(on: &[bool], cols: usize, rows: usize) -> (Vec<u32>, Vec<usize>) {
    let mut part = vec![u32::MAX; on.len()];
    let mut sizes = Vec::new();
    let mut open = Vec::new();
    for first in 0..on.len() {
        if !on[first] || part[first] != u32::MAX {
            continue;
        }
        let id = sizes.len() as u32;
        part[first] = id;
        open.push(first);
        let mut size = 0;
        while let Some(at) = open.pop() {
            size += 1;
            let (i, j) = (at % cols, at / cols);
            let mut visit = |next: usize| {
                if on[next] && part[next] == u32::MAX {
                    part[next] = id;
                    open.push(next);
                }
            };
            if i > 0 {
                visit(at - 1);
            }
            if i + 1 < cols {
                visit(at + 1);
            }
            if j > 0 {
                visit(at - cols);
            }
            if j + 1 < rows {
                visit(at + cols);
            }
        }
        sizes.push(size);
    }
    (part, sizes)
}
