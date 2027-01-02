//! Money (ADR 0036): the city's balance, what roads and utilities cost to build and keep, the
//! taxes adults and filled jobs pay (ADR 0060; see `taxes`), and a flat grant every city receives. Power plants,
//! pumps and towers cost money since ADR 0052, power lines since ADR 0073.
//!
//! Amounts are whole dollars in `i64`. Rates are per clock hour and settle every clock minute;
//! the fraction of a dollar left over carries to the next minute, so nothing is lost to
//! rounding. Building a road the city cannot afford is refused. Upkeep keeps charging when
//! the balance is negative; debt only stops edits that cost money.

use serde::{Deserialize, Serialize};

use super::{Command, World};
use crate::clock::clock_seconds;
use crate::era::Era;
use crate::geometry::{Shape, dist};
use crate::land::{self, Land};
use crate::power::{PlantKind, Power};
use crate::road::{RoadClass, RoadNetwork};
use crate::snap::Plan;
use crate::water::{Water, WaterKind};

/// What a fresh city starts with.
pub const START_FUNDS: i64 = 150_000;
/// Grant every city receives per clock hour, whatever its size. It pays for the
/// first roads before taxes can, and covers the upkeep of about 20 km of street.
pub const GRANT: i64 = 2_000;

/// What a village pays for its roads, as a share of the town's rates: unpaved tracks cost half
/// to build and to keep. The town's arrival raises upkeep to the town rate (ADR 0059).
const VILLAGE_ROAD_SHARE: f64 = 0.5;

/// The share of the town's road rates paid in `era`.
fn era_share(era: Era) -> f64 {
    match era {
        Era::Village => VILLAGE_ROAD_SHARE,
        Era::Town => 1.0,
    }
}

/// Dollars per metre of new road in `era`.
fn build_rate(class: RoadClass, era: Era) -> f64 {
    era_share(era)
        * match class {
            RoadClass::Street => 10.0,
            RoadClass::Main => 25.0,
            RoadClass::Alley => 5.0,
            RoadClass::TreeLined => 16.0,
            RoadClass::OneWay | RoadClass::OneWayBack => 12.0,
            RoadClass::Pedestrian => 15.0,
            RoadClass::BikeLanes => 14.0,
            RoadClass::BusLanes => 30.0,
            // Nobody in town pays for it (ADR 0104).
            RoadClass::Outside => 0.0,
            RoadClass::Custom(d) => d.price(),
        }
}

/// Dollars per metre of road per clock hour in `era`.
fn upkeep_rate(class: RoadClass, era: Era) -> f64 {
    era_share(era)
        * match class {
            RoadClass::Street => 0.10,
            RoadClass::Main => 0.25,
            RoadClass::Alley => 0.05,
            RoadClass::TreeLined => 0.16,
            RoadClass::OneWay | RoadClass::OneWayBack => 0.12,
            RoadClass::Pedestrian => 0.15,
            RoadClass::BikeLanes => 0.14,
            RoadClass::BusLanes => 0.30,
            RoadClass::Outside => 0.0,
            RoadClass::Custom(d) => d.price() / 100.0,
        }
}

/// What a power plant costs to build, and its upkeep per clock hour (ADR 0052).
pub fn plant_price(kind: PlantKind) -> (i64, i64) {
    match kind {
        PlantKind::Coal => (20_000, 120),
        PlantKind::Solar => (4_000, 5),
        PlantKind::Wind => (4_000, 20),
        PlantKind::Gas => (6_000, 10),
        PlantKind::Geothermal => (22_000, 20),
        PlantKind::Nuclear => (100_000, 160),
        PlantKind::Battery => (3_000, 5),
    }
}

/// Dollars per metre of power line to build, and per clock hour to keep: just under a village's
/// street, which carries power too, in either era (ADR 0073).
pub const LINE_RATES: (f64, f64) = (4.0, 0.04);

/// What a power line of `metres` costs to build.
pub(super) fn line_cost(metres: f32) -> i64 {
    (f64::from(metres) * LINE_RATES.0).round() as i64
}

/// Upkeep per clock hour of every standing power line.
pub(super) fn line_upkeep(power: &Power) -> i64 {
    let ends = power.active_lines().map(|l| power.line(l));
    let metres: f64 = ends.map(|(a, b)| f64::from(dist(a, b))).sum();
    (metres * LINE_RATES.1).round() as i64
}

