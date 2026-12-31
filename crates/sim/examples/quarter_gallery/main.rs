//! Pictures of the quarters the planner lays out (ADR 0108), for tuning its kinds.
//!   cargo run --release -p sim --example quarter_gallery -- <folder> [scene …]
#![allow(clippy::disallowed_methods, clippy::print_stdout)]
use std::time::Instant;

use sim::land::MapKind;
use sim::quarter::QuarterKind;
use sim::road::RoadClass;
use sim::{Command, Config, World};

mod draw;
use draw::picture;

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

/// Percent of lots with a corner under 40 degrees.
fn sharp(w: &World) -> f32 {
    let (mut lots, mut n, mut bad) = (Vec::new(), 0, 0);
    w.write_lot_outlines(&mut lots);
    let mut i = 0;
    while i < lots.len() {
        let k = lots[i] as usize;
        let p = lots[i + 1..i + 1 + 2 * k].as_chunks::<2>().0;
        let corner = |j: usize| {
            let (a, b, c) = (p[(j + k - 1) % k], p[j], p[(j + 1) % k]);
            let (u, v) = ([a[0] - b[0], a[1] - b[1]], [c[0] - b[0], c[1] - b[1]]);
            let dot = u[0] * v[0] + u[1] * v[1];
            dot / (u[0].hypot(u[1]) * v[0].hypot(v[1])).max(0.01)
        };
        bad += u32::from((0..k).any(|j| corner(j) > 0.766));
        n += 1;
        i += 1 + 2 * k;
    }
    100.0 * bad as f32 / n.max(1) as f32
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
            let size = match kind {
                QuarterKind::OldTown | QuarterKind::MainStreet | QuarterKind::StripMall => 380.0,
                _ => 560.0,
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
                    "{name} {kind:?} {seed}: {ms:.0} ms, {:.0}% sharp, ${}, {:.0} m {:?} {built}",
                    sharp(&w),
                    draft.cost,
                    draft.length,
                    draft.refusal
                );
                println!("{title}");
                picture(&w, &outline, 650.0 * i as f32, &title, &mut out);
            }
            out.push_str("</svg>");
            std::fs::write(format!("{folder}/{name}-{}.svg", kind as u8), out).expect("a picture");
        }
    }
}
