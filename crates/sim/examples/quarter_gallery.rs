//! Pictures of the quarters the planner lays out (ADR 0108), for tuning its kinds.
//!   cargo run --release -p sim --example quarter_gallery -- <folder> [scene …]
#![allow(clippy::disallowed_methods, clippy::print_stdout)]
use std::fmt::Write;
use std::time::Instant;

use sim::land::MapKind;
use sim::quarter::QuarterKind;
use sim::road::RoadClass;
use sim::{Command, Config, World};

const SEEDS: [u32; 3] = [1, 2, 3];
const SCENES: [&str; 8] = [
    "flat", "large", "edge", "stubs", "through", "concave", "river", "hills",
];

type Outline = Vec<(f32, f32)>;

fn road(w: &mut World, a: (f32, f32), b: (f32, f32), class: RoadClass) {
    let (ax, ay, bx, by) = (a.0, a.1, b.0, b.1);
    assert!(w.apply(Command::BuildRoad {
        ax,
        ay,
        bx,
        by,
        class
    }));
}

/// A place and an outline there, about `size` metres wide.
fn scene(name: &str, size: f32) -> (World, Outline) {
    let cfg = Config {
        seed: 7,
        ..Config::default()
    };
    let map = match name {
        "river" => MapKind::River,
        "hills" => MapKind::Hills,
        _ => MapKind::Flat,
    };
    let mut w = World::on_map(map, cfg, 30, 30);
    w.apply(Command::UnlockAll);
    let s = |x: f32, y: f32| (1500.0 + x * size, 1500.0 + y * size);
    let five = vec![
        s(-0.5, -0.4),
        s(0.35, -0.5),
        s(0.55, 0.1),
        s(0.1, 0.45),
        s(-0.55, 0.3),
    ];
    let side = vec![
        s(0.0, -0.4),
        s(0.8, -0.45),
        s(0.9, 0.3),
        s(0.35, 0.55),
        s(0.0, 0.4),
    ];
    let street = RoadClass::Street;
    let outline = match name {
        "edge" | "stubs" => {
            // A town of straight blocks west of the outline, some streets pointing at it.
            let x0 = 1500.0 - 300.0;
            for k in 0..6 {
                let y = 1500.0 - 0.6 * size + k as f32 * 0.24 * size;
                let end = if name == "stubs" && k % 2 == 1 {
                    60.0
                } else {
                    0.0
                };
                road(&mut w, (x0, y), (1500.0 - 8.0 + end, y), street);
            }
            for k in 0..4 {
                let x = x0 + k as f32 * 97.0;
                let class = if k == 3 { RoadClass::Main } else { street };
                let (a, b) = (1500.0 - 0.6 * size, 1500.0 + 0.6 * size);
                road(&mut w, (x, a), (x, b), class);
            }
            side
        }
        "through" => {
            road(&mut w, s(-1.0, -0.2), s(1.0, 0.15), RoadClass::Main);
            road(&mut w, s(0.1, -0.01), s(0.2, 0.9), street);
            five
        }
        "concave" => vec![
            s(-0.5, -0.5),
            s(0.5, -0.5),
            s(0.55, 0.0),
            s(0.0, 0.05),
            s(0.05, 0.5),
            s(-0.5, 0.45),
        ],
        "river" => {
            // Over the bank nearest the middle of the map.
            let bank = (0..200)
                .map(|k| (1500.0, 700.0 + 8.0 * k as f32))
                .find(|&(x, y)| w.land.in_river((x, y)))
                .unwrap_or((1500.0, 1500.0));
            let c = |x: f32, y: f32| (bank.0 + x * size, bank.1 + (y - 0.45) * size);
            vec![c(-0.5, -0.5), c(0.5, -0.5), c(0.5, 0.6), c(-0.5, 0.6)]
        }
        "large" => five
            .iter()
            .map(|p| ((p.0 - 1500.0) * 1.6 + 1500.0, (p.1 - 1500.0) * 1.6 + 1500.0))
            .collect(),
        _ => five,
    };
    (w, outline)
}

const ZONES: [&str; 13] = [
    "none", "#9fd08a", "#4f9a48", "#8fb7e8", "#3f6fc0", "#e6d27a", "#c9a227", "", "", "#c58ad8",
    "#6fc7c7", "#5fb98a", "",
];