/// What a pump or water tower costs to build, and its upkeep per clock hour (ADR 0052).
pub fn water_price(kind: WaterKind) -> (i64, i64) {
    match kind {
        WaterKind::Pump => (6_000, 40),
        WaterKind::Tower => (4_000, 20),
    }
}

/// Build cost and upkeep per clock hour of each placeable the build menu sells, in this
/// order: pump, water tower, fire station, primary school, high school, bus stop, then every
/// plant by `PlantKind`. Lines are priced by the metre (`LINE_RATES`). A school's upkeep is for the seat blocks it opens with.
pub fn price_list() -> Vec<(i64, i64)> {
    use super::fire::{STATION_COST, TRUCK_UPKEEP, TRUCKS_PER_STATION};
    use super::school::{START_BLOCKS, SchoolKind};
    use super::transit::{BUS_UPKEEP, START_BUSES, STOP_COST};
    let school = |k: SchoolKind| (k.cost(), i64::from(START_BLOCKS) * k.block_upkeep());
    let mut out = vec![
        water_price(WaterKind::Pump),
        water_price(WaterKind::Tower),
        (STATION_COST, i64::from(TRUCKS_PER_STATION) * TRUCK_UPKEEP),
        school(SchoolKind::Primary),
        school(SchoolKind::High),
        (STOP_COST, i64::from(START_BUSES) * BUS_UPKEEP),
        (super::rail::RAIL_STATION_COST, super::rail::STATION_UPKEEP),
    ];
    out.extend(PlantKind::ALL.map(plant_price));
    out
}

/// Upkeep per clock hour of every standing plant, power line, pump and tower.
fn utility_upkeep(power: &Power, water: &Water) -> i64 {
    let plants: i64 = power
        .active_plants()
        .map(|p| plant_price(power.plant_kind[p as usize]).1)
        .sum();
    let pieces: i64 = water
        .active_pieces()
        .map(|p| water_price(water.kind[p as usize]).1)
        .sum();
    plants + line_upkeep(power) + pieces
}

/// The city's money as the HUD shows it. Rates are dollars per clock hour.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Money {
    pub balance: i64,
    /// Home and job taxes together, to the nearest dollar.
    pub taxes: i64,
    /// What adults pay for where they live. Derived like all taxes, so not in the save. In
    /// cents, as are job taxes: that is what settles.
    #[serde(skip)]
    pub home_tax_cents: i64,
    /// What filled jobs pay.
    #[serde(skip)]
    pub job_tax_cents: i64,
    /// Bus fares, from yesterday's riders. An estimate for the panel: each is paid when someone gets
    /// on, so none of it settles with the rates.
    #[serde(skip)]
    pub fares: i64,
    pub grant: i64,
    /// Upkeep of roads, fire stations, schools and buses.
    pub upkeep: i64,
    /// What running the town costs, by its population (ADR 0122). Derived, so not in the save.
    #[serde(skip)]
    pub running: i64,
    /// Upkeep of plants, power lines, pumps and towers, and the fuel gas plants burn now (ADR 0073).
    pub utilities: i64,
}

/// Cent-minutes in a dollar an hour.
pub(super) const CARRY: i64 = 60 * 100;

#[derive(Serialize, Deserialize)]
pub(super) struct Treasury {
    pub(super) balance: i64,
    /// Cent-minutes not yet settled as a whole dollar, `0..CARRY`.
    pub(super) carry: i64,
    /// Road and fire station upkeep per clock hour; derived from them, refreshed whenever
    /// they change.
    #[serde(skip)]
    pub(super) upkeep: i64,
    /// Utility upkeep per clock hour; derived like `upkeep` from plants, lines, pumps and towers.
    #[serde(skip)]
    pub(super) utilities: i64,
}

impl Default for Treasury {
    fn default() -> Self {
        Self {
            balance: START_FUNDS,
            carry: 0,
            upkeep: 0,
            utilities: 0,
        }
    }
}

/// Upkeep per clock hour of every active road in `era`.
pub(super) fn road_upkeep(roads: &RoadNetwork, land: &Land, era: Era) -> i64 {
    let total: f64 = roads
        .active_roads()
        .map(|r| {
            let class = roads.road_class(r);
            if class == RoadClass::Outside {
                return 0.0;
            }
            f64::from(roads.lane_len[2 * r as usize]) * upkeep_rate(class, era)
                + land.bridge_m(roads.shape(r)) * land::upkeep_rate(class)
        })
        .sum();
    total.round() as i64
}

