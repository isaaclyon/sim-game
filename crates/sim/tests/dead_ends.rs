//! A road drawn through the end of another joins it there, whichever way rounding falls.
use sim::road::{RoadClass, RoadNetwork};
use sim::{Command, Config, World};

type P = (f32, f32);
/// A road by its ends and, for a curve, its control point.
type Line = (P, Option<P>, P);

fn empty() -> World {
    World::empty(Config::default(), 30, 30)
}

fn command((a, control, b): Line) -> Command {
    let class = RoadClass::Street;
    let ((ax, ay), (bx, by)) = (a, b);
    match control {
        None => Command::BuildRoad {
            ax,
            ay,
            bx,
            by,
            class,
        },
        Some((cx, cy)) => Command::BuildCurve {
            ax,
            ay,
            cx,
            cy,
            bx,
            by,
            class,
            chain: false,
        },
    }
}

/// The point `along` metres from `p` on a bearing in degrees.
fn off(p: P, bearing: f32, along: f32) -> P {
    let (s, c) = bearing.to_radians().sin_cos();
    (p.0 + c * along, p.1 + s * along)
}

/// A curve that starts at `a` with control `c` and is at `p` a fraction `t` along.
fn curve_through(a: P, c: P, p: P, t: f32) -> Line {
    let s = 1.0 - t;
    let end = |a: f32, c: f32, p: f32| (p - s * s * a - 2.0 * s * t * c) / (t * t);
    (a, Some(c), (end(a.0, c.0, p.0), end(a.1, c.1, p.1)))
}

/// Points and bearings spread over the map, none on a whole metre or degree.
fn places() -> impl Iterator<Item = (P, f32)> {
    (0..120).map(|i| {
        let i = i as f32;
        let p = (400.3 + (i * 137.31) % 1600.0, 400.7 + (i * 211.17) % 1600.0);
        (p, (i * 47.77) % 360.0)
    })
}

/// Builds `line` and checks the preview and price shown for it came true.
fn build(w: &mut World, line: Line) -> Result<(), String> {
    let (class, mut stops) = (RoadClass::Street, Vec::new());
    let (a, control, b) = line;
    let cost = match control {
        None => {
            w.write_road_preview(a.0, a.1, b.0, b.1, class, &mut stops);
            w.road_cost(a.0, a.1, b.0, b.1, class)
        }
        Some(c) => {
            w.write_curve_preview(a.0, a.1, c.0, c.1, b.0, b.1, class, &mut stops);
            w.curve_cost(a.0, a.1, c.0, c.1, b.0, b.1, class)
        }
    };
    let before = w.stats().money.balance;
    if !w.apply(command(line)) {
        return Err("refused".into());
    }
    if cost != Some(before - w.stats().money.balance) {
        return Err(format!("quoted {cost:?}"));
    }
    for s in stops.chunks_exact(3).filter(|s| s[2] >= 0.0) {
        if w.roads.nearest_node(s[0], s[1], 0.001).is_none() {
            return Err(format!("no junction at the previewed stop {s:?}"));
        }
    }
    Ok(())
}

/// Whether `arms` roads and nothing else meet at one node by `p`, leaving no stub.
fn joined(net: &RoadNetwork, p: P, arms: usize) -> Result<(), String> {
    let at = |n: u32| (net.node_x[n as usize], net.node_y[n as usize]);
    let near = |n: &u32| (at(*n).0 - p.0).hypot(at(*n).1 - p.1) < 5.0;
    let mut ends: Vec<u32> = (net.active_roads())
        .flat_map(|r| <[u32; 2]>::from(net.road_ends(r)))
        .filter(near)
        .collect();
    let shortest = (net.active_roads())
        .map(|r| net.lane_len[r as usize * 2])
        .fold(f32::MAX, f32::min);
    let count = ends.len();
    ends.dedup();
    if (count, ends.len()) == (arms, 1) && net.road_count() == arms && shortest > 20.0 {
        return Ok(());
    }
    Err(format!(
        "{count} ends at {ends:?}, {} roads, shortest {shortest}",
        net.road_count()
    ))
}

/// Builds `lines` in order on an empty map and checks all of them meet at `p`.
fn meet(lines: &[Line], p: P, arms: usize) -> Result<(), String> {
    let mut w = empty();
    for &line in lines {
        build(&mut w, line)?;
    }
    joined(&w.roads, p, arms)
}

fn all_joined(what: &str, results: Vec<Result<(), String>>) {
    let bad: Vec<_> = results.iter().filter_map(|r| r.as_ref().err()).collect();
    assert!(
        bad.is_empty(),
        "{what}: {} of {} failed, first: {}",
        bad.len(),
        results.len(),
        bad[0]
    );
}

fn straight(p: P, bearing: f32) -> Line {
    (off(p, bearing, -230.0), None, off(p, bearing, 170.0))
}
fn dead_end(p: P, bearing: f32) -> Line {
    (off(p, bearing, 140.0), None, p)
}
fn bent_dead_end(p: P, bearing: f32) -> Line {
    let from = off(off(p, bearing, 120.0), bearing + 90.0, 25.0);
    (from, Some(off(p, bearing, 70.0)), p)
}
/// Leaves `p` on `bearing` both ways, bending; `t` is how far along `p` is.
fn curve(p: P, bearing: f32, t: f32) -> Line {
    let a = off(off(p, bearing, -160.0), bearing + 90.0, 40.0);
    let c = off(off(p, bearing, 10.0), bearing + 90.0, -30.0);
    curve_through(a, c, p, t)
}

