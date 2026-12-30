//! A town grown on the road from outside (ADR 0104, 0106): who drives in, what it does to the roads and
//! what it brings in.
//!
//!     cargo run --release -p sim --example highway_town -- --size 8 --links 2 --days 6
//!
//! `--size` blocks each way, `--links` streets to the highway, `--main` makes those and the streets on
//! from them main roads, `--work` zones no homes past the first rows, `--cut DAY` takes the first link
//! away again, `--save FILE` writes the city at the end, `--hour` of the last
//! day.

#![allow(clippy::disallowed_methods, clippy::print_stdout)]
use std::time::Instant;

use sim::agents::AgentState;
use sim::clock::clock_at;
use sim::land::MapKind;
use sim::power::PlantKind;
use sim::road::RoadClass;
use sim::water::WaterKind;
use sim::world::{Errand, SchoolKind};
use sim::{Command, Config, World, Zone};

const CELL: f32 = 110.0;

fn dist(a: (f32, f32), b: (f32, f32)) -> f32 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

struct Site {
    ax: f32,
    ay: f32,
    u: (f32, f32),
}

impl Site {
    fn at(&self, u: f32, v: f32) -> (f32, f32) {
        let (x, y) = self.u;
        (self.ax + x * u - y * v, self.ay + y * u + x * v)
    }
}

fn build(w: &mut World, a: (f32, f32), b: (f32, f32), class: RoadClass) -> bool {
    w.apply(Command::BuildRoad {
        ax: a.0,
        ay: a.1,
        bx: b.0,
        by: b.1,
        class,
    })
}

