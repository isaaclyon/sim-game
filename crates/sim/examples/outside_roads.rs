//! The road from outside (ADR 0104) on many maps, as pictures and numbers, for tuning it.
//!   cargo run --release -p sim --example outside_roads -- <folder or -> [seeds] [map,map or all] [details]
#![allow(clippy::disallowed_methods, clippy::print_stdout)]
use std::fs;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering as AtomicOrdering};
use std::time::Instant;

use sim::land::{MapKind, MapSettings};
use sim::road::RoadClass;
use sim::{Config, World};

/// Streets each way the game's map is made for.
const SIZE: u32 = 60;
/// Pixels each way, and metres past the map they show.
const PIXELS: usize = 480;
const PAST: f32 = 1600.0;

fn custom(v: [u8; 5]) -> MapSettings {
    MapSettings {
        water: v[0],
        shoreline: v[1],
        lakes: v[2],
        relief: v[3],
        cliffs: v[4],
        forest: 50,
        warmth: 50,
        lushness: 50,
    }
}

type Map = (String, Result<MapSettings, MapKind>);

fn maps() -> Vec<Map> {
    let kinds = MapKind::ALL.map(|k| (format!("{k:?}"), Err(k)));
    let extremes = [
        ("alpine", [30, 50, 50, 100, 100]),
        ("soaked", [100, 100, 100, 50, 50]),
        ("lakes", [50, 0, 100, 0, 0]),
        ("steep-coast", [100, 0, 0, 100, 100]),
        ("dry-high", [0, 0, 0, 100, 0]),
        ("dry-cliffs", [0, 0, 0, 100, 100]),
        ("wet-high", [100, 100, 100, 100, 0]),
        ("all-most", [100, 100, 100, 100, 100]),
        ("rolling", [30, 50, 30, 60, 30]),
        ("low-cliffs", [30, 50, 30, 20, 100]),
    ]
    .map(|(name, v)| (name.to_string(), Ok(custom(v))));
    kinds.into_iter().chain(extremes).collect()
}

/// One map's road in numbers, and with a folder its picture.
struct Row {
    text: String,
    steepest: f32,
    over: [f32; 2],
    near: f32,
    level: f32,
    across: bool,
    ms: u128,
}

fn main() {
    let mut args = std::env::args().skip(1);
    let folder = args
        .next()
        .expect("a folder for the pictures, or - for none");
    let seeds: u64 = args.next().map_or(4, |n| n.parse().expect("seeds"));
    let only = args.next();
    let details = args.next().is_some();
    if folder != "-" {
        fs::create_dir_all(&folder).expect("folder");
    }
    let maps: Vec<Map> = (maps().into_iter())
        .filter(|(name, _)| {
            only.as_ref()
                .is_none_or(|o| o.split(',').any(|o| o == name || o == "all"))
        })
        .collect();
    let next = AtomicUsize::new(0);
    let rows = Mutex::new(Vec::new());
    std::thread::scope(|threads| {
        for _ in 0..8 {
            threads.spawn(|| {
                loop {
                    let k = next.fetch_add(1, AtomicOrdering::Relaxed);
                    let Some((name, map)) = maps.get(k / seeds as usize) else {
                        return;
                    };
                    let row = one(name, map, (k as u64 % seeds) + 1, &folder);
                    rows.lock().expect("rows").push((k, row));
                }
            });
        }
    });
    let mut rows = rows.into_inner().expect("rows");
    rows.sort_by_key(|(k, _)| *k);
    println!(
        "map across  maps>8% maps>12% km>8% km>12% worst  nearest(median,max) level(median,min) ms"
    );
    for (m, rows) in rows.chunks(seeds as usize).enumerate() {
        let rows: Vec<&Row> = rows.iter().map(|(_, r)| r).collect();
        let n = |f: &dyn Fn(&Row) -> bool| rows.iter().filter(|r| f(r)).count();
        let sorted = |f: &dyn Fn(&Row) -> f32| {
            let mut v: Vec<f32> = rows.iter().map(|r| f(r)).collect();
            v.sort_by(f32::total_cmp);
            v
        };
        let sum = |k: usize| rows.iter().map(|r| r.over[k]).sum::<f32>() / 1000.0;
        let (near, level) = (sorted(&|r| r.near), sorted(&|r| r.level));
        println!(
            "{:<12} {:>3}  {:>3} {:>3} {:>5.1} {:>5.1} {:>3.0}%  {:.0} {:.0}  {:.0}% {:.0}%  {}",
            maps[m].0,
            n(&|r| r.across),
            n(&|r| r.over[0] > 0.0),
            n(&|r| r.over[1] > 0.0),
            sum(0),
            sum(1),
            sorted(&|r| r.steepest)[rows.len() - 1] * 100.0,
            near[near.len() / 2],
            near[near.len() - 1],
            level[level.len() / 2] * 100.0,
            level[0] * 100.0,
            rows.iter().map(|r| r.ms).sum::<u128>() / rows.len() as u128,
        );
        if details {
            rows.iter().for_each(|r| println!("  {}", r.text));
        }
    }
}

