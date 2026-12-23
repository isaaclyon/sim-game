//! A block's lots follow from where its streets lie, never from how they were built (ADR 0090).

use sim::power::PlantKind;
use sim::rng::Rng;
use sim::road::RoadClass;
use sim::world::ParkKind;
use sim::{Command, Pick, World, Zone};

use super::layouts::outlines;
use super::{empty, fill, road};

type Point = (f32, f32);
/// A lot in full: its number, parcel, usable outline and zone cells.
type Lot = (u32, Vec<Point>, Vec<Point>, Vec<u32>);
const ALL: [f32; 4] = [-2000.0, -2000.0, 2000.0, 2000.0];
const KINDS: [Zone; 5] = [
    Zone::ResidentialLow,
    Zone::Townhouse,
    Zone::CommercialLow,
    Zone::IndustrialLow,
    Zone::ResidentialHigh,
];

/// Builds the block's streets, in `order` and with the ones in `turned` drawn backwards. Every
/// third block's third side is a curve, bulging outwards.
fn build(c: &[Point; 4], order: [usize; 4], turned: u32, seed: u64) -> World {
    let mut w = empty();
    w.cfg.seed = seed;
    for k in order {
        let (mut a, mut b) = (c[k], c[(k + 1) % 4]);
        if turned >> k & 1 == 1 {
            std::mem::swap(&mut a, &mut b);
        }
        if k == 2 && curved(seed) {
            let (m, mid) = (middle(a, b), middle(c[0], c[2]));
            assert!(w.apply(Command::BuildCurve {
                ax: a.0,
                ay: a.1,
                cx: m.0 + (m.0 - mid.0) * 0.6,
                cy: m.1 + (m.1 - mid.1) * 0.6,
                bx: b.0,
                by: b.1,
                class: RoadClass::Street,
                chain: false,
            }));
        } else {
            road(&mut w, a.0, a.1, b.0, b.1);
        }
    }
    w
}

fn curved(seed: u64) -> bool {
    seed > 3 && seed.is_multiple_of(3)
}

/// A rectangle, square, nearly square or skewed block, often at 45° or square to the map.
fn corners(rng: &mut Rng) -> [Point; 4] {
    let turn = match rng.below(4) {
        0 => 0.0,
        1 | 2 => std::f32::consts::FRAC_PI_4,
        _ => rng.range(0.0, std::f32::consts::PI),
    };
    let x = rng.range(70.0, 130.0).round();
    let y = x * [1.0, 1.05, 1.0 / 1.05, 1.03, 1.5][rng.below(5) as usize];
    let skew = [0.0, 0.0, 0.25, -0.25][rng.below(4) as usize] * y;
    let (sin, cos) = turn.sin_cos();
    [(0.0, 0.0), (x, 0.0), (x + skew, y), (skew, y)]
        .map(|p| (p.0 * cos - p.1 * sin, p.0 * sin + p.1 * cos))
}

/// The same lots in any order: every corner of each lies on the other's outline. Millimetres of
/// rounding are let through, and up to 25 cm between townhouses, whose ground is measured in steps.
fn same(a: &[Vec<Point>], b: &[Vec<Point>], zone: Zone) -> bool {
    let most = if zone == Zone::Townhouse { 0.25 } else { 0.03 };
    let off = |p: Point, o: &[Point]| {
        (0..o.len())
            .map(|i| {
                let (a, b) = (o[i], o[(i + 1) % o.len()]);
                let d = (b.0 - a.0, b.1 - a.1);
                let t = ((p.0 - a.0) * d.0 + (p.1 - a.1) * d.1) / (d.0 * d.0 + d.1 * d.1);
                let t = t.clamp(0.0, 1.0);
                (a.0 + d.0 * t - p.0).hypot(a.1 + d.1 * t - p.1)
            })
            .fold(f32::MAX, f32::min)
    };
    let on = |p: &[Point], q: &[Point]| p.iter().all(|&c| off(c, q) < most);
    a.len() == b.len() && (a.iter()).all(|p| b.iter().any(|q| on(p, q) && on(q, p)))
}

/// The zone cells of each lot.
fn cells(w: &World) -> Vec<Vec<u32>> {
    let mut all: Vec<Vec<u32>> = (w.lots.active_lots())
        .map(|l| w.lots.cells(l).to_vec())
        .collect();
    all.sort();
    all
}

fn middle(a: Point, b: Point) -> Point {
    ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0)
}