fn shape_len(shape: Shape) -> f32 {
    match shape.control {
        Some(_) => shape.lengths().last().copied().unwrap_or(0.0),
        None => dist(shape.a, shape.b),
    }
}

/// What building `plan` as `class` costs: the length of its new legs, plus the difference in
/// build rate along followed roads it moves to a dearer class (ADR 0048). Other followed
/// roads, and moves to a cheaper class, cost nothing. Rates are `era`'s. Each metre over the
/// river also pays the bridge rate, the same in every era (ADR 0074). New legs along old lanes, field
/// edges and crossings cost less (ADR 0113).
pub(super) fn plan_cost(
    roads: &RoadNetwork,
    land: &Land,
    plan: &Plan,
    class: RoadClass,
    era: Era,
) -> i64 {
    let new: f64 = plan
        .new_legs(roads)
        .map(|(leg, _)| {
            let old = land.past.saving(land, leg);
            let metres = f64::from(shape_len(leg)) + land.slope_m(leg);
            metres * (1.0 - old.share) * build_rate(class, era)
                + (land.bridge_m(leg) - old.bridge_m) * land::build_rate(class)
        })
        .sum();
    let upgrades: f64 = plan
        .reclass
        .iter()
        .map(|&(r, class)| {
            let extra = build_rate(class, era) - build_rate(roads.road_class(r), era);
            let bridge = land::build_rate(class) - land::build_rate(roads.road_class(r));
            let metres = f64::from(roads.lane_len[2 * r as usize]) + land.slope_m(roads.shape(r));
            metres * extra.max(0.0) + land.bridge_m(roads.shape(r)) * bridge.max(0.0)
        })
        .sum();
    (new + upgrades).round() as i64
}

/// What `plan_cost` charges less for than it would on untouched land (ADR 0113).
pub(super) fn plan_saving(
    roads: &RoadNetwork,
    land: &Land,
    plan: &Plan,
    class: RoadClass,
    era: Era,
) -> i64 {
    let saved: f64 = plan
        .new_legs(roads)
        .map(|(leg, _)| {
            let old = land.past.saving(land, leg);
            let metres = f64::from(shape_len(leg)) + land.slope_m(leg);
            metres * old.share * build_rate(class, era) + old.bridge_m * land::build_rate(class)
        })
        .sum();
    saved.round() as i64
}

impl World {
    pub fn money(&self) -> Money {
        let (home_tax_cents, job_tax_cents) = self.tax_totals();
        Money {
            balance: self.treasury.balance,
            taxes: (home_tax_cents + job_tax_cents + 50) / 100,
            home_tax_cents,
            job_tax_cents,
            fares: self.fares(),
            grant: GRANT,
            upkeep: self.treasury.upkeep,
            running: self.running_cost(),
            utilities: self.treasury.utilities + (self.fuel_cents() + 50) / 100,
        }
    }

    /// Adds `dollars` to the balance outside the economy, for benchmarks that draw large
    /// layouts through `Command`s. Not a `Command`, so players, saves and replays cannot reach
    /// it.
    #[doc(hidden)]
    pub fn add_funds_for_bench(&mut self, dollars: i64) {
        self.treasury.balance = self.treasury.balance.saturating_add(dollars);
    }

    /// Whether the city can pay `cost` now. Free edits, such as moving a road to a cheaper
    /// class (ADR 0048), are always affordable; a city in debt can afford nothing else.
    pub fn can_afford(&self, cost: i64) -> bool {
        cost <= 0 || cost <= self.treasury.balance
    }

    /// Starts a placement preview: `ok` (it fits and the city can pay `cost`, so a click would
    /// place it), then `affordable`, each 1 or 0.
    pub(in crate::world) fn push_placement(&self, fits: bool, cost: i64, out: &mut Vec<f32>) {
        let affordable = self.can_afford(cost);
        out.extend([fits && affordable, affordable].map(|b| f32::from(u8::from(b))));
    }

