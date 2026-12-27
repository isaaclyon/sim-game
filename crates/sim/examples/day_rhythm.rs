//! What a town does over a day (ADR 0081): trips started and people under way per clock hour.
//!
//!     cargo run --release -p sim --example day_rhythm -- --seed 2 --day 4
//!     cargo run --release -p sim --example day_rhythm -- --city old.city
//!
//! `--rows` leaves all but that many rows of blocks empty. Grows a town of homes, shops, offices, industry, two schools and a bus line, or loads a save,
//! runs to 05:00 of `--day` (the next day for a save) and counts for 24 hours. `--loop` runs four
//! buses round a loop instead, and `--apart` leaves 700 m empty between homes and work. `--river` has homes on one bank, work on
//! the other and one bridge. `--parks` adds public spaces, `--crosswalks` sixteen crossings mid-block, and `--main` makes every
//! other street a main road. `--save FILE` writes the city as it is at 05:00, or at `--hour`, and stops.

// Reports to stdout; nothing here feeds sim state.
#![allow(clippy::disallowed_methods, clippy::print_stdout)]

use std::time::Instant;

use sim::agents::AgentState;
use sim::citizen::Activity;
use sim::clock::clock_at;
use sim::rng::Rng;
use sim::road::{RoadClass, RoadNetwork};
use sim::world::{ParkKind, SchoolKind};
use sim::{Command, Config, World, Zone};

const WHY: [&str; 6] = ["home", "work", "out", "school", "lift", "break"];
const HOW: [&str; 4] = ["foot", "bike", "bus", "car"];

fn town(seed: u64, blocks: usize, ring: bool, apart: bool) -> World {
    let mut w = World::new(
        Config {
            seed,
            ignore_demand: true,
            ..Config::default()
        },
        RoadNetwork::generate_lattice(13, 9, 120.0),
        Rng::new(seed),
    );
    assert!(w.apply(Command::UnlockAll));
    // One letter per block: a, h, t = homes (towers, houses, townhouses), s, m = shops, o =
    // offices, i = industry.
    let plan = [
        "hhhhtttsoooi",
        "hhshttmsoosi",
        "htttaammsooi",
        "hhstaamsoosi",
        "hhttaammsoii",
        "hhshttmsoosi",
        "hhhhtttsooii",
        "hhhhhtttsoii",
    ];
    for (r, row) in plan.iter().take(blocks).enumerate() {
        for (c, k) in row.chars().enumerate() {
            if apart && (3..9).contains(&c) {
                continue;
            }
            let zone = match k {
                'a' => Zone::ResidentialHigh,
                't' => Zone::Townhouse,
                's' => Zone::CommercialLow,
                'm' => Zone::Mixed,
                'o' => Zone::Office,
                'i' => Zone::IndustrialLow,
                _ => Zone::ResidentialLow,
            };
            let (x, y) = (c as f32 * 120.0 + 60.0, r as f32 * 120.0 + 60.0);
            assert!(w.apply(Command::FillBlock { x, y, zone }));
        }
    }
    for (kind, x, y) in [
        (SchoolKind::Primary, 420.0, 490.0),
        (SchoolKind::High, 540.0, 730.0),
    ] {
        assert!(w.apply(Command::PlaceSchool { kind, x, y }));
    }
    if ring {
        // Round the middle of town, homes to offices along one street and back along another.
        w.apply(Command::StartLoop {
            line: 0,
            x: 180.0,
            y: 485.0,
        });
        for (x, y) in [
            (420.0, 485.0),
            (660.0, 485.0),
            (900.0, 485.0),
            (1140.0, 485.0),
        ]
        .into_iter()
        .chain([
            (1140.0, 715.0),
            (900.0, 715.0),
            (660.0, 715.0),
            (420.0, 715.0),
        ])
        .chain([(180.0, 715.0)])
        {
            w.apply(Command::PlaceStop { line: 0, x, y });
        }
        let (x, y) = (180.0, 485.0);
        assert!(w.apply(Command::SetUnits { x, y, units: 4 }));
        return w;
    }
    for x in [60.0, 300.0, 540.0, 780.0, 1020.0, 1300.0] {
        let y = 485.0;
        w.apply(Command::PlaceStop { line: 0, x, y });
    }
    w
}

