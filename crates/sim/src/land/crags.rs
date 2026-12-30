//! The small shapes of a seashore (ADR 0101): rugged stretches with points, coves, inlets and islets,
//! and smooth ones between them where beaches belong. `coasts` says where the shore runs; this
//! moves it sideways. Only adds, multiplies, divides and takes square roots, as `coasts` does.

use super::canvas::{Pull, smooth};
use super::coasts::{bump, islet};
use super::courses::{Dice, Plan};
use crate::geometry::{Point, dist, lerp, project};
use crate::rng::{Rng, mix};

/// Points of the shore are about this far apart before they are moved, metres.
const STEP: f32 = 10.0;
/// How long rugged and smooth stretches are, metres.
const RUGGED: (f32, f32) = (900.0, 2100.0);
const SMOOTH: (f32, f32) = (650.0, 1500.0);
/// Ruggedness comes and goes over this far, metres.
const EASE: f32 = 260.0;
/// What is left of it on a smooth stretch.
const CALM: f32 = 0.05;
/// How rugged the end of a peninsula is: more than anywhere else, or it is a plain round one.
const TIP: f32 = 1.4;
/// Points and round coves: metres between them, and how far they move the shore.
const RIDGES: [(f32, f32); 2] = [(1050.0, 230.0), (430.0, 110.0)];
/// Smaller unevenness, the same.
const WAVES: [(f32, f32); 2] = [(190.0, 30.0), (90.0, 8.0)];
/// How far the shore is moved along itself, so that points and coves lean.
const LEAN: [(f32, f32); 2] = [(520.0, 130.0), (190.0, 22.0)];
/// Inlets and headlands of their own stand this far apart on a rugged stretch, metres.
const APART: (f32, f32) = (520.0, 1150.0);
/// Water of this many metres all round fits this far off every part of the shore. The bed there is
/// as deep as the sea's, so the banks count as seashore: no cove or inlet is too narrow for that.
const ROOM: (f32, f32) = (38.0, 52.0);
/// Land with sea on both sides is at least this wide, metres, and this many times as long as wide
/// before it counts as such.
const POINT: (f32, f32) = (64.0, 2.8);
/// The shore is as `coasts` has it this near a river or an island, and free from the second.
const FIXED: (f32, f32) = (150.0, 480.0);
/// The same from the edge of the map, so that it leaves straight.
const EDGE: (f32, f32) = (70.0, 380.0);
/// Nothing brings the sea closer to the middle than this each way, metres.
const SITE: f32 = 345.0;
/// Water between an islet and the shore, metres: no lot reaches over it, any bridge does.
const CHANNEL: (f32, f32) = (84.0, 128.0);

/// Smooth random numbers along a line, -1 to 1, one for every `step` metres.
struct Noise {
    step: f32,
    values: Vec<f32>,
}

impl Noise {
    fn new(rng: &mut Rng, step: f32, length: f32) -> Self {
        let n = (length / step) as usize + 3;
        let values = (0..n).map(|_| rng.range(-1.0, 1.0)).collect();
        Self { step, values }
    }

    fn at(&self, along: f32) -> f32 {
        let t = along / self.step;
        let k = (t as usize).min(self.values.len() - 2);
        let (a, b) = (self.values[k], self.values[k + 1]);
        a + (b - a) * ease(t - k as f32, (0.0, 1.0))
    }
}

