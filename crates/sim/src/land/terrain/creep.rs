//! Hillslope diffusion: soil creeping downhill, `dh/dt = D ∇²h`, which rounds ridges and hillsides
//! where little water runs. Solved implicitly along rows and then columns, so a step may be long.

use super::frame::Frame;

/// The longest single step, in cells squared. Rows and then columns are not quite both at once: beside
/// streams, which are held, long steps leave crosses and straight creases along the grid, and short
/// ones wipe them out again.
pub(super) const LONG: f32 = 4.0;
pub(super) const SHORT: f32 = 0.8;

/// Lets soil creep for one step. `much` is `D` times the step, square metres. Points that are `held`
/// keep their height and their neighbours creep towards it; nothing crosses the grid's edge.
/// `loose` is how much more or less than that each point's soil creeps.
pub(super) fn creep(
    f: &Frame,
    h: &mut [f32],
    held: &[bool],
    loose: &[f32],
    much: f32,
    longest: f32,
) {
    let all = much / (f.cell * f.cell);
    let steps = (all / longest).ceil() as u32;
    let mut c = vec![0.0f32; h.len()];
    for n in 0..steps {
        // Turn about, as whichever goes first counts for more.
        let r = all / steps as f32;
        if n % 2 == 0 {
            along(f, h, held, (loose, r), &mut c);
            across(f, h, held, (loose, r), &mut c);
        } else {
            across(f, h, held, (loose, r), &mut c);
            along(f, h, held, (loose, r), &mut c);
        }
    }
}

/// Thomas' algorithm for each row.
fn along(f: &Frame, h: &mut [f32], held: &[bool], (loose, r): (&[f32], f32), c: &mut [f32]) {
    let n = f.cols;
    let r = r / 2.0;
    for (((h, held), c), loose) in (h.chunks_exact_mut(n).zip(held.chunks_exact(n)))
        .zip(c.chunks_exact_mut(n))
        .zip(loose.chunks_exact(n))
    {
        let (mut cl, mut hl) = (0.0, 0.0);
        for i in 0..n {
            if held[i] {
                c[i] = 0.0;
            } else {
                let with = |k: usize| r * (loose[i] + loose[k]);
                let left = if i > 0 { with(i - 1) } else { 0.0 };
                let right = if i + 1 < n { with(i + 1) } else { 0.0 };
                let m = 1.0 / (1.0 + left + right - left * cl);
                c[i] = right * m;
                h[i] = (h[i] + left * hl) * m;
            }
            (cl, hl) = (c[i], h[i]);
        }
        for i in (0..n - 1).rev() {
            h[i] += c[i] * h[i + 1];
        }
    }
}

/// The same for each column, a row at a time to keep memory in order.
fn across(f: &Frame, h: &mut [f32], held: &[bool], (loose, r): (&[f32], f32), c: &mut [f32]) {
    let n = f.cols;
    let r = r / 2.0;
    for j in 0..f.rows {
        for i in 0..n {
            let k = j * n + i;
            let with = |m: usize| r * (loose[k] + loose[m]);
            let below = if j > 0 { with(k - n) } else { 0.0 };
            let above = if j + 1 < f.rows { with(k + n) } else { 0.0 };
            if held[k] {
                c[k] = 0.0;
                continue;
            }
            let (cl, hl) = if j > 0 {
                (c[k - n], h[k - n])
            } else {
                (0.0, 0.0)
            };
            let m = 1.0 / (1.0 + below + above - below * cl);
            c[k] = above * m;
            h[k] = (h[k] + below * hl) * m;
        }
    }
    for k in (0..h.len() - n).rev() {
        h[k] += c[k] * h[k + n];
    }
}