/// Homes on one bank and work on the other, with one bridge between them.
fn river_town(seed: u64) -> World {
    let mut w = World::river(
        Config {
            seed,
            ignore_demand: true,
            ..Config::default()
        },
        60,
        60,
    );
    assert!(w.apply(Command::UnlockAll));
    let b = w.bounds();
    let y0 = (b[1] + b[3]) / 2.0;
    let wet = |w: &World, x: i32| w.land.in_river((x as f32, y0));
    let near = (b[0] as i32 + 900..b[2] as i32)
        .find(|&x| wet(&w, x))
        .expect("a river");
    let far = (near..).find(|&x| !wet(&w, x)).expect("a far bank");
    let mut road = |ax: f32, ay: f32, bx: f32, by: f32, class| {
        w.apply(Command::BuildRoad {
            ax,
            ay,
            bx,
            by,
            class,
        })
    };
    // Streets start clear of the bank, and whatever still meets the water is left out.
    let sides = [(near as f32 - 60.0, -120.0), (far as f32 + 60.0, 120.0)];
    for (x0, dx) in sides {
        for r in -3..=3 {
            let y = y0 + 120.0 * r as f32;
            for c in 0..6 {
                let x = x0 + dx * c as f32;
                road(x, y, x + dx, y, RoadClass::Street);
            }
        }
        for c in 0..=6 {
            let x = x0 + dx * c as f32;
            for r in -3..3 {
                let y = y0 + 120.0 * r as f32;
                road(x, y, x, y + 120.0, RoadClass::Street);
            }
        }
    }
    assert!(road(sides[0].0, y0, sides[1].0, y0, RoadClass::Main));
    let zones = [
        [
            Zone::ResidentialHigh,
            Zone::Mixed,
            Zone::Townhouse,
            Zone::ResidentialHigh,
        ],
        [
            Zone::CommercialLow,
            Zone::Office,
            Zone::Office,
            Zone::IndustrialLow,
        ],
    ];
    for ((x0, dx), kinds) in sides.into_iter().zip(zones) {
        for r in -3..3 {
            for c in 0..6 {
                let (x, y) = (x0 + dx * (c as f32 + 0.5), y0 + 120.0 * r as f32 + 60.0);
                let zone = kinds[c % 4];
                w.apply(Command::FillBlock { x, y, zone });
            }
        }
    }
    w
}

