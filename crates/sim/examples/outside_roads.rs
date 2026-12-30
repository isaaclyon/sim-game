//! The road from outside (ADR 0104) on many maps, as pictures and numbers, for tuning it.
//!   cargo run --release -p sim --example outside_roads -- <folder> [seeds]
#![allow(clippy::disallowed_methods, clippy::print_stdout)]
use std::fs;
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

fn main() {
    let mut args = std::env::args().skip(1);
    let folder = args.next().expect("a folder for the pictures");
    let seeds: u64 = args.next().map_or(4, |n| n.parse().expect("seeds"));
    fs::create_dir_all(&folder).expect("folder");
    let kinds = MapKind::ALL.map(|k| (format!("{k:?}"), Err(k)));
    let extremes = [
        ("alpine", [30, 50, 50, 100, 100]),
        ("soaked", [100, 100, 100, 50, 50]),
        ("lakes", [50, 0, 100, 0, 0]),
        ("steep-coast", [100, 0, 0, 100, 100]),
        ("dry-high", [0, 0, 0, 100, 0]),
    ]
    .map(|(name, v)| (name.to_string(), Ok(custom(v))));
    println!("map seed kind km bridges(m,n) steepest over8% nearest ms");
    for (name, map) in kinds.into_iter().chain(extremes) {
        for seed in 1..=seeds {
            let cfg = Config {
                seed,
                ..Config::default()
            };
            let world = match map {
                Ok(settings) => World::on_custom(settings, cfg, SIZE, SIZE),
                Err(kind) => World::on_map(kind, cfg, SIZE, SIZE),
            };
            let began = Instant::now();
            let mut world = world.with_outside_road();
            let ms = began.elapsed().as_millis();
            report(&name, seed, &mut world, ms);
            draw(&format!("{folder}/{name}-{seed}.ppm"), &world);
        }
    }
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

fn report(name: &str, seed: u64, world: &mut World, ms: u128) {
    let [x0, y0, x1, y1] = world.bounds();
    let middle = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let (mut km, mut steepest, mut over, mut near) = (0.0, 0.0f32, 0.0, f32::MAX);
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
            steepest = steepest.max(grade);
            if grade > 0.08 {
                over += len;
            }
        }
    }
    let kind = if gates == 2 { "across" } else { "in" };
    println!(
        "{name} {seed} {kind} {km:.1} ({long:.0},{}) {:.0}% {over:.0} {near:.0} {ms}",
        bridges.len() / 5,
        steepest * 100.0
    );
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
    let mut bytes = format!("P6 {PIXELS} {PIXELS} 255\n").into_bytes();
    bytes.extend(out.iter().flatten());
    fs::write(file, bytes).expect("picture");
}
