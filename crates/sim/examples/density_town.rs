//! A town zoned for homes as dense as the place asks for (ADR 0109), to see whether a centre forms by itself.
//! `--seed N`, `--ticks N`, `--flat` (no land kept for houses), `--busy` (more jobs), `--save FILE`.
#![allow(clippy::disallowed_methods, clippy::print_stdout)]
use sim::power::PlantKind;
use sim::road::RoadClass;
use sim::water::WaterKind;
use sim::{Command, Config, Era, World, Zone};

const STEP: f32 = 110.0;
const PLANS: [[&str; 9]; 2] = [
    [
        "LLLHHHHIII",
        "LHHHHHHHHL",
        "LHHHSSHHHI",
        "HHHSSSSHHI",
        "HHHSSSSHHI",
        "LHHHSSHHHI",
        "IHHHHHHHHL",
        "IIHHHHHHLI",
        "IIIHHHHIII",
    ],
    [
        "HHHHHHHIII",
        "HHHHHHHHHI",
        "HHHHSSHHHI",
        "HHHSSSSHHI",
        "HHHSSSSHHI",
        "HHHHSSHHHI",
        "IHHHHHHHHH",
        "IIHHHHHHHI",
        "IIIHHHHIII",
    ],
];

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let value = |n: &str| (args.iter().position(|a| a == n)).and_then(|k| args.get(k + 1).cloned());
    let seed: u64 = value("--seed").map_or(1, |v| v.parse().unwrap());
    let ticks: u64 = value("--ticks").map_or(300_000, |v| v.parse().unwrap());
    let busy = args.iter().any(|a| a == "--busy");
    let plan = &PLANS[usize::from(args.iter().any(|a| a == "--flat"))];
    let cfg = Config {
        seed,
        ..Config::default()
    };
    let mut w = World::empty(cfg, 30, 30);
    w.apply(Command::UnlockAll);
    if args.iter().any(|a| a == "--village") {
        w = w.with_era(Era::Village);
    }
    w.apply(Command::SetFires { on: false });
    let (ox, oy) = (1_000.0, 1_000.0);
    let (cols, rows) = (plan[0].len(), plan.len());
    let mut road = |a: (f32, f32), b: (f32, f32), main| {
        let class = if main {
            RoadClass::Main
        } else {
            RoadClass::Street
        };
        let (ax, ay, bx, by) = (ox + a.0, oy + a.1, ox + b.0, oy + b.1);
        w.apply(Command::BuildRoad {
            ax,
            ay,
            bx,
            by,
            class,
        });
    };
    for r in 0..=rows {
        for c in 0..cols {
            let (x, y) = (c as f32 * STEP, r as f32 * STEP);
            road((x, y), (x + STEP, y), r == 4);
        }
    }
    for c in 0..=cols {
        for r in 0..rows {
            let (x, y) = (c as f32 * STEP, r as f32 * STEP);
            road((x, y), (x, y + STEP), c == 5);
        }
    }
    for (r, row) in plan.iter().enumerate() {
        for (c, k) in row.chars().enumerate() {
            let zone = match k {
                'L' => Zone::ResidentialLow,
                'S' if busy || (r + c) % 3 == 0 => Zone::CommercialHigh,
                'S' => Zone::CommercialLow,
                'I' if busy => Zone::IndustrialHigh,
                'I' => Zone::IndustrialLow,
                _ => Zone::Homes,
            };
            let (x, y) = (ox + (c as f32 + 0.5) * STEP, oy + (r as f32 + 0.5) * STEP);
            w.apply(Command::FillBlock { x, y, zone });
        }
    }
    for k in 0..4 {
        w.apply(Command::PlacePlant {
            kind: PlantKind::Gas,
            x: ox + cols as f32 * STEP + 25.0,
            y: oy + k as f32 * 150.0 + 40.0,
        });
    }
    for k in 0..8 {
        w.apply(Command::PlaceWater {
            kind: WaterKind::Pump,
            x: ox + k as f32 * STEP + 40.0,
            y: oy - 15.0,
        });
    }
    println!(
        "tick pop jobless demand houses-wanted | house plex town walkup flats | closing ms/tick"
    );
    for part in 1..=12 {
        let start = std::time::Instant::now();
        for _ in 0..ticks / 12 {
            w.tick();
        }
        let ms = start.elapsed().as_secs_f64() * 1000.0 / (ticks / 12) as f64;
        let s = w.stats();
        let count = |z: Zone| {
            (w.buildings.active_buildings())
                .filter(|&b| w.buildings.zone[b as usize] == z)
                .count()
        };
        let closing = (w.buildings.active_buildings()).filter(|&b| w.building_closing(b));
        println!(
            "{} {} {} {} {} | {} {} {} {} {} | {} {ms:.3}",
            part * ticks / 12,
            s.population,
            s.unemployed,
            s.demand.residential,
            s.demand.houses,
            count(Zone::ResidentialLow),
            count(Zone::Plex),
            count(Zone::Townhouse),
            count(Zone::WalkUp),
            count(Zone::ResidentialHigh),
            closing.count(),
        );
    }
    // The densest home on each block, and why the rest wait.
    let mut map = vec![vec!['.'; cols]; rows];
    let mut holds = std::collections::BTreeMap::new();
    for b in w.buildings.active_buildings() {
        let ring = w.buildings.footprint(b);
        let (x, y) = ring[0];
        let (c, r) = (((x - ox) / STEP) as usize, ((y - oy) / STEP) as usize);
        let k = match w.buildings.zone[b as usize] {
            Zone::ResidentialLow => '1',
            Zone::Plex => '2',
            Zone::Townhouse => '3',
            Zone::WalkUp => '4',
            Zone::ResidentialHigh => '5',
            _ => continue,
        };
        if let Some(cell) = map.get_mut(r).and_then(|row| row.get_mut(c)) {
            *cell = (*cell).max(k);
        }
        if let Some(o) = w.home_outlook(b) {
            *holds
                .entry(format!("{:?} {:?}", o.next, o.hold))
                .or_insert(0) += 1;
        }
    }
    for row in map.iter().rev() {
        println!("{}", row.iter().collect::<String>());
    }
    println!("{holds:#?}");
    if let Some(path) = value("--save") {
        std::fs::write(path, w.save().unwrap()).unwrap();
    }
}
