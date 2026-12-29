//! Where the rivers of each kind of map run (ADR 0080), in metres from the middle of the map with
//! the water leaving downwards. Every number that varies strays by `loose`, 1 to 0.

use super::canvas::Pull;
use crate::geometry::Point;
use crate::rng::Rng;

/// Well past the edge of the map, where a course may start and end.
pub(super) const OUT: f32 = 5200.0;
/// Where a course is pulled straight towards the map's edge, 4 km from the middle.
const RIM: f32 = 4300.0;
/// Water between an island and the bank is about this wide, metres: more than a lot is deep, so
/// none reaches over it.
const CHANNEL: f32 = 68.0;

#[derive(Default)]
pub(super) struct Plan {
    /// The shore of the sea, and the points that close it round the land.
    pub sea: Option<(Vec<Pull>, Vec<Point>)>,
    pub rivers: Vec<Vec<Pull>>,
    pub islands: Vec<Vec<Pull>>,
    /// Pieces of land the rivers should leave, islands included.
    pub pieces: usize,
}

pub(super) struct Dice<'a> {
    pub rng: &'a mut Rng,
    pub loose: f32,
}

impl Dice<'_> {
    /// `v`, or up to `by` more or less.
    pub(super) fn near(&mut self, v: f32, by: f32) -> f32 {
        v + self.rng.range(-by, by) * self.loose
    }

    /// Points a river `half` metres each way is pulled to, each up to `by` metres off.
    pub(super) fn course(&mut self, half: f32, by: f32, points: &[Point]) -> Vec<Pull> {
        points
            .iter()
            .map(|&(x, y)| {
                let p = (self.near(x, by), self.near(y, by));
                (p, half * self.near(1.0, 0.1))
            })
            .collect()
    }

    /// A river's way on from about `(x, y)` out of the side of the map it faces, wandering.
    /// `x` is how far it has come towards that side and `aim` where along the side it leaves.
    pub(super) fn leave(&mut self, half: f32, x: f32, y: f32, aim: f32) -> Vec<Pull> {
        let aim = self.near(aim, 500.0);
        let steps = ((RIM - x) / 650.0).round().max(1.0);
        let mut out: Vec<Pull> = (1..steps as u32)
            .map(|k| {
                let t = k as f32 / steps;
                let calm = 1.0 - t * t;
                let across = self.near(y + (aim - y) * t, 230.0 * calm);
                let half = half * self.near(1.0, 0.1);
                ((x + (RIM - x) * t, across), half)
            })
            .collect();
        out.extend([((RIM, aim), half), ((OUT, aim), half)]);
        out
    }
}

/// Where a course passes the point at `k`: it is pulled only two thirds of the way there.
fn on(course: &[Pull], k: usize) -> Point {
    let [a, c, b] = [k - 1, k, k + 1].map(|k| course[k].0);
    ((a.0 + 4.0 * c.0 + b.0) / 6.0, (a.1 + 4.0 * c.1 + b.1) / 6.0)
}

pub(super) fn turned(course: Vec<Pull>, by: impl Fn(Point) -> Point) -> Vec<Pull> {
    course.into_iter().map(|(p, half)| (by(p), half)).collect()
}

pub(super) fn left((x, y): Point) -> Point {
    (-x, y)
}

pub(super) fn up((x, y): Point) -> Point {
    (y, x)
}

fn down((x, y): Point) -> Point {
    (y, -x)
}

/// Two rivers come round the middle from above and meet below it.
pub(super) fn confluence(rng: &mut Rng, loose: f32) -> Plan {
    let mut dice = Dice { rng, loose };
    let point = dice.near(-640.0, 60.0);
    let stem_half = dice.near(64.0, 5.0);
    let below = [(0.0, point - 260.0), (0.0, point - 620.0)];
    let mut stem = dice.course(stem_half, 40.0, &below);
    let (_, y) = stem[1].0;
    stem.extend(turned(
        dice.leave(stem_half, -y, stem[1].0.0, stem[1].0.0),
        down,
    ));
    let mut rivers = Vec::new();
    for side in [0, 1] {
        let half = dice.near(if side == 0 { 48.0 } else { 40.0 }, 4.0);
        let near = [(300.0, point + 190.0), (560.0, -160.0), (740.0, 330.0)];
        let mut course = dice.course(half, 45.0, &near);
        // Out by its own side, higher or lower.
        let aim = dice.near(1300.0, 700.0);
        course.extend(dice.leave(half, 1150.0, 760.0, aim));
        if side == 0 {
            course = turned(course, left);
        }
        course.reverse();
        course.extend(stem.iter().take(if side == 0 { usize::MAX } else { 2 }));
        rivers.push(course);
    }
    Plan {
        sea: None,
        rivers,
        islands: Vec::new(),
        pieces: 3,
    }
}