/// 0 up to the first of `span`, 1 from the second, smooth between.
fn ease(v: f32, span: (f32, f32)) -> f32 {
    let t = ((v - span.0) / (span.1 - span.0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// An inlet, if `out` is negative, or a headland.
struct Cut {
    at: f32,
    half: f32,
    out: f32,
    lean: f32,
}

/// The coast of a plan, ready to draw.
pub(super) struct Coast {
    pub shore: Vec<Point>,
    pub islands: Vec<Vec<Pull>>,
    /// How many islets were added to the plan's islands.
    pub islets: usize,
}

/// The coast of `plan`, as rugged as `loose` says, on a map that ends `half` metres from its middle
/// each way. Draws from a stream of its own, so that nothing else on the map depends on it.
pub(super) fn coast(plan: &Plan, rng: &Rng, loose: f32, half: Point) -> Option<Coast> {
    let (course, behind) = plan.sea.as_ref()?;
    let mut rng = Rng::new(mix(rng.clone().next_u64(), 0x6372_6167_7300));
    let base = Base::new(&smooth(course), behind);
    // The end of a peninsula is what a town there looks out on: always rugged.
    let strength = stretches(&mut rng, base.length(), behind.is_empty());
    let courses = || plan.rivers.iter().chain(&plan.islands);
    let rough: Vec<f32> = (base.line.iter().zip(&base.along))
        .map(|(&p, &along)| {
            let away = courses()
                .map(|c| from_course(p, c))
                .fold(f32::MAX, f32::min);
            strength(along) * ease(away, FIXED) * ease(rim(p, half), EDGE) * loose
        })
        .collect();
    let moves = moves(&mut rng, &base, &rough);
    let shore = base.settle(&moves);
    let mut islands: Vec<Vec<Pull>> = (plan.islands.iter())
        .map(|c| clear_of(&shore, uneven(&mut rng, &smooth(c), loose)))
        .collect();
    let mut dice = Dice {
        rng: &mut rng,
        loose,
    };
    let islets = if loose > 0.0 { dice.rng.below(3) } else { 0 };
    for _ in 0..islets {
        for _ in 0..20 {
            // Off the points, where the shore is at its most rugged.
            let k = dice.rng.below(shore.len() as u32) as usize;
            if rough[k] < 0.5 || moves[k].0 < 20.0 {
                continue;
            }
            let mid = dice.rng.range(80.0, 104.0);
            let off = mid + dice.rng.range(CHANNEL.0, CHANNEL.1);
            let len = dice.rng.range(70.0, 125.0);
            let (out, along) = (base.out[k], (-base.out[k].1, base.out[k].0));
            let c = (shore[k].0 + out.0 * off, shore[k].1 + out.1 * off);
            let tilt = dice.rng.range(-0.6, 0.6);
            let l = (1.0 + tilt * tilt).sqrt();
            let dir = ((along.0 + out.0 * tilt) / l, (along.1 + out.1 * tilt) / l);
            let course = smooth(&islet(&mut dice, c.0, c.1, dir, len, mid));
            let new = uneven(dice.rng, &course, loose);
            let apart = |c: &Vec<Pull>| new.iter().all(|&(p, w)| from_course(p, c) - w > 160.0);
            if (CHANNEL.0..CHANNEL.1).contains(&channel(&shore, &new).0)
                && rim(c, half) > 420.0
                && plan.rivers.iter().chain(&islands).all(apart)
            {
                islands.push(new);
                break;
            }
        }
    }
    let islets = islands.len() - plan.islands.len();
    Some(Coast {
        shore,
        islands,
        islets,
    })
}

/// How wide the water between an island and the shore is, and the point of the shore there.
fn channel(shore: &[Point], island: &[Pull]) -> (f32, Point) {
    let c = island[island.len() / 2].0;
    (shore.iter())
        .filter(|&&p| dist(p, c) < 600.0)
        .map(|&p| (from_course(p, island), p))
        .fold((f32::MAX, c), |a, b| if b.0 < a.0 { b } else { a })
}

/// An island moved out until there is a channel between it and the whole shore.
fn clear_of(shore: &[Point], mut island: Vec<Pull>) -> Vec<Pull> {
    for _ in 0..8 {
        let (gap, on) = channel(shore, &island);
        if gap >= CHANNEL.0 {
            break;
        }
        let c = island[island.len() / 2].0;
        let by = (CHANNEL.0 + 5.0 - gap) / dist(c, on).max(1.0);
        for (p, _) in &mut island {
            *p = (p.0 + (c.0 - on.0) * by, p.1 + (c.1 - on.1) * by);
        }
    }
    island
}

/// How far inside the edge of the map a point is.
fn rim(p: Point, half: Point) -> f32 {
    (half.0 - p.0.abs()).min(half.1 - p.1.abs())
}

/// Metres from the edge of a course, near enough: from the straight lines between its points.
fn from_course(p: Point, course: &[Pull]) -> f32 {
    course.windows(2).fold(f32::MAX, |best, w| {
        let ((a, wa), (b, wb)) = (w[0], w[1]);
        let t = project(a, b, p);
        best.min(dist(p, lerp(a, b, t)) - (wa + (wb - wa) * t))
    })
}

/// An island's course with a shore that is not quite even.
fn uneven(rng: &mut Rng, course: &[Pull], loose: f32) -> Vec<Pull> {
    let far = course.len() as f32 * STEP;
    let [x, y, w] = [70.0, 70.0, 55.0].map(|step| Noise::new(rng, step, far));
    let (mut out, mut along): (Vec<Pull>, f32) = (Vec::new(), 0.0);
    for &(p, half) in course {
        if let Some(&(q, _)) = out.last() {
            if dist(p, q) < STEP {
                continue;
            }
            along += STEP;
        }
        let by = half * loose;
        out.push((
            (p.0 + x.at(along) * by * 0.22, p.1 + y.at(along) * by * 0.22),
            half + w.at(along) * by * 0.2,
        ));
    }
    out
}

/// How rugged the shore is at each distance along it: rugged and smooth stretches in turn.
fn stretches(rng: &mut Rng, length: f32, rugged_middle: bool) -> impl Fn(f32) -> f32 + use<> {
    // Where each stretch ends and how rugged it is.
    let mut ends: Vec<(f32, f32)> = Vec::new();
    let mut rugged = rng.below(2) == 0;
    let mut at = -rng.range(0.0, 900.0);
    while at < length {
        let span = if rugged { RUGGED } else { SMOOTH };
        at += rng.range(span.0, span.1);
        let strength = if rugged { rng.range(0.7, 1.0) } else { CALM };
        ends.push((at, strength));
        rugged = !rugged;
    }
    let middle = length / 2.0 + rng.range(-250.0, 250.0);
    move |along| {
        // Strength changes evenly about the end of each stretch.
        let k = ends.partition_point(|e| e.0 + EASE / 2.0 < along);
        let here = ends[k.min(ends.len() - 1)];
        let next = ends[(k + 1).min(ends.len() - 1)].1;
        let t = ease(along, (here.0 - EASE / 2.0, here.0 + EASE / 2.0));
        let strength = here.1 + (next - here.1) * t;
        if rugged_middle {
            strength.max(TIP * (1.0 - ease((along - middle).abs(), (600.0, 1300.0))))
        } else {
            strength
        }
    }
}

/// How far each point of the shore moves, out to sea and along the shore.
fn moves(rng: &mut Rng, base: &Base, rough: &[f32]) -> Vec<(f32, f32)> {
    let length = base.length();
    let mut noise = |(step, by): (f32, f32)| (Noise::new(rng, step, length), by);
    let (ridges, waves, leans) = (
        RIDGES.map(&mut noise),
        WAVES.map(&mut noise),
        LEAN.map(&mut noise),
    );
    let mut cuts = Vec::new();
    let mut at = rng.range(0.0, APART.1);
    while at < length {
        let inlet = rng.below(5) < 3;
        // Small ones are common, and an inlet can reach far in.
        let size = rng.unit() * rng.unit();
        let (half, out) = if inlet {
            (105.0 + 130.0 * size, -(110.0 + 390.0 * size))
        } else {
            (95.0 + 110.0 * size, 90.0 + 210.0 * size)
        };
        cuts.push(Cut {
            at,
            half,
            out,
            lean: rng.range(-0.45, 0.45) * out,
        });
        at += rng.range(APART.0, APART.1);
    }
    (base.along.iter().zip(rough))
        .map(|(&s, &rough)| {
            let sum = |of: &[(Noise, f32)]| of.iter().map(|(n, by)| n.at(s) * by).sum::<f32>();
            // Sharp towards the sea and round towards the land, about as far out as in.
            let ridge: f32 = (ridges.iter())
                .map(|(n, by)| (0.8 - 2.0 * n.at(s).abs()) * by)
                .sum();
            let (mut out, mut lean) = (ridge + sum(&waves), sum(&leans));
            for c in &cuts {
                let b = bump(s, c.at, c.half);
                out += c.out * b;
                lean += c.lean * b;
            }
            (out * rough, lean * rough)
        })
        .collect()
}

/// The shore before it is moved.
struct Base {
    line: Vec<Point>,
    /// Metres along it, and the way out to sea, at each point.
    along: Vec<f32>,
    out: Vec<Point>,
    /// 1 if the sea is to the right of the line, -1 if to the left.
    side: f32,
}

/// Metres along a line at each of its points.
fn lengths(line: &[Point]) -> Vec<f32> {
    let mut at = 0.0;
    (0..line.len())
        .map(|k| {
            at += dist(line[k], line[k.saturating_sub(1)]);
            at
        })
        .collect()
}

/// The unit direction to the right of a line at each of its points, times `side`.
fn beside(line: &[Point], side: f32, reach: usize) -> Vec<Point> {
    (0..line.len())
        .map(|k| {
            let (a, b) = (
                line[k.saturating_sub(reach)],
                line[(k + reach).min(line.len() - 1)],
            );
            let l = dist(a, b).max(1e-3) * side;
            ((b.1 - a.1) / l, (a.0 - b.0) / l)
        })
        .collect()
}

impl Base {
    fn new(course: &[Pull], behind: &[Point]) -> Self {
        let mut line: Vec<Point> = Vec::new();
        for &(p, _) in course {
            if line.last().is_none_or(|&q| dist(p, q) >= STEP) {
                line.push(p);
            }
        }
        let along = lengths(&line);
        // The land is inside the ring that `behind` closes: on the left if it runs that way round.
        let ring: Vec<Point> = line.iter().chain(behind).copied().collect();
        let twice_area: f32 = (0..ring.len())
            .map(|k| (ring[k], ring[(k + 1) % ring.len()]))
            .map(|(a, b)| a.0 * b.1 - b.0 * a.1)
            .sum();
        let side = if twice_area > 0.0 { 1.0 } else { -1.0 };
        let out = beside(&line, side, 3);
        Self {
            line,
            along,
            out,
            side,
        }
    }

    fn length(&self) -> f32 {
        self.along[self.along.len() - 1]
    }

    /// The shore moved by `moves`, less so wherever it would pinch, cross itself or come too close
    /// to the middle.
    fn settle(&self, moves: &[(f32, f32)]) -> Vec<Point> {
        let mut share = vec![1f32; moves.len()];
        for round in 0.. {
            let line: Vec<Point> = (0..moves.len())
                .map(|k| {
                    let (p, o) = (self.line[k], self.out[k]);
                    let (a, b) = (moves[k].0 * share[k], moves[k].1 * share[k]);
                    (p.0 + o.0 * a - o.1 * b, p.1 + o.1 * a + o.0 * b)
                })
                .collect();
            let bad = self.pinched(&line);
            if round == 24 || !bad.contains(&true) {
                return line;
            }
            // Less by a quarter there, and by ever less over the next stretch on both sides.
            let mut away = vec![f32::MAX; bad.len()];
            let mut last = f32::MIN;
            for k in 0..bad.len() {
                last = if bad[k] { self.along[k] } else { last };
                away[k] = self.along[k] - last;
            }
            last = f32::MAX;
            for k in (0..bad.len()).rev() {
                last = if bad[k] { self.along[k] } else { last };
                away[k] = away[k].min(last - self.along[k]);
                share[k] *= 0.75 + 0.25 * ease(away[k], (0.0, 160.0));
            }
        }
        unreachable!("the last round returns")
    }

    /// Where a moved shore is too narrow, on land or water, or too close to the middle.
    fn pinched(&self, line: &[Point]) -> Vec<bool> {
        let along = lengths(line);
        let out = beside(line, self.side, 2);
        let near = Near::new(line);
        let mut bad = vec![false; line.len()];
        for (a, (&p, &o)) in line.iter().zip(&out).enumerate() {
            let room = WAYS.iter().any(|&(x, y)| {
                let way = (o.0 * x - o.1 * y, o.1 * x + o.0 * y);
                let c = (p.0 + way.0 * ROOM.1, p.1 + way.1 * ROOM.1);
                near.around(c).all(|b| dist(c, line[b]) >= ROOM.0)
            });
            if !room || p.0.abs().max(p.1.abs()) < SITE {
                bad[a] = true;
            }
            for b in near.around(p).filter(|&b| b > a) {
                let q = line[b];
                let land = (q.0 - p.0) * o.0 + (q.1 - p.1) * o.1 < 0.0;
                let round = along[b] - along[a];
                if land && round > POINT.0 * POINT.1 && dist(p, q) < POINT.0 {
                    if self.along[b] - self.along[a] < 700.0 {
                        bad[a..=b].fill(true);
                    } else {
                        (bad[a], bad[b]) = (true, true);
                    }
                }
            }
        }
        bad
    }
}

/// Straight out from the shore, and 30 and 60 degrees to both sides.
const WAYS: [Point; 5] = [
    (1.0, 0.0),
    (0.866, 0.5),
    (0.866, -0.5),
    (0.5, 0.866),
    (0.5, -0.866),
];

/// The points of a line by where they are, to find those close to a place.
struct Near {
    corner: Point,
    cols: usize,
    cells: Vec<Vec<usize>>,
}

impl Near {
    /// Everything as close as this is found, metres.
    const CELL: f32 = 64.0;

    fn new(line: &[Point]) -> Self {
        let fold = |of: fn(f32, f32) -> f32, from: f32| {
            (line.iter()).fold((from, from), |m, p| (of(m.0, p.0), of(m.1, p.1)))
        };
        let (corner, far) = (fold(f32::min, f32::MAX), fold(f32::max, f32::MIN));
        let cells = |from: f32, to: f32| ((to - from) / Self::CELL) as usize + 1;
        let (cols, rows) = (cells(corner.0, far.0), cells(corner.1, far.1));
        let mut near = Self {
            corner,
            cols,
            cells: vec![Vec::new(); cols * rows],
        };
        for (k, p) in line.iter().enumerate() {
            let (i, j) = near.cell(*p);
            near.cells[j as usize * cols + i as usize].push(k);
        }
        near
    }

    fn cell(&self, p: Point) -> (i32, i32) {
        let at = |v: f32, from: f32| ((v - from) / Self::CELL).floor() as i32;
        (at(p.0, self.corner.0), at(p.1, self.corner.1))
    }

    fn around(&self, p: Point) -> impl Iterator<Item = usize> + '_ {
        let (i, j) = self.cell(p);
        let rows = (self.cells.len() / self.cols) as i32;
        (j - 1..=j + 1)
            .filter(move |&j| (0..rows).contains(&j))
            .flat_map(move |j| (i - 1..=i + 1).map(move |i| (i, j)))
            .filter(|&(i, _)| (0..self.cols as i32).contains(&i))
            .flat_map(|(i, j)| &self.cells[j as usize * self.cols + i as usize])
            .copied()
    }
}
