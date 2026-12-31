//! How well quarters (ADR 0108) fill random outlines on maps as the game makes them, with a town
//! growing from the ones built: refusals, ground left empty, zoning outside the outline or over streams.
//!   cargo run --release -p sim --example quarter_survey -- [folder for pictures of the worst]
#![allow(clippy::disallowed_methods, clippy::print_stdout)]
use std::time::Instant;

use sim::land::MapKind;
use sim::power::PlantKind;
use sim::quarter::{QuarterKind, QuarterRefusal};
use sim::road::RoadClass;
use sim::water::WaterKind;
use sim::{Command, Config, World, Zone};

#[path = "quarter_gallery/draw.rs"]
mod draw;

type Point = (f32, f32);
const MAPS: [(MapKind, u64); 6] = [
    (MapKind::Flat, 1),
    (MapKind::River, 2),
    (MapKind::Hills, 3),
    (MapKind::Coast, 4),
    (MapKind::Hills, 5),
    (MapKind::HillyCoast, 6),
];
const EACH: u32 = 150;

struct Rand(u64);
impl Rand {
    fn unit(&mut self) -> f32 {
        self.0 = (self.0.wrapping_mul(6_364_136_223_846_793_005))
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 40) as f32 / 16_777_216.0
    }
    fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.unit()
    }
}

fn contains(ring: &[Point], p: Point) -> bool {
    let n = ring.len();
    (0..n).fold(false, |odd, i| {
        let (a, b) = (ring[i], ring[(i + 1) % n]);
        let over =
            (a.1 > p.1) != (b.1 > p.1) && p.0 < (b.0 - a.0) * (p.1 - a.1) / (b.1 - a.1) + a.0;
        odd ^ over
    })
}

fn to_line(p: Point, a: Point, b: Point) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let t = ((p.0 - a.0) * dx + (p.1 - a.1) * dy) / (dx * dx + dy * dy).max(1e-6);
    let t = t.clamp(0.0, 1.0);
    (p.0 - a.0 - t * dx).hypot(p.1 - a.1 - t * dy)
}

/// Every road as short pieces, near `ring`; with `outside`, only the road from outside.
fn pieces(w: &World, outside: bool) -> Vec<(Point, Point)> {
    (w.roads.active_roads())
        .filter(|&r| (w.roads.road_class(r) == RoadClass::Outside) == outside)
        .flat_map(|r| {
            let len = w.roads.lane_len[2 * r as usize];
            let n = (len / 8.0).ceil() as u32;
            (0..n).map(move |k| {
                let at = |k: u32| {
                    let (x, y) = w.roads.lane_point(2 * r, len * k as f32 / n as f32, 0.0);
                    (x, y)
                };
                (at(k), at(k + 1))
            })
        })
        .collect()
}

fn near(p: Point, lines: &[(Point, Point)], reach: f32) -> bool {
    lines.iter().any(|&(a, b)| {
        (a.0 - p.0).abs() < reach + 12.0
            && (a.1 - p.1).abs() < reach + 12.0
            && to_line(p, a, b) < reach
    })
}

