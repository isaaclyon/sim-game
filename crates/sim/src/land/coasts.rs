//! Where the shore of each kind of coast runs (ADR 0101), as `courses`, with the sea below.

use super::canvas::Pull;
use super::courses::{Dice, OUT, Plan, left, turned, up};
use crate::geometry::Point;
use crate::rng::Rng;

/// The corners of the land behind a coast that crosses the map from left to right.
const INLAND: [Point; 2] = [(OUT, OUT), (-OUT, OUT)];

/// A shore through `points`, each up to `by` metres off, and straight on past the map.
fn shore(dice: &mut Dice, by: f32, points: &[Point]) -> Vec<Pull> {
    let mut out = dice.course(0.0, by, points);
    let (first, last) = (out[0].0, out[out.len() - 1].0);
    out.insert(0, ((-OUT, first.1), 0.0));
    out.push(((OUT, last.1), 0.0));
    out
}

/// One long shore with capes and coves, below the middle.
pub(super) fn open(rng: &mut Rng, loose: f32) -> Plan {
    let mut dice = Dice { rng, loose };
    let points: Vec<Point> = (-7..=7)
        .map(|k| {
            // Further off it may stray more.
            let away = (k as f32).abs();
            let by = if away < 2.0 { 70.0 } else { 330.0 };
            (600.0 * k as f32, dice.near(-700.0, by))
        })
        .collect();
    Plan {
        sea: Some((shore(&mut dice, 60.0, &points), INLAND.to_vec())),
        pieces: 1,
        ..Plan::default()
    }
}

/// A bay below the middle, between two headlands.
fn round_bay(dice: &mut Dice) -> Vec<Pull> {
    let head = [dice.near(-1750.0, 250.0), dice.near(-1750.0, 250.0)];
    let points = [
        (-4300.0, -1350.0),
        (-3000.0, -1250.0),
        (-2150.0, head[0]),
        (-1650.0, head[0]),
        (-1250.0, -1050.0),
        (-650.0, -640.0),
        (0.0, -560.0),
        (650.0, -640.0),
        (1250.0, -1050.0),
        (1650.0, head[1]),
        (2150.0, head[1]),
        (3000.0, -1250.0),
        (4300.0, -1350.0),
    ];
    shore(dice, 75.0, &points)
}

/// A bay with an island, and a river that reaches it beside the town.
pub(super) fn bay(rng: &mut Rng, loose: f32) -> Plan {
    let mut dice = Dice { rng, loose };
    let coast = round_bay(&mut dice);
    let half = dice.near(46.0, 5.0);
    let mut river = dice.course(
        half,
        50.0,
        &[(760.0, -1250.0), (740.0, -700.0), (680.0, -150.0)],
    );
    let aim = dice.near(1100.0, 600.0);
    river.extend(turned(dice.leave(half, 450.0, 760.0, aim), up));
    let (x, y) = (dice.near(-330.0, 60.0), dice.near(-850.0, 15.0));
    let mut island = vec![
        ((x - 170.0, y - 40.0), dice.near(70.0, 12.0)),
        ((x, y - 60.0), dice.near(110.0, 12.0)),
        ((x + 170.0, y - 20.0), dice.near(70.0, 12.0)),
    ];
    if dice.rng.below(2) == 1 {
        river = turned(river, left);
        island = turned(island, left);
    }
    Plan {
        sea: Some((coast, INLAND.to_vec())),
        rivers: vec![river],
        islands: vec![island],
        pieces: 3,
    }
}

/// The bay alone, for hills to stand behind.
pub(super) fn cove(rng: &mut Rng, loose: f32) -> Plan {
    let mut dice = Dice { rng, loose };
    Plan {
        sea: Some((round_bay(&mut dice), INLAND.to_vec())),
        pieces: 1,
        ..Plan::default()
    }
}

/// Land that runs out into the sea from above, the middle near its end, and an island beside it.
pub(super) fn peninsula(rng: &mut Rng, loose: f32) -> Plan {
    let mut dice = Dice { rng, loose };
    let sides = [
        (1500.0, OUT),
        (1500.0, 4300.0),
        (1450.0, 3200.0),
        (1000.0, 2200.0),
        (1100.0, 1300.0),
        (1080.0, 500.0),
        (950.0, -250.0),
        (520.0, -820.0),
    ];
    let mut coast = turned(dice.course(0.0, 80.0, &sides), left);
    coast.extend(dice.course(0.0, 60.0, &[(0.0, -980.0)]));
    coast.extend(dice.course(0.0, 80.0, &sides).into_iter().rev());
    // Both ends are straight above the last point inside, past the map.
    let n = coast.len();
    coast[0].0 = (coast[1].0.0, OUT);
    coast[n - 1].0 = (coast[n - 2].0.0, OUT);
    let x = dice.near(1305.0, 12.0);
    let mut island = vec![
        ((x, 700.0), dice.near(65.0, 10.0)),
        ((x + 30.0, 520.0), dice.near(105.0, 10.0)),
        ((x, 330.0), dice.near(65.0, 10.0)),
    ];
    if dice.rng.below(2) == 1 {
        island = turned(island, left);
    }
    Plan {
        sea: Some((coast, Vec::new())),
        islands: vec![island],
        pieces: 2,
        ..Plan::default()
    }
}
