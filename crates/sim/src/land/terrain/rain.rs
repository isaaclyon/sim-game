//! Finishing erosion, for comparison only: single drops of rain that roll downhill, pick soil up
//! where they speed up and leave it where they slow down. Written from the idea in Beyer's thesis
//! (2015); a square root is all it needs.

use super::frame::Frame;
use crate::rng::mix;

/// Cells a drop rolls at most.
const LIFE: usize = 48;
/// How much a drop keeps of its way, takes up of what it could, and lets go of what it cannot.
const KEEP: f32 = 0.25;
const TAKE: f32 = 0.25;
const DROP: f32 = 0.2;

/// Lets `drops` fall on `h`, never on what is `wet`.
pub(super) fn fall(f: &Frame, h: &mut [f32], wet: &[bool], drops: u32, seed: u64) {
    let (c, r) = (f.cols, f.rows);
    let (w, d) = ((c - 2) as f32, (r - 2) as f32);
    for n in 0..drops {
        let dice = mix(seed, u64::from(n));
        let mut x = (dice & 0xffff) as f32 / 65_536.0 * w;
        let mut y = (dice >> 16 & 0xffff) as f32 / 65_536.0 * d;
        let (mut dx, mut dy, mut speed, mut water, mut soil) =
            (0.0f32, 0.0f32, 1.0f32, 1.0f32, 0.0f32);
        for _ in 0..LIFE {
            let k = y as usize * c + x as usize;
            if wet[k] {
                break;
            }
            let (u, v) = (x.fract(), y.fract());
            let share = [(1.0 - u) * (1.0 - v), u * (1.0 - v), (1.0 - u) * v, u * v];
            let at = [k, k + 1, k + c, k + c + 1];
            let height: f32 = (0..4).map(|i| h[at[i]] * share[i]).sum();
            let gx = (h[k + 1] - h[k]) * (1.0 - v) + (h[k + c + 1] - h[k + c]) * v;
            let gy = (h[k + c] - h[k]) * (1.0 - u) + (h[k + c + 1] - h[k + 1]) * u;
            dx = dx * KEEP - gx * (1.0 - KEEP);
            dy = dy * KEEP - gy * (1.0 - KEEP);
            let long = (dx * dx + dy * dy).sqrt();
            if long < 1e-5 {
                break;
            }
            (dx, dy) = (dx / long, dy / long);
            (x, y) = (x + dx, y + dy);
            if x < 0.0 || y < 0.0 || x >= w || y >= d {
                break;
            }
            let (m, u, v) = (y as usize * c + x as usize, x.fract(), y.fract());
            let next = (h[m] * (1.0 - u) + h[m + 1] * u) * (1.0 - v)
                + (h[m + c] * (1.0 - u) + h[m + c + 1] * u) * v;
            let fell = height - next;
            let room = fell.max(0.02) * speed * water * 0.6;
            let moved = if fell < 0.0 {
                soil.min(-fell)
            } else if soil > room {
                (soil - room) * DROP
            } else {
                -((room - soil) * TAKE).min(fell)
            };
            soil -= moved;
            for i in 0..4 {
                if !wet[at[i]] {
                    h[at[i]] = (h[at[i]] + moved * share[i]).max(0.0);
                }
            }
            speed = (speed * speed + fell).max(0.0).sqrt().min(6.0);
            water *= 0.97;
        }
    }
}
