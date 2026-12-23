//! What a set of plants costs a town that needs the same power every hour of the day.

use sim::power::PlantKind::{self, Battery, Coal, Gas, Solar, Wind};
use sim::power::flow::{Pool, STEPS_PER_HOUR, steady_use};
use sim::world::{LINE_RATES, plant_price};

/// Where the plants stand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// Open land beyond the reach of dirt, joined by 500 m of power line.
    Edge,
    /// The same, joined by 2 km.
    Far,
    /// Among homes.
    Homes,
}

/// Taxes a built-up square metre brings, dollars per 1,000 m² per clock hour: the saved town
/// `tests/save/v19-plants.city` brings about $3,800 on its 288,000 m².
const LAND: f64 = 13.0;

/// Taxes lost each clock hour to the plant's dirt next to homes, dollars, as measured in the
/// same saved town over two clock days.
fn harm(kind: PlantKind) -> i64 {
    match kind {
        Coal => 196,
        Gas => 61,
        _ => 0,
    }
}

#[derive(Clone, Debug)]
pub struct Fleet {
    pub plants: Vec<(PlantKind, u32)>,
    /// Dollars to build, and altogether over the days asked about.
    pub build: i64,
    pub total: i64,
    pub land: f64,
}

impl Fleet {
    pub fn describe(&self, demand: u32, days: u32) -> String {
        let names: Vec<String> = (self.plants.iter().filter(|p| p.1 > 0))
            .map(|(k, n)| format!("{n} {k:?}"))
            .collect();
        let used = f64::from(demand) * f64::from(days * 24) / 1000.0;
        let each = self.total as f64 / used;
        format!(
            "{} ${each:.0} (${}k, {:.0})",
            names.join("+"),
            self.build / 1000,
            self.land
        )
    }
}

/// Days simulated to see whether the fleet lasts, and the towns' seeds (each has its wind).
const DAYS: u64 = 60;
const SEEDS: std::ops::Range<u64> = 1..9;

/// Mean gas burned for `demand`, or None when any step falls short. Batteries start full
/// at dawn.
fn burned(plants: &[(PlantKind, u32)], demand: u32) -> Option<f64> {
    let sum = |f: &dyn Fn(PlantKind) -> u32| plants.iter().map(|&(k, n)| f(k) * n).sum::<u32>();
    let (capacity, gas) = (
        sum(&PlantKind::capacity),
        sum(&|k| if k == Gas { k.peak() } else { 0 }),
    );
    // The sim must let a town grow to the demand.
    let each = |&(k, n): &(PlantKind, u32)| std::iter::repeat_n(k, n as usize);
    if steady_use(plants.iter().flat_map(each)).most < demand {
        return None;
    }
    let (mut fuel, mut steps) = (0u64, 0u64);
    for seed in SEEDS {
        let mut stored = capacity;
        let start = 6 * u64::from(STEPS_PER_HOUR);
        for step in start..start + DAYS * 24 * u64::from(STEPS_PER_HOUR) {
            let pool = Pool {
                run: sum(&|k| k.output(seed, step * 600)),
                stored,
                capacity,
                gas,
                least: sum(&|k| if k == Gas { 0 } else { k.least() }),
            };
            if pool.total() < demand {
                return None;
            }
            let flow = pool.meet(demand);
            stored = (stored - flow.from_batteries + flow.spare).min(capacity);
            fuel += u64::from(flow.from_gas);
            steps += 1;
        }
    }
    Some(fuel as f64 / steps as f64)
}

/// The fleet's cost over `days`, or None if it leaves anyone dark.
fn price(plants: &[(PlantKind, u32)], demand: u32, place: Place, days: u32) -> Option<Fleet> {
    let fuel = burned(plants, demand)?;
    let hours = i64::from(days) * 24;
    let (mut build, mut hourly, mut land) = (0, 0, 0.0);
    for &(k, n) in plants {
        let n = i64::from(n);
        build += n * plant_price(k).0;
        hourly += n * plant_price(k).1;
        land += n as f64 * f64::from(2.0 * k.half_size()).powi(2);
        if place == Place::Homes {
            hourly += n * harm(k);
        }
    }
    let metres = match place {
        Place::Edge => 500.0,
        Place::Far => 2_000.0,
        Place::Homes => 0.0,
    };
    let build = build + (LINE_RATES.0 * metres) as i64;
    let mut hourly = hourly as f64 + LINE_RATES.1 * metres + fuel * Gas.fuel_cents() as f64 / 100.0;
    if place == Place::Homes {
        hourly += land * LAND / 1000.0;
    }
    Some(Fleet {
        plants: plants.to_vec(),
        build,
        total: build + (hourly * hours as f64) as i64,
        land,
    })
}

/// The cheapest numbers of the plants in `way`, which uses each at least once.
pub fn cheapest(way: &[PlantKind], demand: u32, place: Place, days: u32) -> Option<Fleet> {
    // More than its average needs, for solar and wind; whole plants for the rest.
    let most = |k: PlantKind| match k {
        Solar | Battery => demand / 1_200 + 2,
        Wind => demand / 760 + 2,
        _ => demand.div_ceil(k.peak()),
    };
    let try_out = |plants: &[(PlantKind, u32)]| price(plants, demand, place, days);
    let fleets: Vec<Fleet> = match *way {
        [a] => (1..=most(a))
            .find_map(|n| try_out(&[(a, n)]))
            .into_iter()
            .collect(),
        [a, b] => (1..=most(a))
            .filter_map(|n| (1..=most(b)).find_map(|m| try_out(&[(a, n), (b, m)])))
            .collect(),
        _ => unreachable!("a way has one or two kinds"),
    };
    fleets.into_iter().min_by_key(|f| f.total)
}