    /// What building the road through guided raw `[x, y, snap]` points (ADR 0038) would cost,
    /// or None if it would be refused for its shape or era (ADR 0059) or the points are not a
    /// road.
    pub fn draft_cost(&self, raw: &[f32], class: RoadClass) -> Option<i64> {
        if !self.allows_road(class) {
            return None;
        }
        match self.draft_command(raw, class)? {
            Command::BuildRoad { ax, ay, bx, by, .. } => self.road_cost(ax, ay, bx, by, class),
            Command::BuildCurve {
                ax,
                ay,
                cx,
                cy,
                bx,
                by,
                ..
            } => self.curve_cost(ax, ay, cx, cy, bx, by, class),
            _ => None,
        }
    }

    /// What the road through guided raw points saves by running along old lanes, field edges and
    /// crossings (ADR 0113); 0 if it would be refused.
    pub fn draft_saving(&self, raw: &[f32], class: RoadClass) -> i64 {
        let shape = match self.draft(raw).points[..] {
            [a, b] => Shape {
                a,
                b,
                control: None,
            },
            [a, c, b] => Shape {
                a,
                b,
                control: Some(c),
            },
            _ => return 0,
        };
        if self.land.past.is_empty() || !self.allows_road(class) {
            return 0;
        }
        self.plan_road(shape, class).map_or(0, |p| {
            plan_saving(&self.roads, &self.land, &p, class, self.era)
        })
    }

    /// What `BuildRoad` with these arguments would cost, or None if it would be refused for
    /// its shape. Changes nothing.
    pub fn road_cost(&self, ax: f32, ay: f32, bx: f32, by: f32, class: RoadClass) -> Option<i64> {
        self.shape_cost(
            Shape {
                a: (ax, ay),
                b: (bx, by),
                control: None,
            },
            class,
        )
    }

    /// What `BuildCurve` with these arguments would cost; see `road_cost`.
    #[allow(clippy::too_many_arguments)] // Mirrors the coordinate-only WASM command boundary.
    pub fn curve_cost(
        &self,
        ax: f32,
        ay: f32,
        cx: f32,
        cy: f32,
        bx: f32,
        by: f32,
        class: RoadClass,
    ) -> Option<i64> {
        self.shape_cost(
            Shape {
                a: (ax, ay),
                b: (bx, by),
                control: Some((cx, cy)),
            },
            class,
        )
    }

    /// What `SetRoadClass` at this point would cost (ADR 0050), or None if it would change
    /// nothing. Changes nothing.
    pub fn class_cost(&self, x: f32, y: f32, class: RoadClass) -> Option<i64> {
        self.class_plan(x, y, class)
            .map(|p| plan_cost(&self.roads, &self.land, &p, class, self.era))
    }

    fn shape_cost(&self, shape: Shape, class: RoadClass) -> Option<i64> {
        self.plan_road(shape, class)
            .ok()
            .map(|p| plan_cost(&self.roads, &self.land, &p, class, self.era))
    }

    pub(super) fn refresh_upkeep(&mut self) {
        self.treasury.upkeep = road_upkeep(&self.roads, &self.land, self.era)
            + self.fire_upkeep()
            + self.school_upkeep()
            + self.parks.upkeep()
            + self.parking.upkeep()
            + self.crosswalks.upkeep()
            + self.bus_upkeep()
            + self.rail_upkeep();
        self.treasury.utilities = utility_upkeep(&self.power, &self.water);
    }

    /// Credits parking fee cents directly into the treasury carry (ADR 0097).
    pub(in crate::world) fn credit_cents(&mut self, cents: i64) {
        let owed = cents * 60 + self.treasury.carry;
        self.treasury.balance += owed.div_euclid(CARRY);
        self.treasury.carry = owed.rem_euclid(CARRY);
    }

    /// Pays taxes, the grant and upkeep for the clock minutes the last tick finished.
    pub(super) fn settle_money(&mut self) {
        let tick = self.totals.tick;
        let minute = |t: u64| clock_seconds(t, self.cfg.dt) / 60;
        let minutes = (minute(tick) - minute(tick.saturating_sub(1))) as i64;
        if minutes == 0 {
            return;
        }
        let m = self.money();
        let fuel = self.fuel_cents();
        let t = &mut self.treasury;
        let taxes = m.home_tax_cents + m.job_tax_cents;
        let rate = taxes + (m.grant - m.upkeep - m.running - t.utilities) * 100 - fuel;
        let owed = rate * minutes + t.carry;
        t.balance += owed.div_euclid(CARRY);
        t.carry = owed.rem_euclid(CARRY);
    }
}