fn one(name: &str, map: &Result<MapSettings, MapKind>, seed: u64, folder: &str) -> Row {
    let cfg = Config {
        seed,
        ..Config::default()
    };
    let world = match *map {
        Ok(settings) => World::on_custom(settings, cfg, SIZE, SIZE),
        Err(kind) => World::on_map(kind, cfg, SIZE, SIZE),
    };
    let began = Instant::now();
    let mut world = world.with_outside_road();
    let ms = began.elapsed().as_millis();
    if folder != "-" {
        draw(&format!("{folder}/{name}-{seed}.ppm"), &world);
    }
    report(name, seed, &mut world, ms)
}

/// The share of the ground within 250 m of the first street's end that is dry and under 10%.
fn level(world: &World) -> f32 {
    let mut s = Vec::new();
    world.write_first_street(&mut s);
    let at = |i: i32, j: i32| (s[2] + i as f32 * 25.0, s[3] + j as f32 * 25.0);
    let (mut good, mut all) = (0.0, 0.0);
    for (i, j) in (-10..=10).flat_map(|i| (-10..=10).map(move |j| (i, j))) {
        if i * i + j * j > 100 {
            continue;
        }
        let h = |i, j| world.land.height_anywhere(at(i, j));
        let grade = (h(i + 1, j) - h(i - 1, j)).hypot(h(i, j + 1) - h(i, j - 1)) / 50.0;
        all += 1.0;
        if grade < 0.1 && !world.land.wet_anywhere(at(i, j), 0.0) {
            good += 1.0;
        }
    }
    good / all
}

fn line(world: &World) -> Vec<Vec<(f32, f32)>> {
    let mut tails = Vec::new();
    world.write_outside_tails(&mut tails);
    let mut out = Vec::new();
    let mut k = 0;
    while k < tails.len() {
        let n = tails[k] as usize;
        out.push(
            tails[k + 1..=k + 2 * n]
                .chunks(2)
                .map(|p| (p[0], p[1]))
                .collect(),
        );
        k += 2 * n + 1;
    }
    for road in world.roads.active_roads() {
        if world.roads.road_class(road) == RoadClass::Outside {
            let len = world.roads.lane_len[2 * road as usize];
            let n = (len / 8.0).ceil() as usize;
            let at = |k| {
                world
                    .roads
                    .lane_point(2 * road, len * k as f32 / n as f32, 0.0)
            };
            out.push((0..=n).map(at).collect());
        }
    }
    out
}