/// Eases slopes that come near `limit` towards what the land is like some way round them. Cutting them to
/// size would leave a pyramid with its edges along the grid, and letting them slide until they fit
/// leaves steps.
pub(super) fn slump(f: &Frame, h: &mut [f32], held: &[bool], limit: f32) {
    /// How far round, metres, and from which share of the limit.
    const ROUND: f32 = 150.0;
    const FROM: f32 = 0.5;
    let (c, n) = (f.cols, h.len());
    let reach = (ROUND / f.cell) as usize;
    let mut much = vec![0.0f32; n];
    for _ in 0..2 {
        for (k, much) in much.iter_mut().enumerate() {
            let (i, j) = (k % c, k / c);
            let x = h[if i + 1 < c { k + 1 } else { k }] - h[if i > 0 { k - 1 } else { k }];
            let y = h[if j + 1 < f.rows { k + c } else { k }] - h[if j > 0 { k - c } else { k }];
            let fall = (x * x + y * y).sqrt() / (2.0 * f.cell * limit);
            *much = ((fall - FROM) * 2.0).clamp(0.0, 1.0);
        }
        even(f, &mut much, reach);
        let mut round = h.to_vec();
        even(f, &mut round, reach);
        for k in (0..n).filter(|&k| !held[k]) {
            h[k] += (round[k] - h[k]) * (1.6 * much[k]).min(1.0);
        }
    }
}

/// Evens values out over `reach` points each way, twice, so that no square shows.
fn even(f: &Frame, v: &mut [f32], reach: usize) {
    let mut line = Vec::new();
    for _ in 0..2 {
        for (step, count, lines, next) in [(1, f.cols, f.rows, f.cols), (f.cols, f.rows, f.cols, 1)]
        {
            for l in 0..lines {
                let start = l * next;
                line.clear();
                line.extend((0..count).map(|i| v[start + i * step]));
                let at = |i: isize| line[i.clamp(0, count as isize - 1) as usize];
                let r = reach as isize;
                let mut sum: f32 = (-r..=r).map(at).sum();
                for i in 0..count {
                    v[start + i * step] = sum / (2 * reach + 1) as f32;
                    sum += at(i as isize + r + 1) - at(i as isize - r);
                }
            }
        }
    }
}

/// Rounds off the brinks of beds of rock, `much` of the way: a cliff a single cell wide would run
/// across the grid in steps.
pub(super) fn weather(f: &Frame, h: &mut [f32], much: f32) {
    let mut before = vec![0.0; h.len()];
    for (step, count) in [(1, f.cols), (f.cols, f.rows)] {
        before.copy_from_slice(h);
        for k in 0..h.len() {
            let at = k / step % count;
            if at > 0 && at + 1 < count {
                let even = 0.25 * (before[k - step] + before[k + step]) + 0.5 * before[k];
                h[k] += (even - before[k]) * much;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creep_rounds_a_spike_and_keeps_its_soil() {
        let f = Frame {
            x0: 0.0,
            y0: 0.0,
            cell: 16.0,
            cols: 41,
            rows: 41,
        };
        let mut h = vec![0.0; f.len()];
        h[20 * 41 + 20] = 100.0;
        creep(
            &f,
            &mut h,
            &vec![false; f.len()],
            &vec![1.0; f.len()],
            2000.0,
            LONG,
        );
        let sum: f32 = h.iter().sum();
        assert!((sum - 100.0).abs() < 0.1, "{sum}");
        assert!(h[20 * 41 + 20] < 20.0 && h.iter().all(|&v| v >= 0.0));
    }

    #[test]
    fn held_points_stay_where_they_are() {
        let f = Frame {
            x0: 0.0,
            y0: 0.0,
            cell: 16.0,
            cols: 9,
            rows: 9,
        };
        let mut h = vec![10.0; f.len()];
        let mut held = vec![false; f.len()];
        (h[40], held[40]) = (0.0, true);
        creep(&f, &mut h, &held, &vec![1.0; 81], 500.0, LONG);
        assert_eq!(h[40], 0.0);
        assert!(h[41] < 10.0 && h[0] > h[41]);
    }
}