fn town(w: &mut World, size: i32, links: i32, link: RoadClass, work: bool) {
    let mut s = Vec::new();
    w.write_first_street(&mut s);
    let len = dist((s[0], s[1]), (s[2], s[3]));
    let site = Site {
        ax: s[2],
        ay: s[3],
        u: ((s[2] - s[0]) / len, (s[3] - s[1]) / len),
    };
    assert!(build(w, (s[0], s[1]), (s[2], s[3]), link));
    // The first street comes in at the middle of the near side.
    let half = size / 2;
    let v0 = -(half as f32) * CELL;
    let far = size as f32 * CELL;
    for k in 0..=size {
        let at = v0 + k as f32 * CELL;
        let on_link = k == half || links > 1 && k == 0 || links > 2 && k == size;
        let class = if on_link { link } else { RoadClass::Street };
        for c in 0..size {
            let (u0, u1) = (c as f32 * CELL, (c + 1) as f32 * CELL);
            build(w, site.at(u0, at), site.at(u1, at), class);
        }
    }
    for c in 0..=size {
        for k in 0..size {
            let (u, v) = (c as f32 * CELL, v0 + k as f32 * CELL);
            build(w, site.at(u, v), site.at(u, v + CELL), RoadClass::Street);
        }
    }
    for k in 1..links {
        let from = site.at(0.0, if k == 1 { v0 } else { v0 + far });
        let b = w.bounds();
        let inside = |l: &[f32]| b[0] < l[0] && l[0] < b[2] && b[1] < l[1] && l[1] < b[3];
        let mut lines = Vec::new();
        w.write_road_segments(&mut lines);
        let near = (lines.chunks(5))
            .filter(|l| l[4] == RoadClass::Outside.code() as f32 && inside(l))
            .map(|l| (l[0], l[1]))
            .min_by(|a, b| dist(*a, from).total_cmp(&dist(*b, from)))
            .unwrap();
        println!("link {k}: {}", build(w, near, from, link));
    }
    // h houses, t townhouses, a apartments, s shops, S stores, m flats over shops, o offices, i industry.
    // Offices take high-school graduates, so there are few. Industry is far from most homes.
    let plan = ["hhsthhii", "hthsahsi", "hsathtii", "htmsSaoi"];
    for r in 0..size {
        for c in 0..size {
            let row = plan[r as usize % plan.len()].as_bytes();
            let col = (c as usize * row.len() / size as usize).min(row.len() - 1);
            let zone = match row[col] {
                _ if work && r > 1 => [Zone::IndustrialLow, Zone::CommercialLow][c as usize % 2],
                b't' => Zone::Townhouse,
                b'a' => Zone::ResidentialHigh,
                b's' => Zone::CommercialLow,
                b'S' => Zone::CommercialHigh,
                b'm' => Zone::Mixed,
                b'o' => Zone::Office,
                b'i' => Zone::IndustrialLow,
                _ => Zone::ResidentialLow,
            };
            let (x, y) = site.at((c as f32 + 0.5) * CELL, v0 + (r as f32 + 0.5) * CELL);
            w.apply(Command::FillBlock { x, y, zone });
        }
    }
    for k in 0..size {
        let v = v0 + (k as f32 + 0.5) * CELL;
        let (x, y) = site.at(far + 25.0, v);
        let kind = PlantKind::Gas;
        w.apply(Command::PlacePlant { kind, x, y });
    }
    for k in 0..size {
        let u = (k as f32 + 0.5) * CELL;
        for v in [v0 - 15.0, v0 + far + 15.0] {
            let (x, y) = site.at(u, v);
            let kind = WaterKind::Pump;
            w.apply(Command::PlaceWater { kind, x, y });
        }
    }
    for (kind, u) in [(SchoolKind::Primary, 1.3), (SchoolKind::High, 2.6)] {
        let (x, y) = site.at(u * CELL, 12.0);
        w.apply(Command::PlaceSchool { kind, x, y });
    }
    w.apply(Command::SetFires { on: false });
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let value = |n: &str| {
        let k = args.iter().position(|a| a == n)?;
        args.get(k + 1).cloned()
    };
    let int = |n: &str, d: i32| value(n).map_or(d, |v| v.parse().unwrap());
    let has = |n: &str| args.iter().any(|a| a == n);
    let cfg = Config {
        seed: int("--seed", 1) as u64,
        ..Config::default()
    };
    let mut w = World::on_map(MapKind::Flat, cfg, 60, 60).with_outside_road();
    w.apply(Command::UnlockAll);
    let link = if has("--main") {
        RoadClass::Main
    } else {
        RoadClass::Street
    };
    town(
        &mut w,
        int("--size", 8),
        int("--links", 1),
        link,
        has("--work"),
    );
    let days = int("--days", 6) as u32;
    let stop = int("--hour", 24) as u32 * 3600;
    let mut cut = value("--cut").map(|d| d.parse::<u32>().unwrap());
    let every = int("--every", 3) as u32;
    let start = Instant::now();
    let (mut hour, mut worst, mut stuck) = (99, 0.0f64, 0);
    loop {
        let t = Instant::now();
        w.tick();
        worst = worst.max(t.elapsed().as_secs_f64() * 1e3);
        let clock = clock_at(w.tick_count(), w.cfg.dt);
        if clock.day > days || clock.day == days && clock.second_of_day >= stop {
            break;
        }
        if cut == Some(clock.day) {
            cut = None;
            let mut s = Vec::new();
            w.write_first_street(&mut s);
            let (x, y) = ((s[0] + s[2]) / 2.0, (s[1] + s[3]) / 2.0);
            println!("cut: {}", w.apply(Command::DeleteRoad { x, y }));
        }
        let now = clock.second_of_day / 3600;
        if now == hour {
            continue;
        }
        hour = now;
        if !now.is_multiple_of(every) {
            continue;
        }
        let s = w.stats();
        // Cars on the highway: how many, how fast, and what each on it from outside is doing.
        let (mut on, mut speed) = (0, 0.0);
        for a in 0..w.agents.len() {
            if w.agents.state[a] == AgentState::Driving
                && w.roads.lane_class(w.agents.lane[a]) == RoadClass::Outside
            {
                on += 1;
                speed += w.agents.speed[a];
            }
        }
        let mut doing = [0; 6];
        for a in 0..w.agents.len() as u32 {
            if let Some(i) = w.outsider_info(a) {
                doing[match i.errand {
                    Errand::MovingIn(_) => 0,
                    Errand::MovingOut => 1,
                    Errand::ToWork(_) => 3,
                    Errand::FromWork(_) => 4,
                    Errand::Truck(_) => 5,
                    _ => 2,
                }] += 1;
            }
        }
        println!(
            "day {} {now:02}h people {:4} jobless {:3} from outside {:3} wanted {:?} drive {:3} in/out/by/work/home/truck {doing:?} highway {on} at {:.1} m/s stuck {} tax {} + {}",
            clock.day,
            s.population,
            s.unemployed,
            s.commuters,
            (
                s.demand.residential,
                s.demand.commercial,
                s.demand.industrial
            ),
            s.driving,
            speed / on.max(1) as f32,
            s.despawned_stuck - stuck,
            s.money.home_tax_cents / 100,
            s.money.job_tax_cents / 100,
        );
        stuck = s.despawned_stuck;
    }
    let ticks = w.tick_count() as f64;
    println!(
        "{:.3} ms a tick, worst {worst:.1}; signs {:?}",
        start.elapsed().as_secs_f64() * 1e3 / ticks,
        w.advice()
            .iter()
            .map(|a| (a.need, a.count))
            .collect::<Vec<_>>()
    );
    if let Some(p) = value("--save") {
        std::fs::write(p, w.save().unwrap()).unwrap();
    }
}
