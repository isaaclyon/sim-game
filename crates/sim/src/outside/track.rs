//! Laying the railway (ADR 0118): first a place for its station, some way from where the road from
//! outside brings people in, then the easiest way from there out of the map on both sides. It uses
//! the same sums as the road, so every machine lays the same line.

use super::grid::{Ground, MOVES, share};
use super::{dist, smooth};
use crate::block::Rect;
use crate::geometry::{Point, Shape};
use crate::land::Land;
use crate::rail::{PLATFORM, Rail, Station};
use crate::rng::mix;

const CELL: f32 = 64.0;
/// How far the station is from the end of the first street, metres: a walk nobody takes, a road
/// a young town can pay for.
const AWAY: (f32, f32) = (900.0, 1900.0);
/// The line runs straight this far to either side of the station.
const STRAIGHT: f32 = 380.0;
/// Level ground wanted about the station, metres, and the steepest it may be.
const ROOM: f32 = 240.0;
const LEVEL: f32 = 0.07;
/// Ways tried before the best of them has to do.
const TRIES: usize = 4;
/// Metres between the points kept of the line.
const PIECE: f32 = 12.0;
/// The line crosses the road from outside no sharper than this, as a sine, and this far from
/// where pieces of it meet.
const SINE: f32 = 0.72;
const JOINT: f32 = 24.0;
/// Otherwise it stays this far off it, metres.
const BESIDE: f32 = 60.0;

/// The railway for this land. `road` is the road from outside in its pieces, `seen` all that is
/// seen of it, and `street` the first street to suggest. Empty where no line fits.
pub(crate) fn lay(
    land: &Land,
    bounds: Rect,
    seed: u64,
    (road, seen): (&[Shape], &[Point]),
    street: [Point; 2],
) -> Rail {
    let seed = mix(seed, 0x7261_696c_7761_7973);
    let Some(mut g) = Ground::new(land, bounds, seed, CELL, 50.0 * CELL) else {
        return Rail::default();
    };
    g.deeper = 0.0;
    let mut best: Option<(f32, Rail)> = None;
    for (k, u) in places(&g, seen, street).into_iter().take(TRIES) {
        let Some(halves) = ways(&g, seen, k, u) else {
            continue;
        };
        let steep: f32 = (halves.iter().flatten())
            .map(|&leg| smooth::steep(land, leg))
            .sum();
        let (line, at) = joined(&halves);
        let rail = Rail::new(line, None);
        if !clear(&rail, road, seen) {
            continue;
        }
        let (p, u) = rail.point(at);
        // Its building is on the side the town is on.
        let to = (street[1].0 - p.0, street[1].1 - p.1);
        let left = u.0 * to.1 - u.1 * to.0 > 0.0;
        let mut line = Vec::new();
        rail.write_line(&mut line);
        let line = line.chunks(2).map(|p| (p[0], p[1])).collect();
        let rail = Rail::new(line, Some(Station { at, left }));
        if best.as_ref().is_none_or(|(least, _)| steep < *least) {
            let easy = steep < 200.0;
            best = Some((steep, rail));
            if easy {
                break;
            }
        }
    }
    best.map(|(_, rail)| rail).unwrap_or_default()
}

/// Grid points for a station and the line's direction there, the best first.
fn places(g: &Ground<'_>, seen: &[Point], [a, b]: [Point; 2]) -> Vec<(usize, (i32, i32))> {
    let on = ((b.0 - a.0) / dist(a, b), (b.1 - a.1) / dist(a, b));
    // Across the way the first street leads: beside a road that crosses the map, and past the
    // end of one that stops.
    let far = |m: (i32, i32)| {
        let long = ((m.0 * m.0 + m.1 * m.1) as f32).sqrt();
        (m.0 as f32 * on.0 + m.1 as f32 * on.1).abs() / long
    };
    let u = (MOVES.into_iter().take(8))
        .min_by(|&m, &n| far(m).total_cmp(&far(n)))
        .expect("there are moves");
    let long = ((u.0 * u.0 + u.1 * u.1) as f32).sqrt();
    let u_m = (u.0 as f32 / long, u.1 as f32 / long);
    let level = |p: Point, q: Point| {
        let rise = (g.land.height_anywhere(p) - g.land.height_anywhere(q)).abs();
        rise <= LEVEL * dist(p, q)
    };
    let dry = |p: Point| !g.land.wet_anywhere(p, 20.0) && !g.land.on_cliff(p);
    let mut all: Vec<(f32, usize)> = Vec::new();
    for k in 0..g.wet.len() {
        let p = g.at(k);
        let (dx, dy) = g.margins(p);
        let from = dist(p, b);
        let ahead = ((p.0 - b.0) * on.0 + (p.1 - b.1) * on.1) / from.max(1.0);
        if g.wet[k]
            || dx.min(dy) < 700.0 * g.scale
            || !(AWAY.0 * g.scale..AWAY.1 * g.scale).contains(&from)
            || ahead < 0.3
            || seen.iter().any(|&q| dist(p, q) < 500.0 * g.scale)
        {
            continue;
        }
        let along = |m: f32| (p.0 + u_m.0 * m, p.1 + u_m.1 * m);
        let round = [
            (1.0, 0.0),
            (-1.0, 0.0),
            (0.0, 1.0),
            (0.0, -1.0),
            (0.7, 0.7),
            (-0.7, 0.7),
        ];
        let open = round.iter().all(|&(x, y)| {
            let near = (p.0 + x * ROOM / 2.0, p.1 + y * ROOM / 2.0);
            let q = (p.0 + x * ROOM, p.1 + y * ROOM);
            dry(near) && dry(q) && level(p, near) && level(near, q)
        });
        let straight = (-12..=12).all(|i| dry(along(i as f32 * STRAIGHT / 12.0)));
        if open && straight {
            all.push((from * (1.0 + 0.5 * share(g.seed, k as u64)), k));
        }
    }
    all.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    // Well apart, so that another try is another way.
    let mut out: Vec<(usize, (i32, i32))> = Vec::new();
    for (_, k) in all {
        if out.iter().all(|&(o, _)| dist(g.at(o), g.at(k)) > 350.0) {
            out.push((k, u));
        }
    }
    out
}

