//! Streams (ADR 0105): where much land drains through a point, water shows. They are read from the way
//! water runs over the finished land, so each keeps to the bottom of its valley, runs downhill and
//! ends in other water. They are for looks: nothing in the town minds them.

use super::flow::{Flow, Hold};
use super::frame::{Bent, noise};
use crate::geometry::Point;
use crate::rng::mix;

/// A stream from its source down: points, and half its width at each, metres.
#[derive(Clone, Debug, Default)]
pub(crate) struct Stream {
    pub line: Vec<(Point, f32)>,
}

/// None shorter is worth drawing, metres.
const SHORTEST: f32 = 260.0;
/// It winds this often and this far to its sides, metres: no farther than its valley's floor.
const WINDS: (f32, f32) = (85.0, 34.0);
/// Half the width, metres per square root of a square metre drained, and at the least and most.
const WIDE: f32 = 0.0011;
const HALF: (f32, f32) = (1.1, 4.5);

/// The streams on a grid that water runs over as `flow` has it. One starts where `spring` square metres
/// drain. `keep` says which points to draw, for the parts another grid has more finely.
pub(super) fn trace(
    grid: &Bent,
    flow: &Flow,
    hold: &[Hold],
    (spring, seed): (f32, u64),
    keep: impl Fn(Point) -> bool,
    out: &mut Vec<Stream>,
) {
    let f = &grid.frame;
    let runs = |k: usize| hold[k] == Hold::Free && flow.area[k] >= spring;
    // The greater of the streams that meet goes on; the others end there.
    let mut main = vec![usize::MAX; f.len()];
    for k in (0..f.len()).filter(|&k| runs(k)) {
        let to = flow.to[k] as usize;
        if main[to] == usize::MAX || flow.area[k] > flow.area[main[to]] {
            main[to] = k;
        }
    }
    let half = |k: usize| (WIDE * flow.area[k].sqrt()).clamp(HALF.0, HALF.1);
    for &k in &flow.order {
        let k = k as usize;
        let to = flow.to[k] as usize;
        if !runs(k) || (runs(to) && main[to] == k) {
            continue;
        }
        // From its end up.
        let mut line = vec![(grid.at(to), half(k))];
        let mut at = k;
        while at != usize::MAX {
            line.push((grid.at(at), half(at)));
            at = main[at];
        }
        line.reverse();
        // The parts of it that are wanted, with the next point each way so that they join up.
        let mut part: Vec<(Point, f32)> = Vec::new();
        for n in 0..line.len() {
            let on = |n: usize| line.get(n).is_some_and(|v| keep(v.0));
            if on(n) || on(n + 1) || (n > 0 && on(n - 1)) {
                part.push(line[n]);
            }
            if n + 1 == line.len() || (!on(n) && !on(n + 1)) {
                finish(std::mem::take(&mut part), f.cell, seed, out);
            }
        }
    }
}

fn finish(line: Vec<(Point, f32)>, cell: f32, seed: u64, out: &mut Vec<Stream>) {
    if (line.len() as f32) * cell < SHORTEST {
        return;
    }
    // Off the grid's eight ways; the ends stay where they are.
    let mut line = line;
    for reach in [3usize, 2] {
        let old = line.clone();
        let n = old.len();
        for (k, at) in line.iter_mut().enumerate() {
            let r = reach.min(k).min(n - 1 - k);
            let (mut x, mut y) = (0.0, 0.0);
            for (p, _) in &old[k - r..=k + r] {
                x += p.0;
                y += p.1;
            }
            let all = (2 * r + 1) as f32;
            at.0 = (x / all, y / all);
        }
    }
    // Over level ground it would run as straight as a ditch. Moved by where they are, streams that meet
    // still do.
    for (p, _) in &mut line {
        let by = |n: u64| (noise(mix(seed, n), *p, WINDS.0) - 0.5) * WINDS.1;
        *p = (p.0 + by(70), p.1 + by(71));
    }
    let last = line.len() - 1;
    let line = (line.into_iter().enumerate())
        .filter(|(k, _)| k % 2 == 0 || *k == last)
        .map(|(_, v)| v)
        .collect();
    out.push(Stream { line });
}