fn report(name: &str, seed: u64, world: &mut World, ms: u128) -> Row {
    let [x0, y0, x1, y1] = world.bounds();
    let middle = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let (mut km, mut steepest, mut over, mut near) = (0.0, 0.0f32, [0.0; 2], f32::MAX);
    let mut worst = (0.0, 0.0);
    let mut bridges = Vec::new();
    world.write_bridges(&mut bridges);
    let long: f32 = (bridges.chunks(5))
        .map(|b| (b[2] - b[0]).hypot(b[3] - b[1]))
        .sum();
    let mut tails = Vec::new();
    world.write_outside_tails(&mut tails);
    let gates = world.outside_gates();
    for way in line(world) {
        for w in way.windows(2) {
            let len = (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1);
            km += len / 1000.0;
            near = near.min((w[0].0 - middle.0).hypot(w[0].1 - middle.1));
            if world.land.wet_anywhere(w[0], 0.0) || world.land.wet_anywhere(w[1], 0.0) {
                continue;
            }
            let rise = world.land.height_anywhere(w[1]) - world.land.height_anywhere(w[0]);
            let grade = rise.abs() / len.max(4.0);
            if grade > steepest {
                (steepest, worst) = (grade, w[0]);
            }
            for (over, limit) in over.iter_mut().zip([0.08, 0.12]) {
                if grade > limit {
                    *over += len;
                }
            }
        }
    }
    let kind = if gates == 2 { "across" } else { "in" };
    let mut rail = Vec::new();
    world.land.rail().write_line(&mut rail);
    let trains = if rail.is_empty() { "no-rail" } else { "rail" };
    let text = format!(
        "{name} {seed} {kind} {trains} {km:.1} ({long:.0},{}) {:.0}% at {:.0},{:.0} {:.0} {:.0} {near:.0} {ms}",
        bridges.len() / 5,
        steepest * 100.0,
        worst.0,
        worst.1,
        over[0],
        over[1],
    );
    Row {
        text,
        steepest,
        over,
        near,
        level: level(world),
        across: gates == 2,
        ms,
    }
}

fn draw(file: &str, world: &World) {
    let [x0, y0, x1, y1] = world.bounds();
    let step = (x1 - x0 + 2.0 * PAST) / PIXELS as f32;
    let mut out = vec![[0u8; 3]; PIXELS * PIXELS];
    for (k, px) in out.iter_mut().enumerate() {
        let p = (
            x0 - PAST + (k % PIXELS) as f32 * step,
            y1 + PAST - (k / PIXELS) as f32 * step,
        );
        let h = |dx: f32, dy: f32| world.land.height_anywhere((p.0 + dx, p.1 + dy));
        let light = 150.0 + 250.0 * (h(-20.0, 20.0) - h(20.0, -20.0)) / 56.0 + h(0.0, 0.0) * 0.15;
        let inside = p.0 > x0 && p.0 < x1 && p.1 > y0 && p.1 < y1;
        let green = if inside { 1.0 } else { 0.75 };
        *px = [light * 0.8 * green, light * green, light * 0.6 * green].map(|v| v as u8);
        if world.land.wet_anywhere(p, 0.0) {
            *px = [70, 110, if inside { 200 } else { 150 }];
        }
    }
    for way in line(world) {
        for w in way.windows(2) {
            for t in 0..8 {
                let t = t as f32 / 8.0;
                let (x, y) = (
                    w[0].0 + (w[1].0 - w[0].0) * t,
                    w[0].1 + (w[1].1 - w[0].1) * t,
                );
                let (i, j) = ((x - x0 + PAST) / step, (y1 + PAST - y) / step);
                for (di, dj) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0)] {
                    let k = (j + dj) as usize * PIXELS + (i + di) as usize;
                    if let Some(px) = out.get_mut(k) {
                        *px = [220, 30, 30];
                    }
                }
            }
        }
    }
    let mut rail = Vec::new();
    world.land.rail().write_line(&mut rail);
    for w in rail.windows(4).step_by(2) {
        for t in 0..4 {
            let t = t as f32 / 4.0;
            let (x, y) = (w[0] + (w[2] - w[0]) * t, w[1] + (w[3] - w[1]) * t);
            let (i, j) = ((x - x0 + PAST) / step, (y1 + PAST - y) / step);
            if i >= 0.0
                && j >= 0.0
                && (i as usize) < PIXELS
                && let Some(px) = out.get_mut(j as usize * PIXELS + i as usize)
            {
                *px = [20, 20, 20];
            }
        }
    }
    let mut bytes = format!("P6 {PIXELS} {PIXELS} 255\n").into_bytes();
    bytes.extend(out.iter().flatten());
    fs::write(file, bytes).expect("picture");
}