const TURNS: [f32; 4] = [90.0, 60.0, 37.3, 141.0];

fn crossings(make: impl Fn(P, f32, f32) -> Vec<Line>) -> Vec<Result<(), String>> {
    let make = &make;
    places()
        .flat_map(|(p, b)| TURNS.map(|turn| meet(&make(p, b, turn), p, 3)))
        .collect()
}

#[test]
fn a_street_through_a_straight_dead_end_joins_it() {
    let cases = crossings(|p, b, turn| vec![dead_end(p, b + turn), straight(p, b)]);
    all_joined("straight over straight", cases);
}

#[test]
fn a_street_through_a_curved_dead_end_joins_it() {
    let cases = crossings(|p, b, turn| vec![bent_dead_end(p, b + turn), straight(p, b)]);
    all_joined("straight over curve", cases);
}

#[test]
fn a_curve_through_a_straight_dead_end_joins_it() {
    let cases = crossings(|p, b, turn| vec![dead_end(p, b + turn), curve(p, b, 0.5)]);
    all_joined("curve over straight", cases);
}

#[test]
fn a_curve_through_a_curved_dead_end_joins_it() {
    let cases = crossings(|p, b, turn| vec![bent_dead_end(p, b + turn), curve(p, b, 0.43)]);
    all_joined("curve over curve", cases);
}

#[test]
fn a_dead_end_drawn_onto_a_straight_street_joins_it() {
    let cases = crossings(|p, b, turn| vec![straight(p, b), dead_end(p, b + turn)]);
    all_joined("onto straight", cases);
}

#[test]
fn a_dead_end_drawn_onto_a_curve_joins_it() {
    let cases = crossings(|p, b, turn| vec![curve(p, b, 0.5), bent_dead_end(p, b + turn)]);
    all_joined("onto curve", cases);
}

#[test]
fn a_street_through_a_corner_joins_both_its_roads() {
    let cases = places().map(|(p, b)| {
        let corner = [dead_end(p, b + 60.0), dead_end(p, b - 80.0)];
        meet(&[corner[0], corner[1], straight(p, b)], p, 4)
    });
    all_joined("corner", cases.collect());
}

/// Curves are crossed chord by chord, so the ends of two chords must leave no gap either.
#[test]
fn a_street_through_any_point_of_a_curve_crosses_it_once() {
    let cases = places().flat_map(|(p, b)| {
        [0.25, 0.5, 0.625].map(|t| meet(&[curve(p, b, t), straight(p, b + 75.0)], p, 4))
    });
    all_joined("across a curve", cases.collect());
}

#[test]
fn a_grid_edge_through_a_dead_end_joins_it() {
    let cases = places().map(|(p, b)| {
        let mut w = empty();
        build(&mut w, dead_end(p, b - 90.0))?;
        // One block whose first edge runs through the dead end, its far side away from it.
        let (o, u) = (off(p, b, -90.0), off((0.0, 0.0), b, 1.0));
        let cmd = Command::BuildGrid {
            ox: o.0,
            oy: o.1,
            ux: u.0,
            uy: u.1,
            cell: 180.0,
            cols: 1,
            rows: 1,
            class: RoadClass::Street,
            bend: false,
        };
        let shown = w.grid_preview(&cmd).ok_or("no preview")?;
        if !w.apply(cmd) {
            return Err("refused".into());
        }
        if shown.roads.len() != 5 {
            return Err(format!("{} legs shown", shown.roads.len()));
        }
        // The far corners are nodes too, but only three roads meet by the dead end.
        let at = |n: u32| (w.roads.node_x[n as usize], w.roads.node_y[n as usize]);
        let n = w.roads.nearest_node(p.0, p.1, 5.0).ok_or("no node")?;
        let arms = (w.roads.active_roads())
            .filter(|&r| <[u32; 2]>::from(w.roads.road_ends(r)).contains(&n))
            .count();
        (arms == 3)
            .then_some(())
            .ok_or(format!("{arms} arms at {:?}", at(n)))
    });
    all_joined("grid", cases.collect());
}

/// The tolerance is a hair, not a pull: an end that stops short of the line stays apart.
#[test]
fn only_an_end_on_the_line_joins() {
    for (p, b) in places() {
        for gap in [-0.05, 0.05] {
            let lines = [dead_end(off(p, b + 90.0, gap), b + 90.0), straight(p, b)];
            assert_eq!(meet(&lines, p, 3), Ok(()), "{gap} m from {p:?}");
        }
        let mut w = empty();
        assert!(w.apply(command(dead_end(off(p, b + 90.0, 0.5), b + 90.0))));
        assert!(w.apply(command(straight(p, b))));
        assert_eq!(w.roads.road_count(), 2, "joined half a metre from {p:?}");
    }
}

/// Undo takes the junction away and redo puts the same one back.
#[test]
fn undo_and_redo_keep_the_junction() {
    for (p, b) in places().take(30) {
        let mut w = empty();
        assert!(w.apply(command(dead_end(p, b + 60.0))));
        assert!(w.apply(command(straight(p, b))));
        assert!(w.apply(Command::Undo));
        assert_eq!(w.roads.road_count(), 1);
        assert!(w.apply(Command::Redo));
        assert_eq!(joined(&w.roads, p, 3), Ok(()));
    }
}
