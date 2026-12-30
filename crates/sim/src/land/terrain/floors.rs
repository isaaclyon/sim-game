//! Valley floors: rivers also cut sideways and fill what they cut, so a valley that drains much
//! land has a level floor a road and a street or two fit on.

use super::super::river::ease;
use super::flow::Hold;
use super::frame::Frame;

/// Lowers the ground beside streams to them, `per` metres each way for each square root of a
/// square metre they drain, and eases it into the hillside over as much again.
pub(super) fn widen(f: &Frame, h: &mut [f32], hold: &[Hold], area: &[f32], per: f32) {
    let half = |k: usize| (per * area[k].sqrt()).min(140.0);
    let c = f.cols as i64;
    // The stream whose floor each point is on, or nearest to being on.
    let mut whose: Vec<u32> = (0..f.len() as u32).collect();
    let short = |k: usize, from: usize| {
        let (di, dj) = (
            (k % f.cols).abs_diff(from % f.cols),
            (k / f.cols).abs_diff(from / f.cols),
        );
        ((di * di + dj * dj) as f32).sqrt() * f.cell - half(from)
    };
    for back in [false, true] {
        for k in 0..f.len() as i64 {
            let i = k % c;
            let at = |k: i64| {
                if back {
                    f.len() - 1 - k as usize
                } else {
                    k as usize
                }
            };
            let me = at(k);
            let mut best = short(me, whose[me] as usize);
            for (di, dj) in [(-1, 0), (0, -1), (-1, -1), (1, -1)] {
                let n = k + di + dj * c;
                if i + di < 0 || i + di >= c || n < 0 {
                    continue;
                }
                let from = whose[at(n)];
                let gap = short(me, from as usize);
                if gap < best {
                    best = gap;
                    whose[me] = from;
                }
            }
        }
    }
    let old = h.to_vec();
    for k in 0..f.len() {
        let from = whose[k] as usize;
        let wide = half(from);
        if hold[k] != Hold::Free || from == k || wide < f.cell || old[k] <= old[from] {
            continue;
        }
        let gap = short(k, from) + wide;
        h[k] = old[from] + (old[k] - old[from]) * ease(gap, wide * 0.6, wide * 2.2);
    }
}
