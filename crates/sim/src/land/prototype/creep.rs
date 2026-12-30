//! Hillslope diffusion: soil creeping downhill, `dh/dt = D ∇²h`, which rounds ridges and hillsides
//! where little water runs. Solved implicitly along rows and then columns, so a step may be long.

use super::frame::Frame;

/// The longest single step, in cells squared: longer ones leave marks along the grid.
const LONGEST: f32 = 4.0;

/// Lets soil creep for one step. `much` is `D` times the step, square metres. Points that are `held`
/// keep their height and their neighbours creep towards it; nothing crosses the grid's edge.
pub(super) fn creep(f: &Frame, h: &mut [f32], held: &[bool], much: f32) {
    let all = much / (f.cell * f.cell);
    let steps = (all / LONGEST).ceil() as u32;
    let mut c = vec![0.0f32; h.len()];
    for n in 0..steps {
        // Turn about, as whichever goes first counts for more.
        let r = all / steps as f32;
        if n % 2 == 0 {
            along(f, h, held, r, &mut c);
            across(f, h, held, r, &mut c);
        } else {
            across(f, h, held, r, &mut c);
            along(f, h, held, r, &mut c);
        }
    }
}

/// Thomas' algorithm for each row.
fn along(f: &Frame, h: &mut [f32], held: &[bool], r: f32, c: &mut [f32]) {
    let n = f.cols;
    for ((h, held), c) in
        (h.chunks_exact_mut(n).zip(held.chunks_exact(n))).zip(c.chunks_exact_mut(n))
    {
        let (mut cl, mut hl) = (0.0, 0.0);
        for i in 0..n {
            if held[i] {
                c[i] = 0.0;
            } else {
                let left = if i > 0 { r } else { 0.0 };
                let right = if i + 1 < n { r } else { 0.0 };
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
fn across(f: &Frame, h: &mut [f32], held: &[bool], r: f32, c: &mut [f32]) {
    let n = f.cols;
    for j in 0..f.rows {
        let below = if j > 0 { r } else { 0.0 };
        let above = if j + 1 < f.rows { r } else { 0.0 };
        for i in 0..n {
            let k = j * n + i;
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
        creep(&f, &mut h, &vec![false; f.len()], 2000.0);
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
        creep(&f, &mut h, &held, 500.0);
        assert_eq!(h[40], 0.0);
        assert!(h[41] < 10.0 && h[0] > h[41]);
    }
}