fn picture(w: &World, outline: &[(f32, f32)], x: f32, title: &str, out: &mut String) {
    let size = 640.0;
    let (mut lo, mut hi) = ((f32::MAX, f32::MAX), (f32::MIN, f32::MIN));
    for p in outline {
        lo = (lo.0.min(p.0), lo.1.min(p.1));
        hi = (hi.0.max(p.0), hi.1.max(p.1));
    }
    let span = (hi.0 - lo.0).max(hi.1 - lo.1) + 160.0;
    let k = size / span;
    let mid = ((lo.0 + hi.0) / 2.0, (lo.1 + hi.1) / 2.0);
    let at = |p: (f32, f32)| {
        let sx = (p.0 - mid.0) * k + size / 2.0;
        (x + sx, size / 2.0 - (p.1 - mid.1) * k)
    };
    let points = |line: &[f32]| {
        line.chunks_exact(2).fold(String::new(), |mut s, p| {
            let (x, y) = at((p[0], p[1]));
            write!(s, "{x:.1},{y:.1} ").unwrap();
            s
        })
    };
    writeln!(
        out,
        "<svg x='{x}' y='0' width='{size}' height='{size}' viewBox='{x} 0 {size} {size}'>\
         <rect x='{x}' width='{size}' height='{size}' fill='#f3f0e6'/>"
    )
    .unwrap();
    // The land, in squares of 8 m.
    let n = (span / 8.0) as i32;
    for (r, c) in (0..n).flat_map(|r| (0..n).map(move |c| (r, c))) {
        let p = (
            mid.0 - span / 2.0 + 8.0 * c as f32,
            mid.1 - span / 2.0 + 8.0 * r as f32,
        );
        let land = &w.land;
        let fill = if land.in_river(p) {
            "#9cc4e4".to_owned()
        } else if land.on_cliff(p) {
            "#a08c78".to_owned()
        } else if land.slope(p) > 0.02 {
            let v = 235 - (land.slope(p) * 300.0).min(90.0) as i32;
            format!("rgb({v},{v},{})", v - 20)
        } else {
            continue;
        };
        let (px, py) = at(p);
        let s = 8.0 * k + 0.5;
        writeln!(
            out,
            "<rect x='{px:.1}' y='{:.1}' width='{s:.1}' height='{s:.1}' fill='{fill}'/>",
            py - s
        )
        .unwrap();
    }
    let mut lots = Vec::new();
    w.write_lot_outlines(&mut lots);
    let zones = w.lot_zones();
    let (mut i, mut l) = (0, 0);
    while i < lots.len() {
        let n = lots[i] as usize * 2;
        writeln!(
            out,
            "<polygon points='{}' fill='{}' stroke='#fff' stroke-width='.7'/>",
            points(&lots[i + 1..i + 1 + n]),
            ZONES[zones[l] as usize]
        )
        .unwrap();
        i += n + 1;
        l += 1;
    }
    let ring: Vec<f32> = outline.iter().flat_map(|p| [p.0, p.1]).collect();
    writeln!(
        out,
        "<polygon points='{}' fill='none' stroke='#d33' stroke-dasharray='6 4'/>",
        points(&ring)
    )
    .unwrap();
    for r in w.roads.active_roads() {
        let len = w.roads.lane_len[2 * r as usize];
        let n = (len / 5.0).ceil() as u32 + 1;
        let line: Vec<f32> = (0..=n)
            .flat_map(|j| {
                let (x, y) = w.roads.lane_point(2 * r, len * j as f32 / n as f32, 0.0);
                [x, y]
            })
            .collect();
        let class = w.roads.road_class(r);
        let (width, colour) = match class {
            RoadClass::Main => (13.0, "#444"),
            RoadClass::TreeLined => (9.0, "#476b46"),
            _ => (8.0, "#777"),
        };
        writeln!(
            out,
            "<polyline points='{}' fill='none' stroke='{colour}' stroke-width='{:.1}' stroke-linecap='round'/>",
            points(&line),
            width * k
        )
        .unwrap();
    }
    writeln!(
        out,
        "<text x='{}' y='20' font-size='14'>{title}</text></svg>",
        x + 8.0
    )
    .unwrap();
}

fn main() {
    let mut args = std::env::args().skip(1);
    let folder = args.next().expect("a folder to write to");
    let wanted: Vec<String> = args.collect();
    for name in SCENES {
        if !wanted.is_empty() && !wanted.iter().any(|w| w == name) {
            continue;
        }
        for kind in QuarterKind::ALL {
            let size = if kind == QuarterKind::OldTown {
                380.0
            } else {
                560.0
            };
            let mut out = String::from(
                "<svg xmlns='http://www.w3.org/2000/svg' width='1940' height='640' font-family='sans-serif'>",
            );
            for (i, seed) in SEEDS.into_iter().enumerate() {
                let (mut w, outline) = scene(name, size);
                let start = Instant::now();
                let draft = w.quarter_draft(kind, &outline, seed);
                let ms = start.elapsed().as_secs_f32() * 1000.0;
                let built = w.apply(Command::LayOut {
                    kind,
                    outline: outline.clone(),
                    seed,
                });
                let title = format!(
                    "{name} {kind:?} {seed}: {ms:.0} ms, ${}, {:.0} m {:?} {built}",
                    draft.cost, draft.length, draft.refusal
                );
                println!("{title}");
                picture(&w, &outline, 650.0 * i as f32, &title, &mut out);
            }
            out.push_str("</svg>");
            std::fs::write(format!("{folder}/{name}-{}.svg", kind as u8), out).expect("a picture");
        }
    }
}