#[test]
fn lots_do_not_depend_on_how_the_streets_were_built() {
    let mut wrong = Vec::new();
    for seed in 0..200u64 {
        let mut rng = Rng::new(seed);
        // Two found in review: sides as long and as steep as each other, and nearly so.
        let c = match seed {
            1 => [(0.0, 80.0), (80.0, 0.0), (163.0, 77.0), (83.0, 157.0)],
            3 => [(0.0, 80.0), (80.0, 0.0), (160.0, 80.0), (80.0, 160.0)],
            _ => corners(&mut rng),
        };
        let mid = middle(c[0], c[2]);
        let zone = match seed {
            1 | 3 => Zone::CommercialLow,
            _ => KINDS[(seed % 5) as usize],
        };
        let mut a = build(&c, [0, 1, 2, 3], 0, seed);
        if !fill(&mut a, mid.0, mid.1, zone) {
            continue;
        }
        let (cut, held) = (outlines(&a, ALL), cells(&a));
        assert!(!cut.is_empty());
        let mut check = |w: &World, what: &str| {
            let now = outlines(w, ALL);
            let alike = same(&now, &cut, zone);
            // A house that keeps its lot through an edit keeps its cells too, so the others in a
            // row may share the rest differently (ADR 0076).
            let edited = zone == Zone::Townhouse && what != "shuffled";
            if !alike || !edited && cells(w) != held {
                wrong.push(format!(
                    "{seed} {zone:?} {what}: {} not {}, outlines alike {alike}; {c:?}",
                    now.len(),
                    cut.len()
                ));
            }
        };

        let mut order = [0, 1, 2, 3];
        for k in (1..4).rev() {
            order.swap(k, rng.below(k as u32 + 1) as usize);
        }
        let mut b = build(&c, order, rng.below(16), seed);
        fill(&mut b, mid.0, mid.1, zone);
        check(&b, "shuffled");

        // Every side bulldozed and brought back, on both.
        for (w, name) in [(&mut a, "first"), (&mut b, "shuffled")] {
            for k in 0..4 {
                let mut p = middle(c[k], c[(k + 1) % 4]);
                if k == 2 && curved(seed) {
                    p = (p.0 + (p.0 - mid.0) * 0.3, p.1 + (p.1 - mid.1) * 0.3);
                }
                assert!(w.apply(Command::DeleteRoad { x: p.0, y: p.1 }));
                assert!(w.apply(Command::Undo));
                check(w, &format!("{name}, side {k} deleted and undone"));
            }
            // A street joining from outside splits the side; undoing it joins the side again.
            for k in (0..4).filter(|&k| k != 2 || !curved(seed)) {
                let p = middle(c[k], c[(k + 1) % 4]);
                let out = (p.0 * 2.0 - mid.0, p.1 * 2.0 - mid.1);
                road(w, p.0, p.1, out.0, out.1);
                assert!(w.apply(Command::Undo));
                check(w, &format!("{name}, side {k} split and joined"));
            }
        }
    }
    assert!(wrong.is_empty(), "{} wrong: {wrong:#?}", wrong.len());
}

fn lots(w: &World) -> Vec<Lot> {
    let l = &w.lots;
    (l.active_lots())
        .map(|i| {
            let (parcel, usable) = (l.parcel(i).to_vec(), l.outline(i).to_vec());
            (i, parcel, usable, l.cells(i).to_vec())
        })
        .collect()
}

/// Builds a street and undoes it. Building keeps every lot's number, parcel and cells: only the
/// usable part gives way to the street's own pavement at the corner (ADR 0079). Undo gives that back.
fn spur(w: &mut World, a: Point, b: Point) -> Result<(), String> {
    let was = lots(w);
    road(w, a.0, a.1, b.0, b.1);
    let kept = (lots(w).iter().zip(&was)).all(|(n, o)| (n.0, &n.1, &n.3) == (o.0, &o.1, &o.3))
        && lots(w).len() == was.len();
    assert!(w.apply(Command::Undo));
    let back = lots(w) == was;
    if kept && back {
        return Ok(());
    }
    Err(format!("built: kept {kept}, undone: back {back}"))
}

#[test]
fn a_street_outside_a_block_and_its_undo_leave_every_lot_alone() {
    // Both found in review: a piece's ground, and ground painted twice.
    for piece in [true, false] {
        let mut w = empty();
        w.cfg.seed = 3;
        super::rect(&mut w, 0.0, 0.0, 180.0, 110.0);
        let zone = if piece {
            Zone::ResidentialLow
        } else {
            Zone::Townhouse
        };
        assert!(fill(&mut w, 50.0, 50.0, zone));
        if piece {
            assert!(w.apply(Command::PlaceStation { x: 60.0, y: 14.0 }));
        } else {
            assert!(fill(&mut w, 50.0, 50.0, Zone::ResidentialLow));
        }
        assert_eq!(
            spur(&mut w, (0.0, 0.0), (-80.0, -40.0)),
            Ok(()),
            "piece {piece}"
        );
    }
    let mut wrong = Vec::new();
    for seed in 0..200u64 {
        let mut rng = Rng::new(seed + 1000);
        let c = corners(&mut rng);
        let mid = middle(c[0], c[2]);
        let mut w = build(&c, [0, 1, 2, 3], 0, seed);
        let mut done = Vec::new();
        for _ in 0..1 + rng.below(3) {
            let zone = KINDS[rng.below(5) as usize];
            let pick = [Pick::Block, Pick::Side, Pick::Lot][rng.below(3) as usize];
            let k = rng.below(4) as usize;
            let side = middle(c[k], c[(k + 1) % 4]);
            let at = (
                side.0 + (mid.0 - side.0) * 0.4,
                side.1 + (mid.1 - side.1) * 0.4,
            );
            let path = vec![at];
            done.push((
                w.apply(Command::ZoneSweep { pick, path, zone }),
                zone,
                pick,
                k,
            ));
            if rng.below(2) == 0 {
                let (x, y) = (
                    side.0 + (mid.0 - side.0) * 0.2,
                    side.1 + (mid.1 - side.1) * 0.2,
                );
                w.apply(match rng.below(3) {
                    0 => Command::PlaceStation { x, y },
                    1 => Command::PlacePlant {
                        kind: PlantKind::Coal,
                        x,
                        y,
                    },
                    _ => Command::PlacePark {
                        kind: ParkKind::Pocket,
                        x,
                        y,
                    },
                });
            }
        }
        for (k, p) in c.into_iter().enumerate() {
            // At the ends of a curve, away along its chord: its bulge is part of the block.
            let from = match k {
                2 if curved(seed) => c[3],
                3 if curved(seed) => c[2],
                _ => mid,
            };
            let out = (p.0 * 2.0 - from.0, p.1 * 2.0 - from.1);
            if let Err(e) = spur(&mut w, p, out) {
                wrong.push(format!("{seed} corner {k}: {e}; {done:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{} wrong: {wrong:#?}", wrong.len());
}
