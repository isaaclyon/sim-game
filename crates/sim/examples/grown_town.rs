//! Towns grown by themselves on uneven streets, to see how blocks are cut (ADR 0090) and what that does to a town.
#![allow(clippy::disallowed_methods, clippy::print_stdout)]
use sim::land::MapKind;
use sim::power::PlantKind;
use sim::road::RoadClass;
use sim::water::WaterKind;
use sim::world::SchoolKind;
use sim::{Command, Config, World, Zone};

/// Streets at uneven distances, some main roads, a bend in one corner and homes, shops and work.
fn town(w: &mut World, ox: f32, oy: f32) {
    let xs = [0., 120., 215., 370., 490., 560., 700., 820., 980., 1100.];
    let ys = [0., 100., 220., 300., 420., 555., 640.];
    let (cols, rows) = (xs.len(), ys.len());
    let mut road = |a: (f32, f32), b: (f32, f32), class| {
        w.apply(Command::BuildRoad {
            ax: ox + a.0,
            ay: oy + a.1,
            bx: ox + b.0,
            by: oy + b.1,
            class,
        })
    };
    for (r, &y) in ys.iter().enumerate() {
        let class = if r == 3 {
            RoadClass::Main
        } else if r % 2 == 1 {
            RoadClass::TreeLined
        } else {
            RoadClass::Street
        };
        for c in 0..cols - 1 {
            road((xs[c], y), (xs[c + 1], y), class);
        }
    }
    for (c, &x) in xs.iter().enumerate() {
        let class = if c == 4 {
            RoadClass::Main
        } else {
            RoadClass::Street
        };
        for r in 0..rows - 1 {
            road((x, ys[r]), (x, ys[r + 1]), class);
        }
    }
    // h houses, t townhouses, a apartments, s shops, S stores, m flats over shops, o offices, i industry
    let plan = [
        "hhhthhsii",
        "hhhthshii",
        "hhsmSaoii",
        "hhsmSaoii",
        "hhhtshhoi",
        "hhhhhthhi",
    ];
    for (r, row) in plan.iter().enumerate() {
        for (c, k) in row.chars().enumerate() {
            let zone = match k {
                't' => Zone::Townhouse,
                'a' => Zone::ResidentialHigh,
                's' => Zone::CommercialLow,
                'S' => Zone::CommercialHigh,
                'm' => Zone::Mixed,
                'o' => Zone::Office,
                'i' => Zone::IndustrialLow,
                _ => Zone::ResidentialLow,
            };
            let (x, y) = (
                ox + (xs[c] + xs[c + 1]) / 2.0,
                oy + (ys[r] + ys[r + 1]) / 2.0,
            );
            w.apply(Command::FillBlock { x, y, zone });
        }
    }
    for (kind, x, y) in [
        (SchoolKind::Primary, 290., 300.),
        (SchoolKind::High, 640., 555.),
    ] {
        w.apply(Command::PlaceSchool {
            kind,
            x: ox + x,
            y: oy + y + 9.0,
        });
    }
    w.apply(Command::PlaceStation {
        x: ox + 440.,
        y: oy + 312.,
    });
    w.apply(Command::SetFires { on: false });
    for y in [0., 100., 220., 420.] {
        w.apply(Command::PlacePlant {
            kind: PlantKind::Gas,
            x: ox + 1125.,
            y: oy + y + 40.0,
        });
    }
    for x in [60., 160., 300., 420., 520., 640., 760.] {
        w.apply(Command::PlaceWater {
            kind: WaterKind::Pump,
            x: ox + x,
            y: oy - 15.0,
        });
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let value = |n: &str| {
        args.iter()
            .position(|a| a == n)
            .and_then(|k| args.get(k + 1).cloned())
    };
    let seed: u64 = value("--seed").map_or(1, |v| v.parse().unwrap());
    let ticks: u64 = value("--ticks").map_or(200_000, |v| v.parse().unwrap());
    let cfg = Config {
        seed,
        ..Config::default()
    };
    let mut w = if let Some(p) = value("--city") {
        World::load(&std::fs::read(p).unwrap()).unwrap()
    } else if args.iter().any(|a| a == "--river") {
        World::on_map(MapKind::River, cfg, 40, 40)
    } else if args.iter().any(|a| a == "--hills") {
        World::on_map(MapKind::Hills, cfg, 60, 60)
    } else if let Some(kind) = value("--map") {
        let kind = MapKind::from_u8(kind.parse().unwrap()).unwrap();
        World::on_map(kind, cfg, 60, 60)
    } else {
        World::empty(cfg, 24, 24)
    };
    if value("--city").is_none() {
        assert!(w.apply(Command::UnlockAll));
        let b = w.bounds();
        if args.iter().any(|a| a == "--grid") {
            for c in 0..=8 {
                for r in 0..8 {
                    let (x, y) = (c as f32 * 120., r as f32 * 120.);
                    w.apply(Command::BuildRoad {
                        ax: x,
                        ay: y,
                        bx: x,
                        by: y + 120.,
                        class: RoadClass::Street,
                    });
                    w.apply(Command::BuildRoad {
                        ax: y,
                        ay: x,
                        bx: y + 120.,
                        by: x,
                        class: RoadClass::Street,
                    });
                }
            }
            let plan = [
                "hhhssoii", "hthsSoii", "hhtaSaoi", "hthamaoi", "hhtsmtoi", "hhhtsaoi", "hthhsaii",
                "hhhhshii",
            ];
            for (r, row) in plan.iter().enumerate() {
                for (c, k) in row.chars().enumerate() {
                    let zone = match k {
                        't' => Zone::Townhouse,
                        'a' => Zone::ResidentialHigh,
                        's' => Zone::CommercialLow,
                        'S' => Zone::CommercialHigh,
                        'm' => Zone::Mixed,
                        'o' => Zone::Office,
                        'i' => Zone::IndustrialLow,
                        _ => Zone::ResidentialLow,
                    };
                    w.apply(Command::FillBlock {
                        x: c as f32 * 120. + 60.,
                        y: r as f32 * 120. + 60.,
                        zone,
                    });
                }
            }
            for k in 0..5 {
                w.apply(Command::PlacePlant {
                    kind: PlantKind::Gas,
                    x: 985.,
                    y: 60. + 120. * k as f32,
                });
            }
            for k in 0..8 {
                w.apply(Command::PlaceWater {
                    kind: WaterKind::Pump,
                    x: 60. + 120. * k as f32,
                    y: -15.,
                });
            }
        } else {
            let at = |n: &str| value(n).map_or(0.0, |v| v.parse::<f32>().unwrap());
            let (x, y) = (
                (b[0] + b[2]) / 2.0 - 550. + at("--east"),
                (b[1] + b[3]) / 2.0 - 320. + at("--north"),
            );
            town(&mut w, x, y);
            // Beaches, where the first street is near the sea.
            for k in 0..30 {
                let (x, y) = (x + 20. + 36. * k as f32, y - 60.);
                let kind = sim::world::ParkKind::Beach;
                if w.apply(Command::PlacePark { kind, x, y }) {
                    println!("a beach at {x} {y}");
                }
            }
            println!("town at {x} {y}, up to {} m high", {
                let h = |i: u32| {
                    w.land
                        .height((x + (i % 12) as f32 * 100., y + (i / 12) as f32 * 80.))
                };
                (0..108).map(h).fold(0.0, f32::max)
            });
        }
    }
    for _ in 0..ticks {
        w.tick();
    }
    let mut s = Vec::new();
    w.write_road_segments(&mut s);
    let near = |c: u32| {
        let mut d = f32::MAX;
        let p = w.zones.centre(c);
        for q in s.chunks(5) {
            let (dx, dy) = (q[2] - q[0], q[3] - q[1]);
            let t = (((p.0 - q[0]) * dx + (p.1 - q[1]) * dy) / (dx * dx + dy * dy)).clamp(0., 1.);
            d = d.min((q[0] + dx * t - p.0).hypot(q[1] + dy * t - p.1));
        }
        d
    };
    let zoned: Vec<u32> = (0..w.zones.cells.len() as u32)
        .filter(|&c| w.zones.cells[c as usize] != 0 && near(c) >= 6.0)
        .collect();
    let held = zoned.iter().filter(|&&c| w.lots.owner(c).is_some()).count();
    println!(
        "zoned cells {} in lots {:.2}%",
        zoned.len(),
        100. * held as f64 / zoned.len() as f64
    );
    for z in [
        Zone::ResidentialLow,
        Zone::Townhouse,
        Zone::ResidentialHigh,
        Zone::CommercialLow,
        Zone::CommercialHigh,
        Zone::Mixed,
        Zone::Office,
        Zone::IndustrialLow,
    ] {
        let lots: Vec<u32> = w
            .lots
            .active_lots()
            .filter(|&l| w.lots.zone(l, &w.zones) == z)
            .collect();
        let built: Vec<u32> = w
            .buildings
            .active_buildings()
            .filter(|&b| lots.contains(&w.buildings.lot[b as usize]))
            .collect();
        let area = |r: &[(f32, f32)]| {
            (0..r.len())
                .map(|i| {
                    let (a, b) = (r[i], r[(i + 1) % r.len()]);
                    a.0 * b.1 - a.1 * b.0
                })
                .sum::<f32>()
                .abs()
                / 2.
        };
        let foot: f32 = built.iter().map(|&b| area(w.buildings.footprint(b))).sum();
        let mut f: Vec<f32> = lots.iter().map(|&l| w.lots.frontage[l as usize]).collect();
        f.sort_by(f32::total_cmp);
        let sized: f32 = lots.iter().map(|&l| area(w.lots.outline(l))).sum();
        println!(
            "{z:?}: lots {} built {} footprint {foot:.0} land {sized:.0} width {:?} {:?} {:?}",
            lots.len(),
            built.len(),
            f.first(),
            f.get(f.len() / 2),
            f.last()
        );
    }
    let s = w.stats();
    let mut v: Vec<u16> = (0..w.citizens.active.len())
        .filter(|&i| {
            w.citizens.active[i] && w.citizens.job[i].is_some() && w.citizens.commute[i] > 0
        })
        .map(|i| w.citizens.commute[i])
        .collect();
    v.sort_unstable();
    println!(
        "people {} unemployed {} home tax {} job tax {} commute median {:?} p90 {:?} mean {:.1}",
        s.population,
        s.unemployed,
        s.money.home_tax_cents / 100,
        s.money.job_tax_cents / 100,
        v.get(v.len() / 2),
        v.get(v.len() * 9 / 10),
        v.iter().map(|&x| f64::from(x)).sum::<f64>() / v.len().max(1) as f64
    );
    println!("demand {:?} bounds {:?}", s.demand, w.bounds());
    if let Some(p) = value("--save") {
        std::fs::write(p, w.save().unwrap()).unwrap();
    }
    if let Some(p) = value("--lots") {
        let mut o = Vec::new();
        w.write_lot_outlines(&mut o);
        let z = w.lot_zones();
        let mut t = String::new();
        let mut at = 0;
        for z in z {
            let n = o[at] as usize;
            t += &format!("{z}");
            for v in &o[at + 1..at + 1 + 2 * n] {
                t += &format!(" {v:.2}");
            }
            t += "\n";
            at += 1 + 2 * n;
        }
        std::fs::write(p, t).unwrap();
    }
}
