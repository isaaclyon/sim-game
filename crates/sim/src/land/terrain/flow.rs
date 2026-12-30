//! Rivers wearing the land down: the stream power law, solved as Braun and Willett (2013) do, over
//! an order of the points from a priority flood (Barnes et al. 2014), written from the papers.
//!
//! The law is `dh/dt = U - K A^m S^n`. With `m = 1/2` and `n = 1` one implicit step needs one square
//! root a point, so it follows the generator's rule and is stable however long the step is.

use super::frame::Frame;
use super::shape::Rock;
use crate::rng::mix;

/// What may happen to a point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Hold {
    /// Rises and is worn down.
    Free,
    /// Water ends here: it never moves and everything drains to one of these.
    Base,
}

const STEPS: [(i32, i32); 8] = [
    (1, 0),
    (-1, 0),
    (0, 1),
    (0, -1),
    (1, 1),
    (-1, -1),
    (1, -1),
    (-1, 1),
];
/// Heights are sorted into steps this big, metres.
const NOTCH: f32 = 0.05;
const NONE: u32 = u32::MAX;
/// Water runs at least this steeply once a hollow has silted up, so that no pit is left.
const TRICKLE: f32 = 0.0004;

pub(super) struct Flow {
    /// Every point, each after the one it drains to.
    pub order: Vec<u32>,
    /// The point each drains to; itself where water ends.
    pub to: Vec<u32>,
    /// Square metres that drain through each point.
    pub area: Vec<f32>,
    first: Vec<u32>,
    last: Vec<u32>,
    next: Vec<u32>,
    seen: Vec<u8>,
}

impl Flow {
    pub fn new(n: usize) -> Self {
        Self {
            order: Vec::with_capacity(n),
            to: vec![0; n],
            area: vec![0.0; n],
            first: Vec::new(),
            last: Vec::new(),
            next: vec![NONE; n],
            seen: vec![0; n],
        }
    }

    /// Works out which way water runs. Of the ways down it mostly takes the steepest, but `luck`
    /// (0 to 1) lets others win: on a grid, water that always takes the steepest of eight ways
    /// draws straight valleys along them.
    pub fn route(
        &mut self,
        f: &Frame,
        h: &[f32],
        hold: &[Hold],
        inflow: &[f32],
        seed: u64,
        luck: f32,
    ) {
        const WAITING: u8 = 1;
        const DONE: u8 = 2;
        self.order.clear();
        self.seen.fill(0);
        self.first.iter_mut().for_each(|v| *v = NONE);
        self.last.iter_mut().for_each(|v| *v = NONE);
        let notch = |v: f32| (v.max(0.0) / NOTCH) as usize;
        for k in (0..h.len()).filter(|&k| hold[k] == Hold::Base) {
            self.to[k] = k as u32;
            self.seen[k] = WAITING;
            self.push(notch(h[k]), k as u32);
        }
        let mut level = 0;
        while level < self.first.len() {
            let k = self.first[level];
            if k == NONE {
                level += 1;
                continue;
            }
            self.first[level] = self.next[k as usize];
            let k = k as usize;
            self.seen[k] = DONE;
            self.order.push(k as u32);
            let (i, j) = ((k % f.cols) as i32, (k / f.cols) as i32);
            let dice = mix(seed, k as u64);
            let mut best = 0.0;
            for (d, &(di, dj)) in STEPS.iter().enumerate() {
                let (ni, nj) = (i + di, j + dj);
                if ni < 0 || nj < 0 || ni >= f.cols as i32 || nj >= f.rows as i32 {
                    continue;
                }
                let n = nj as usize * f.cols + ni as usize;
                match self.seen[n] {
                    DONE if hold[k] != Hold::Base && h[n] < h[k] => {
                        let fall = (h[k] - h[n]) * if d < 4 { 1.0 } else { DIAGONAL };
                        let roll = (dice >> (8 * d) & 0xff) as f32 / 255.0;
                        let score = fall * (1.0 - luck * roll);
                        if score > best {
                            best = score;
                            self.to[k] = n as u32;
                        }
                    }
                    0 => {
                        // Until a way down is found, back the way the flood came: over the
                        // lowest edge of the hollow this lies in.
                        self.to[n] = k as u32;
                        self.seen[n] = WAITING;
                        self.push(notch(h[n]).max(level), n as u32);
                    }
                    _ => {}
                }
            }
        }
        for (a, more) in self.area.iter_mut().zip(inflow) {
            *a = f.cell * f.cell + more;
        }
        for &k in self.order.iter().rev() {
            let to = self.to[k as usize];
            if to != k {
                self.area[to as usize] += self.area[k as usize];
            }
        }
    }

    fn push(&mut self, level: usize, k: u32) {
        if level >= self.first.len() {
            self.first.resize(level + 1, NONE);
            self.last.resize(level + 1, NONE);
        }
        self.next[k as usize] = NONE;
        if self.first[level] == NONE {
            self.first[level] = k;
        } else {
            self.next[self.last[level] as usize] = k;
        }
        self.last[level] = k;
    }

    /// Metres from `k` to where it drains.
    pub fn run(&self, f: &Frame, k: usize) -> f32 {
        let gap = k.abs_diff(self.to[k] as usize);
        if gap == 1 || gap == f.cols {
            f.cell
        } else {
            f.cell * 2f32.sqrt()
        }
    }

    /// Raises what lies too low for water to run off it.
    pub fn fill(&self, f: &Frame, h: &mut [f32], hold: &[Hold]) {
        for &k in &self.order {
            let k = k as usize;
            if hold[k] == Hold::Free {
                h[k] = h[k].max(h[self.to[k] as usize] + TRICKLE * self.run(f, k));
            }
        }
    }

    /// One step of `time`: the land rises by `uplift` and its rivers cut down. `steepest` is what
    /// loose rock stands at, metres a metre; anything steeper has slid (thermal erosion).
    pub fn wear(
        &self,
        f: &Frame,
        h: &mut [f32],
        hold: &[Hold],
        uplift: &[f32],
        time: f32,
        rock: &Rock,
    ) {
        let (soft, steepest, dry) = (rock.soft(), rock.steepest, rock.dry());
        for &k in &self.order {
            let k = k as usize;
            if hold[k] != Hold::Free {
                continue;
            }
            let run = self.run(f, k);
            let below = h[self.to[k] as usize];
            let raised = h[k] + uplift[k] * time;
            let cut = soft * time * (self.area[k] - dry).max(0.0).sqrt() / run;
            let worn = (raised + cut * below) / (1.0 + cut);
            h[k] = worn.clamp(below + TRICKLE * run, below + steepest * run);
        }
    }
}

const DIAGONAL: f32 = std::f32::consts::FRAC_1_SQRT_2;