/// A river comes down one side of the middle, round below it and up the other, past islands.
pub(super) fn bend(rng: &mut Rng, loose: f32) -> Plan {
    let mut dice = Dice { rng, loose };
    let half = dice.near(54.0, 4.0);
    // Its nearest reaches, in the order it runs. The neck above is narrower than what is below.
    let near = [
        (-560.0, 900.0),
        (-560.0, 520.0),
        (-740.0, 160.0),
        (-820.0, -240.0),
        (-560.0, -620.0),
        (0.0, -760.0),
        (560.0, -620.0),
        (820.0, -240.0),
        (740.0, 160.0),
        (560.0, 520.0),
        (560.0, 900.0),
    ];
    let mut middle = dice.course(half, 35.0, &near);
    // An island where the river widens: at the bottom of the bend, on one side of it, or both.
    let mut islands = Vec::new();
    let some = 1 + dice.rng.below(3);
    for (bit, at) in [(1, 5), (2, if dice.rng.below(2) == 1 { 3 } else { 7 })] {
        if some & bit == 0 {
            continue;
        }
        let wide = dice.near(62.0, 6.0);
        let long = dice.near(0.42, 0.08);
        let (a, b) = (middle[at - 1].0, middle[at + 1].0);
        let m = on(&middle, at);
        let end = |(x, y): Point| (m.0 + (x - m.0) * long, m.1 + (y - m.1) * long);
        islands.push(vec![
            (end(a), 0.35 * wide),
            (m, 1.25 * wide),
            (end(b), 0.35 * wide),
        ]);
        middle[at].1 = wide * 1.35 + CHANNEL;
        for k in [at - 1, at + 1] {
            middle[k].1 = middle[k].1.max(half + 22.0);
        }
    }
    // One end leaves by its own side of the map; the other may leave by the top.
    let high = dice.rng.below(2) == 1;
    let aim = dice.near(1500.0, 600.0);
    let mut first = turned(dice.leave(half, 1150.0, 1250.0, aim), left);
    first.reverse();
    let last = if high {
        turned(dice.leave(half, 1500.0, 850.0, 1500.0), up)
    } else {
        let aim = dice.near(1500.0, 600.0);
        dice.leave(half, 1150.0, 1250.0, aim)
    };
    let pieces = 2 + islands.len();
    first.append(&mut middle);
    first.extend(last);
    Plan {
        sea: None,
        rivers: vec![first],
        islands,
        pieces,
    }
}

/// A river splits above the middle, and its arms split again.
pub(super) fn delta(rng: &mut Rng, loose: f32) -> Plan {
    let mut dice = Dice { rng, loose };
    let stem_half = dice.near(66.0, 5.0);
    let fork = dice.near(1150.0, 80.0);
    let mut stem = turned(dice.leave(stem_half, fork + 350.0, 0.0, 0.0), up);
    stem.reverse();
    stem.push(((0.0, fork), stem_half * 0.8));
    let mut rivers = Vec::new();
    let mut arms = Vec::new();
    for side in [0, 1] {
        let half = dice.near(42.0, 3.0);
        let near = [
            (330.0, fork - 330.0),
            (610.0, 380.0),
            (640.0, -120.0),
            (680.0, -620.0),
        ];
        let mut arm = dice.course(half, 45.0, &near);
        arm.extend(turned(dice.leave(half, 1000.0, 720.0, 1050.0), down));
        // The outer arm leaves it early or late.
        let from = 1 + dice.rng.below(2) as usize;
        let (x, y) = arm[from].0;
        let half = dice.near(37.0, 2.0);
        let mut outer = vec![(on(&arm, from), half)];
        outer.extend(dice.course(
            half,
            60.0,
            &[(x + 420.0, y - 420.0), (x + 900.0, y - 640.0)],
        ));
        let aim = dice.near(2750.0, 150.0);
        outer.extend(turned(dice.leave(half, 1300.0 - y, x + 1300.0, aim), down));
        let flip = |c: Vec<Pull>| if side == 0 { turned(c, left) } else { c };
        rivers.push(flip(outer));
        arms.push(flip(arm));
    }
    // A channel from one arm to the other, below the middle.
    let low = 4 + dice.rng.below(2) as usize;
    let half = dice.near(35.0, 1.0);
    let lean = dice.rng.below(2) as usize;
    let (a, b) = (on(&arms[0], low + lean), on(&arms[1], low + 1 - lean));
    let across = |t: f32| (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
    let mut link = vec![(a, half)];
    link.extend(dice.course(half, 90.0, &[across(0.25), across(0.5), across(0.75)]));
    link.push((b, half));
    rivers.push(link);
    for arm in arms {
        rivers.push(stem.iter().copied().chain(arm).collect());
    }
    Plan {
        sea: None,
        rivers,
        islands: Vec::new(),
        pieces: 6,
    }
}