/// A public space of each kind here and there, in place of what stood.
fn add_parks(w: &mut World) {
    for (k, (x, y)) in [
        (620, 490),
        (500, 250),
        (980, 370),
        (860, 610),
        (260, 370),
        (740, 130),
    ]
    .into_iter()
    .enumerate()
    {
        let kind = ParkKind::ALL[[2, 1, 2, 0, 3, 1][k]];
        // The first free spot along the street.
        let placed = (0..12).any(|k| {
            let (x, y) = ((x + k * 10) as f32, y as f32);
            w.apply(Command::PlacePark { kind, x, y })
        });
        assert!(placed, "{x} {y}");
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let value = |name: &str| {
        let at = args.iter().position(|a| a == name)?;
        args.get(at + 1).cloned()
    };
    let number = |name: &str, or: u32| value(name).map_or(or, |v| v.parse().expect(name));
    let mut w = match value("--city") {
        Some(path) => World::load(&std::fs::read(path).expect("readable")).expect("a city"),
        None if args.iter().any(|a| a == "--river") => river_town(u64::from(number("--seed", 1))),
        None => town(
            u64::from(number("--seed", 1)),
            number("--rows", 8) as usize,
            args.iter().any(|a| a == "--loop"),
            args.iter().any(|a| a == "--apart"),
        ),
    };
    if args.iter().any(|a| a == "--parks") {
        add_parks(&mut w);
    }
    if args.iter().any(|a| a == "--crosswalks") {
        for y in [480.0, 720.0] {
            for i in 2..=9 {
                let x = 120.0 * i as f32 + 40.0;
                assert!(w.apply(Command::PlaceCrosswalk { x, y }), "{x} {y}");
            }
        }
    }
    if args.iter().any(|a| a == "--main") {
        // Every other street becomes a main road; those too close to a building stay.
        let mids = |n: u32| (0..n).map(|k| k as f32 * 120.0 + 60.0);
        let class = RoadClass::Main;
        for line in (0..=8).step_by(2).map(|k| k as f32 * 120.0) {
            for x in mids(12) {
                w.apply(Command::SetRoadClass { x, y: line, class });
            }
        }
        for line in (0..=12).step_by(2).map(|k| k as f32 * 120.0) {
            for y in mids(8) {
                w.apply(Command::SetRoadClass { x: line, y, class });
            }
        }
    }
    let clock = |w: &World| clock_at(w.tick_count(), w.cfg.dt);
    let day = number("--day", clock(&w).day.max(3) + 1);
    let hour = number("--hour", 5);
    let before = |w: &World| {
        let t = clock(w);
        t.day < day || t.day == day && t.second_of_day < hour * 3600
    };
    while before(&w) {
        w.tick();
    }
    if let Some(path) = value("--save") {
        std::fs::write(path, w.save().expect("saves")).expect("written");
        return;
    }

    let started = Instant::now();
    let start = w.stats();
    let (mut starts, mut ways) = ([[0u32; 6]; 24], [[0u32; 4]; 24]);
    let mut under_way = [[0u64; 4]; 24];
    // Trips and time under way by car, per reason.
    let (mut drives, mut driving) = ([0u32; 6], [0u64; 6]);
    let (mut at_work, mut at_school, mut out) = ([0u64; 24], [0u64; 24], [0u64; 24]);
    let mut in_parks = [0u64; 24];
    let mut samples = [0u64; 24];
    let mut taxed = [0i64; 2];
    let mut mood = [start.happiness; 24];
    let mut bound = vec![None; w.citizens.active.len()];
    let mut set_out = bound.iter().map(|_| false).collect::<Vec<bool>>();
    for tick in 0..48_000 {
        w.tick();
        let h = clock(&w).second_of_day as usize / 3600;
        let sample = tick % 40 == 0;
        samples[h] += u64::from(sample);
        if sample {
            let s = w.stats();
            mood[h] = s.happiness;
            taxed[0] += s.money.home_tax_cents;
            taxed[1] += s.money.job_tax_cents;
        }
        let c = &w.citizens;
        bound.resize(c.active.len(), None);
        set_out.resize(c.active.len(), false);
        for i in 0..c.active.len() {
            if bound[i] != c.destination[i] {
                bound[i] = c.destination[i];
                set_out[i] = false;
                if bound[i].is_some() {
                    starts[h][c.activity[i] as usize] += 1;
                }
            }
            if bound[i].is_none() {
                if sample && c.active[i] {
                    at_work[h] += u64::from(c.activity[i] == Activity::Work);
                    at_school[h] += u64::from(c.activity[i] == Activity::School);
                    let zone = w.buildings.zone[c.location[i] as usize];
                    in_parks[h] += u64::from(zone == Zone::PublicSpace);
                    out[h] += u64::from(matches!(c.activity[i], Activity::Shop | Activity::Break));
                }
                continue;
            }
            let Some(a) = c.agent[i] else { continue };
            let how = match w.agents.state[a as usize] {
                AgentState::Driving | AgentState::Entering => 3,
                AgentState::AtStop | AgentState::Riding => 2,
                AgentState::Walking if w.bus_trip(i as u32).is_some() => 2,
                AgentState::Walking if c.bike_out[i] => 1,
                AgentState::Walking => 0,
                _ => continue,
            };
            if !std::mem::replace(&mut set_out[i], true) {
                ways[h][how] += 1;
                drives[c.activity[i] as usize] += u32::from(how == 3);
            }
            under_way[h][how] += u64::from(sample);
            driving[c.activity[i] as usize] += u64::from(sample && how == 3);
        }
    }
    let s = w.stats();
    println!(
        "day {day}: {} people, {} children, {} adults without a job",
        s.population, s.children, s.unemployed
    );
    println!("hour | started: {WHY:?} | {HOW:?} | under way: all, {HOW:?} | at work, school, out");
    let clock_hours: Vec<usize> = (5..29).map(|h| h % 24).collect();
    for h in clock_hours {
        let n = samples[h].max(1);
        let going = under_way[h].map(|v| v / n);
        println!(
            "{h:02} | {} {:?} | {:?} | {} {going:?} | {} {} {}",
            starts[h].iter().sum::<u32>(),
            starts[h],
            ways[h],
            going.iter().sum::<u64>(),
            at_work[h] / n,
            at_school[h] / n,
            out[h] / n,
        );
        let m = mood[h];
        println!("     mood {}, complaints {:?}", m.average, m.complaints);
    }
    let hours = driving.map(|v| v / samples[12].max(1));
    let there: Vec<u64> = (0..24).map(|h| in_parks[h] / samples[h].max(1)).collect();
    println!("in public spaces, 00 to 23: {there:?}");
    println!("by car, {WHY:?}: trips {drives:?}, hours {hours:?}");
    let days: [usize; 3] = [3, 4, 6].map(|k| (0..24).map(|h| mood[h].complaints[k] as usize).sum());
    let moods: u32 = mood.iter().map(|m| u32::from(m.average)).sum();
    println!(
        "over the day: mood {:.1}, dirty air, noise, long commute {:?}",
        f64::from(moods) / 24.0,
        days.map(|n| n / 24)
    );
    let taxed = taxed.map(|v| v / 100 / samples.iter().sum::<u64>() as i64);
    println!(
        "taxes an hour, over the day: homes {}, jobs {}",
        taxed[0], taxed[1]
    );
    let commutes: Vec<u16> = {
        let c = &w.citizens;
        let mut v: Vec<u16> = (0..c.active.len())
            .filter(|&i| c.active[i] && c.job[i].is_some() && c.commute[i] > 0)
            .map(|i| c.commute[i])
            .collect();
        v.sort_unstable();
        v
    };
    let at = |p: usize| commutes.get(commutes.len() * p / 100).copied();
    println!(
        "commute minutes: median {:?}, 90th {:?}; mood {:?}; money {:?}",
        at(50),
        at(90),
        s.happiness,
        s.money
    );
    println!(
        "trips done {}, given up stuck {}, no way {}; {:.3} ms a tick",
        s.trips_completed - start.trips_completed,
        s.despawned_stuck - start.despawned_stuck,
        s.paths_failed - start.paths_failed,
        started.elapsed().as_secs_f64() * 1000.0 / 48_000.0
    );
}
