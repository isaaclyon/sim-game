//! A town zoned for homes, shops, offices and industry of any size (ADR 0109, 0110), to see how fast it grows and
//! whether a centre forms by itself.
//! `--seed N`, `--ticks N`, `--flat` (no land kept for houses), `--no-shops` (none zoned, so they only open where
//! enough people pass, ADR 0112), `--mixed` (homes and shops may share a building everywhere, ADR 0111), `--main N`
//! (which street across is the main road), `--through N` (the only street that joins the two halves of town),
//! `--build` (buildings take time to build, ADR 0117), `--save FILE`.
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
        "HHHOSSSHHI",
        "HHHOOSSHHI",
        "LHHHSSHHHI",
        "IHHHHHHHHL",
        "IIHHHHHHLI",
        "IIIHHHHIII",
    ],
    [
        "HHHHHHHIII",
        "HHHHHHHHHI",
        "HHHHSSHHHI",
        "HHHOSSSHHI",
        "HHHOOSSHHI",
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
    let plan = &PLANS[usize::from(args.iter().any(|a| a == "--flat"))];
    let mixed = args.iter().any(|a| a == "--mixed");
    let unpainted = args.iter().any(|a| a == "--no-shops");
    let main: usize = value("--main").map_or(4, |v| v.parse().unwrap());
    let through: Option<usize> = value("--through").map(|v| v.parse().unwrap());
    let cfg = Config {
        seed,
        ..Config::default()
    };
    let mut w = World::empty(cfg, 30, 30);
    if args.iter().any(|a| a == "--build") {
        w = w.with_construction();
    }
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
            road((x, y), (x + STEP, y), r == main);
        }
    }
    for c in 0..=cols {
        for r in 0..rows {
            let (x, y) = (c as f32 * STEP, r as f32 * STEP);
            if r != 4 || through.is_none_or(|t| t == c) {
                road((x, y), (x, y + STEP), c == 5);
            }
        }
    }
    for (r, row) in plan.iter().enumerate() {
        for (c, k) in row.chars().enumerate() {
            let zone = match k {
                'L' => Zone::ResidentialLow,
                'S' if !unpainted => Zone::Shops,
                'O' => Zone::Office,
                'I' => Zone::Industry,
                _ => Zone::Homes,
            };
            let zone = match zone {
                Zone::Homes if mixed => Zone::HomesMixed,
                Zone::Shops if mixed => Zone::ShopsMixed,
                zone => zone,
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
        "tick pop jobless demand houses-wanted | house plex town walkup flats | shop store light heavy offices floors | mixed closing ms/tick"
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
        let offices: Vec<f32> = (w.buildings.active_buildings())
            .filter(|&b| w.buildings.zone[b as usize] == Zone::Office)
            .map(|b| w.buildings.height[b as usize] / 4.0)
            .collect();
        let floors = offices.iter().sum::<f32>() / offices.len().max(1) as f32;
        println!(
            "{} {} {} {} {} | {} {} {} {} {} | {} {} {} {} {} {floors:.1} | {} {} {ms:.3}",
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
            count(Zone::CommercialLow),
            count(Zone::CommercialHigh),
            count(Zone::IndustrialLow),
            count(Zone::IndustrialHigh),
            count(Zone::Office),
            count(Zone::Mixed),
            closing.count(),
        );
    }
    // What the homes zoned so could carry, then the densest home on each block, and why the rest wait.
    let mut carries = Vec::new();
    w.write_density_map(&mut carries);
    let (mut at, mut levels) = (0, [0; 4]);
    while at < carries.len() {
        levels[carries[at] as usize] += 1;
        at += 2 + 2 * carries[at + 1] as usize;
    }
    println!("carries {levels:?}");
    // How many flats over shops have 1, 2, … floors of flats, by 200 m rings round the middle.
    let mut rings = [[0u32; 7]; 4];
    for b in w.buildings.active_buildings() {
        if w.buildings.zone[b as usize] == Zone::Mixed {
            let (x, y) = w.buildings.footprint(b)[0];
            let half = (cols as f32 * STEP / 2.0, rows as f32 * STEP / 2.0);
            let far = (x - ox - half.0).hypot(y - oy - half.1);
            let flats = ((w.buildings.height[b as usize] - 4.0) / 3.0) as usize;
            rings[((far / 200.0) as usize).min(3)][flats.min(6)] += 1;
        }
    }
    println!("flats over shops {rings:?}");
    busy_places(&w, (ox, oy), (cols, rows));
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
            _ => '.',
        };
        if let Some(cell) = map.get_mut(r).and_then(|row| row.get_mut(c)) {
            *cell = (*cell).max(k);
        }
        if let Some(o) = w.outlook(b) {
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

/// How busy the lots are by tenths, and how busy shops' places are; then the busiest lot on each block, in
/// tenths, and the shops on land for homes as `+`.
fn busy_places(w: &World, (ox, oy): (f32, f32), (cols, rows): (usize, usize)) {
    let mut map = Vec::new();
    w.write_bustle_map(&mut map);
    let (mut at, mut tenths) = (0, [0; 11]);
    let mut blocks = vec![vec![0.0f32; cols]; rows];
    while at < map.len() {
        let (level, n) = (map[at], map[at + 1] as usize);
        tenths[(level * 10.0) as usize] += 1;
        let (x, y) = (map[at + 2], map[at + 3]);
        let (c, r) = (((x - ox) / STEP) as usize, ((y - oy) / STEP) as usize);
        if let Some(b) = blocks.get_mut(r).and_then(|row| row.get_mut(c)) {
            *b = b.max(level);
        }
        at += 2 + 2 * n;
    }
    println!("busy by tenths {tenths:?}");
    let mut here = vec![vec![0; cols]; rows];
    let (mut shops, mut corners, mut among, mut corner_shops) = ([0; 11], 0, 0, String::new());
    for b in w.buildings.active_buildings() {
        let Some(f) = w.shop_footfall(b) else {
            continue;
        };
        shops[(f.score * 10.0) as usize] += 1;
        corners += u32::from(f.corner);
        let (x, y) = w.buildings.footprint(b)[0];
        let (c, r) = (((x - ox) / STEP) as usize, ((y - oy) / STEP) as usize);
        here[r.min(rows - 1)][c.min(cols - 1)] += 1;
        if w.lots.zone(w.buildings.lot[b as usize], &w.zones) == Zone::Homes {
            among += 1;
            corner_shops += &format!(
                "{:.2}/{}/{}{} ",
                f.score,
                f.on_foot,
                f.driving,
                if f.corner { "c" } else { "" }
            );
        }
    }
    println!("shops {shops:?}, on corners {corners}, among homes {among}: {corner_shops}");
    println!("busiest lot on each block, in tenths, and how many shops there are on it");
    for (busy, shops) in blocks.iter().zip(&here).rev() {
        let busy: String = (busy.iter())
            .map(|v| ((v * 10.0) as u32).to_string())
            .collect();
        println!("{busy} {shops:2?}");
    }
}