/// The way out of the map to either side of a station at grid point `k`.
fn ways(g: &Ground<'_>, seen: &[Point], k: usize, u: (i32, i32)) -> Option<[Vec<Shape>; 2]> {
    let long = ((u.0 * u.0 + u.1 * u.1) as f32).sqrt();
    let steps = (STRAIGHT / (g.cell * long)).round().max(1.0) as i32;
    let p = g.at(k);
    let mut out = [Vec::new(), Vec::new()];
    for (half, sense) in out.iter_mut().zip([-1, 1]) {
        let (di, dj) = (sense * steps * u.0, sense * steps * u.1);
        let start = k as i32 + dj * g.cols + di;
        let start = usize::try_from(start).ok().filter(|&s| s < g.wet.len())?;
        let q = g.at(start);
        let on = ((q.0 - p.0) / dist(p, q), (q.1 - p.1) / dist(p, q));
        // It goes on from the station, not back past it, and keeps off the road.
        let avoid: Vec<bool> = (0..g.wet.len())
            .map(|n| {
                let r = g.at(n);
                let ahead = (r.0 - q.0) * on.0 + (r.1 - q.1) * on.1;
                ahead < 0.35 * dist(q, r) || seen.iter().step_by(4).any(|&s| dist(s, r) < 120.0)
            })
            .collect();
        let (cost, via) = g.spread(&[start], &avoid);
        let gate = g.cheapest(|n| {
            let r = g.at(n);
            let ahead = ((r.0 - q.0) * on.0 + (r.1 - q.1) * on.1) / dist(q, r);
            if ahead < 0.75 {
                f32::INFINITY
            } else {
                cost[n] * (2.0 - ahead)
            }
        })?;
        let mut way = g.trace(&via, gate);
        way.push(p);
        way.reverse();
        // The first piece is straight whatever the grid makes of it.
        let rest = g.straighter(&way[1..]);
        let way: Vec<Point> = std::iter::once(p).chain(rest).collect();
        *half = smooth::legs(g.land, &way);
    }
    Some(out)
}

/// The two halves as one line in short pieces, and how far along it the station is.
fn joined([back, on]: &[Vec<Shape>; 2]) -> (Vec<Point>, f32) {
    let points = |legs: &[Shape]| {
        let mut out = vec![legs[0].a];
        for leg in legs {
            // A curve is no longer than the way round its corner.
            let round = leg
                .control
                .map_or(dist(leg.a, leg.b), |c| dist(leg.a, c) + dist(c, leg.b));
            let steps = (round / PIECE).ceil().max(1.0) as u32;
            out.extend((1..=steps).map(|k| leg.point(k as f32 / steps as f32)));
        }
        out.dedup_by(|a, b| dist(*a, *b) < 1.0);
        out
    };
    let mut line = points(back);
    line.reverse();
    let station = line.len() - 1;
    line.extend(points(on).into_iter().skip(1));
    for _ in 0..3 {
        line = eased(&line);
    }
    let at = line[..=station].windows(2).map(|w| dist(w[0], w[1])).sum();
    (line, at)
}

/// The line with each point in the middle of those around it: trains take no sharp bends. Where
/// it is straight already it stays as it is, and so do its ends.
fn eased(line: &[Point]) -> Vec<Point> {
    const AROUND: usize = 9;
    (0..line.len())
        .map(|i| {
            let n = AROUND.min(i).min(line.len() - 1 - i);
            let around = &line[i - n..=i + n];
            let sum = around
                .iter()
                .fold((0.0, 0.0), |s, p| (s.0 + p.0, s.1 + p.1));
            let count = around.len() as f32;
            (sum.0 / count, sum.1 / count)
        })
        .collect()
}

/// Whether the line keeps clear of the road, but for level crossings cars can use.
fn clear(rail: &Rail, road: &[Shape], seen: &[Point]) -> bool {
    let mut crossings = Vec::new();
    for leg in road {
        for (_, a, _, b) in leg.segments() {
            for (t, _, sine) in rail.crossings(a, b) {
                let at = crate::geometry::lerp(a, b, t);
                if sine < SINE || dist(at, leg.a).min(dist(at, leg.b)) < JOINT {
                    return false;
                }
                crossings.push(at);
            }
        }
    }
    let tail = |w: &[Point]| rail.crossings(w[0], w[1]);
    let all: usize = seen.windows(2).map(|w| tail(w).len()).sum();
    // One that only the picture shows would have no barriers.
    all == crossings.len()
        && seen.iter().all(|&p| {
            crossings.iter().any(|&c| dist(c, p) < 3.0 * BESIDE)
                || rail.nearest(p).is_none_or(|n| n.away > BESIDE)
        })
        && rail.length() > 4.0 * PLATFORM
}