fn streams(w: &World) -> Vec<(Point, Point)> {
    let mut data = Vec::new();
    w.land.write_streams(&mut data);
    let (mut i, mut out) = (0, Vec::new());
    while i < data.len() {
        let n = data[i] as usize;
        let at = |k: usize| (data[i + 1 + 3 * k], data[i + 2 + 3 * k]);
        for k in 1..n {
            // Cut short, so that `near` finds them.
            let (a, b) = (at(k - 1), at(k));
            let m = ((b.0 - a.0).hypot(b.1 - a.1) / 8.0).ceil().max(1.0) as u32;
            let on = |t: u32| {
                let t = t as f32 / m as f32;
                (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
            };
            out.extend((0..m).map(|t| (on(t), on(t + 1))));
        }
        i += 1 + 3 * n;
    }
    out
}

#[derive(Default)]
struct Sums {
    n: u32,
    refused: u32,
    poor: u32,
    filled: f32,
    outside: f32,
    wet: f32,
    ms: f32,
    slowest: f32,
}

/// An outline about `c`, some of them not convex.
fn ring_at(rand: &mut Rand, c: Point) -> Vec<Point> {
    let size = rand.range(150.0, 420.0);
    let corners = 4 + (rand.unit() * 4.0) as u32;
    (0..corners)
        .map(|k| {
            let a = std::f32::consts::TAU * (k as f32 + rand.range(-0.3, 0.3)) / corners as f32;
            let r = size * rand.range(0.7, 1.25);
            (c.0 + r * a.cos(), c.1 + r * a.sin())
        })
        .collect()
}

fn around(rand: &mut Rand, c: Point, far: f32) -> Point {
    let turn = rand.range(0.0, std::f32::consts::TAU);
    (c.0 + far * turn.cos(), c.1 + far * turn.sin())
}

/// A town of a few quarters at the highway, grown for a while.
fn town(map: MapKind, seed: u64) -> World {
    let cfg = Config {
        seed,
        ..Config::default()
    };
    let mut w = World::on_map(map, cfg, 60, 60).with_outside_road();
    w.apply(Command::UnlockAll);
    let mut first = Vec::new();
    w.write_first_street(&mut first);
    let [ax, ay, bx, by] = first[..] else {
        return w;
    };
    w.apply(Command::BuildRoad {
        ax,
        ay,
        bx,
        by,
        class: RoadClass::Main,
    });
    let len = (bx - ax).hypot(by - ay);
    let mut c = (bx + (bx - ax) / len * 260.0, by + (by - ay) / len * 260.0);
    let mut rand = Rand(seed * 77 + 5);
    for i in 0..5 {
        for turn in 0..6 {
            let at = if i + turn == 0 {
                c
            } else {
                around(&mut rand, c, 420.0)
            };
            let kind = [
                QuarterKind::Neighborhood,
                QuarterKind::OldTown,
                QuarterKind::IndustrialPark,
            ][(i % 3) as usize];
            if w.apply(Command::LayOut {
                kind,
                outline: ring_at(&mut rand, at),
                seed: turn,
            }) {
                c = at;
                break;
            }
        }
        for (dx, dy) in [(0.0, 0.0), (90.0, 40.0), (-80.0, 70.0), (60.0, -110.0)] {
            for kind in [WaterKind::Pump, WaterKind::Tower] {
                w.apply(Command::PlaceWater {
                    kind,
                    x: c.0 + dx,
                    y: c.1 + dy,
                });
            }
        }
        w.apply(Command::PlacePlant {
            kind: PlantKind::Gas,
            x: c.0,
            y: c.1,
        });
        for _ in 0..60_000 {
            w.tick();
        }
    }
    println!(
        "{map:?} {seed}: {} buildings, {} people",
        w.buildings.active_buildings().count(),
        w.stats().population
    );
    w
}

/// Whether the town has zoned `p` already.
fn zoned_now(w: &World, p: Point) -> bool {
    let [x0, y0, cell, cols, _] = w.zones.layout();
    let (c, r) = (((p.0 - x0) / cell) as u32, ((p.1 - y0) / cell) as u32);
    w.zones.zone(r * cols as u32 + c) != Zone::None
}

fn main() {
    let towns = std::env::args().nth(1).expect("a folder for the towns");
    let folder = std::env::args().nth(2);
    // Kinds by number, or all.
    let only: Vec<u8> = std::env::args()
        .skip(3)
        .filter_map(|a| a.parse().ok())
        .collect();
    let make = std::thread::spawn;
    let made: Vec<_> = (MAPS.into_iter().enumerate())
        .map(|(m, (map, seed))| {
            let file = format!("{towns}/{m}.city");
            make(move || {
                if !std::path::Path::new(&file).exists() {
                    std::fs::write(&file, town(map, seed).save().unwrap()).unwrap();
                }
            })
        })
        .collect();
    made.into_iter().for_each(|t| t.join().unwrap());
    let mut total: Vec<(QuarterKind, Sums)> = QuarterKind::ALL
        .iter()
        .map(|&k| (k, Sums::default()))
        .collect();
    for (m, (map, seed)) in MAPS.into_iter().enumerate() {
        let w = World::load(&std::fs::read(format!("{towns}/{m}.city")).unwrap()).unwrap();
        let stand: Vec<Point> = (w.buildings.active_buildings())
            .map(|b| w.buildings.footprint(b)[0])
            .collect();
        let water = streams(&w);
        let highway = pieces(&w, true);
        let mut rand = Rand(seed * 77 + 5);
        for i in 0..EACH {
            // Beside the town or part over it, or now and then on its own.
            let from = stand
                .get((rand.unit() * stand.len() as f32) as usize)
                .copied()
                .unwrap_or((3000.0, 3000.0));
            let far = rand.range(150.0, 600.0);
            let c = around(&mut rand, from, far);
            let ring = ring_at(&mut rand, c);
            let old = pieces(&w, false);
            let mut usable = Vec::new();
            let steps = 80;
            let mut all = 0;
            for (r, s) in (-steps..=steps).flat_map(|r| (-steps..=steps).map(move |s| (r, s))) {
                let p = (c.0 + 8.0 * r as f32, c.1 + 8.0 * s as f32);
                if !contains(&ring, p) {
                    continue;
                }
                all += 1;
                let b = w.bounds();
                let on_map = p.0 > b[0] && p.0 < b[2] && p.1 > b[1] && p.1 < b[3];
                if on_map
                    && !w.land.in_river(p)
                    && !w.land.on_cliff(p)
                    && !near(p, &highway, 45.0)
                    && !near(p, &old, 14.0)
                    && !zoned_now(&w, p)
                {
                    usable.push(p);
                }
            }
            // Mostly taken or wet: refusing it is right.
            if usable.len() < 200 || usable.len() * 5 < all * 3 {
                continue;
            }
            for (kind, sums) in &mut total {
                if !only.is_empty() && !only.contains(&(*kind as u8)) {
                    continue;
                }
                let start = Instant::now();
                let draft = w.quarter_draft(*kind, &ring, i);
                let ms = start.elapsed().as_secs_f32() * 1000.0;
                sums.n += u32::from(draft.refusal != Some(QuarterRefusal::Shore));
                sums.ms += ms;
                sums.slowest = sums.slowest.max(ms);
                if draft.refusal == Some(QuarterRefusal::Shore) {
                    continue;
                }
                if draft.refusal.is_some() {
                    sums.refused += 1;
                    println!(
                        "{map:?} {i} {kind:?}: refused, {} of {all} usable",
                        usable.len()
                    );
                    if let Some(f) = &folder {
                        draw::one(
                            &w,
                            &ring,
                            "refused",
                            &format!("{f}/{m}-{i}-{}.svg", *kind as u8),
                        );
                    }
                    continue;
                }
                let zoned = |p: Point| {
                    (draft.zones.as_chunks::<5>().0.iter())
                        .any(|r| p.0 >= r[0] && p.0 < r[2] && p.1 >= r[1] && p.1 < r[3])
                };
                let mut lines = Vec::new();
                let mut k = 0;
                while k < draft.roads.len() {
                    let n = draft.roads[k + 1] as usize;
                    let pts = draft.roads[k + 2..k + 2 + 2 * n].as_chunks::<2>().0;
                    lines.extend(
                        pts.windows(2)
                            .map(|w| ((w[0][0], w[0][1]), (w[1][0], w[1][1]))),
                    );
                    k += 2 + 2 * n;
                }
                let road = |p: Point| lines.iter().any(|&(a, b)| to_line(p, a, b) < 14.0);
                let filled = usable.iter().filter(|&&p| zoned(p) || road(p)).count() as f32
                    / usable.len() as f32;
                let (mut cells, mut out, mut wet) = (0, 0, 0);
                for r in draft.zones.as_chunks::<5>().0 {
                    let mut y = r[1] + 4.0;
                    while y < r[3] {
                        let mut x = r[0] + 4.0;
                        while x < r[2] {
                            cells += 1;
                            out += u32::from(!contains(&ring, (x, y)));
                            wet += u32::from(near((x, y), &water, 5.0));
                            x += 8.0;
                        }
                        y += 8.0;
                    }
                }
                sums.filled += filled;
                sums.outside += out as f32 / cells.max(1) as f32;
                sums.wet += wet as f32;
                let poor = filled < 0.6 || out as f32 > 0.25 * cells as f32;
                sums.poor += u32::from(poor);
                if poor {
                    println!(
                        "{map:?} {i} {kind:?}: {:.0}% filled, {:.0}% outside",
                        filled * 100.0,
                        100.0 * out as f32 / cells.max(1) as f32
                    );
                    if let Some(f) = &folder {
                        let mut w = World::load(&w.save().unwrap()).unwrap();
                        w.apply(Command::LayOut {
                            kind: *kind,
                            outline: ring.clone(),
                            seed: i,
                        });
                        draw::one(
                            &w,
                            &ring,
                            &format!("{:.0}%", filled * 100.0),
                            &format!("{f}/{m}-{i}-{}.svg", *kind as u8),
                        );
                    }
                }
            }
        }
    }
    println!("kind: asked, refused, poor, filled, outside, cells on streams, ms, slowest");
    for (kind, s) in total {
        let k = (s.n - s.refused).max(1) as f32;
        println!(
            "{kind:?}: {}, {}, {}, {:.0}%, {:.0}%, {:.0}, {:.0}, {:.0}",
            s.n,
            s.refused,
            s.poor,
            100.0 * s.filled / k,
            100.0 * s.outside / k,
            s.wet,
            s.ms / s.n as f32,
            s.slowest
        );
    }
}
