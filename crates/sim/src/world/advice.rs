//! What the city lacks most and where (ADR 0061): the problem signs. Read-only: computed on
//! request from what stands and who lives where, never saved, hashed or fed back into growth.

use std::collections::BTreeMap;

use super::World;
use super::fire::FIRE_THRESHOLD;
use super::school::SchoolKind;
use super::walking::STROLL;
use crate::building::BuildingId;
use crate::pollution::POLLUTION_CELL;

/// Floats per sign in `write_advice`.
pub const ADVICE_STRIDE: usize = 5;
/// People are counted together over squares this wide, to point at the worst spot.
const SPOT_M: f32 = 8.0 * POLLUTION_CELL;
/// Fewer affected people (children for schools) than this are not worth a sign.
const MIN_PEOPLE: u32 = 50;
const MIN_CHILDREN: u32 = 15;
/// People without a shop to walk to must also be at least this percent of the city.
const MIN_SHOPLESS_PERCENT: u32 = 15;
/// Unemployment worth a sign: this percent of adults and this many of them.
const MIN_JOBLESS_PERCENT: u32 = 20;
const MIN_JOBLESS: u32 = 15;
/// Fire cover is worth a sign from this percent of the population where fires start.
const FIRE_SOON_PERCENT: u32 = 80;
/// Clock minutes lost in a day on one road before a wider sidewalk there is worth a sign.
const MIN_CROWDED: u32 = 3_000;

/// What to do about it. The frontend reads these as codes; append only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Need {
    /// Standing buildings without power.
    Power = 0,
    /// Lots that would build with more power.
    PowerToGrow = 1,
    /// Dense buildings without water.
    Water = 2,
    /// Dense lots that would build with more water.
    WaterToGrow = 3,
    /// People no fire station reaches, once fires start or soon will.
    FireStation = 4,
    /// Children without a seat, by the school their age needs.
    PrimarySchool = 5,
    HighSchool = 6,
    /// People with no shop to walk to.
    Shops = 7,
    /// Adults without a job.
    Jobs = 8,
    /// Buildings no car can get to and back from, for one-way streets.
    CarAccess = 9,
    /// `Power` and `PowerToGrow` where solar and wind give enough, and batteries to carry it
    /// through the night are what is missing (ADR 0073).
    Batteries = 10,
    BatteriesToGrow = 11,
    /// The same where nothing is missing: batteries that stand only have to charge.
    Charging = 12,
    ChargingToGrow = 13,
    /// Clock minutes people lose in a day on the most crowded road's sidewalks (ADR 0096).
    Sidewalk = 14,
    /// Homes standing empty because no road joins them to the one from outside (ADR 0104).
    RoadOutside = 15,
    /// Shops without goods, and industry nobody fetches its goods from (ADR 0106).
    Goods = 16,
}

/// One sign: how many are affected in the city, how many of them around `at`, and where the
/// most of them are together. Lots and jobs have no place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Advice {
    pub need: Need,
    pub count: u32,
    pub here: u32,
    pub at: Option<(f32, f32)>,
}

/// Affected people or buildings gathered by square.
#[derive(Default)]
struct Spots {
    total: u32,
    squares: BTreeMap<(i32, i32), (u32, f32, f32)>,
}

impl Spots {
    fn add(&mut self, at: (f32, f32), n: u32) {
        if n == 0 {
            return;
        }
        self.total += n;
        let key = (
            (at.0 / SPOT_M).floor() as i32,
            (at.1 / SPOT_M).floor() as i32,
        );
        let s = self.squares.entry(key).or_default();
        let weight = n as f32;
        *s = (s.0 + n, s.1 + at.0 * weight, s.2 + at.1 * weight);
    }

    /// The sign for `need` if at least `min` are affected, at the fullest square's middle;
    /// ties keep the first square.
    fn sign(self, need: Need, min: u32, out: &mut Vec<Advice>) {
        if self.total < min.max(1) {
            return;
        }
        let mut best = (0, 0.0, 0.0);
        for &s in self.squares.values() {
            if s.0 > best.0 {
                best = s;
            }
        }
        out.push(Advice {
            need,
            count: self.total,
            here: best.0,
            at: Some((best.1 / best.0 as f32, best.2 / best.0 as f32)),
        });
    }
}

impl World {
    /// What the city lacks, most pressing first.
    pub fn advice(&self) -> Vec<Advice> {
        let mut out = Vec::new();
        let nowhere = |need, count| Advice {
            need,
            count,
            here: 0,
            at: None,
        };
        let (mut dark, mut dry) = (Spots::default(), Spots::default());
        let mut goods = Spots::default();
        for b in self.buildings.active_buildings() {
            goods.add(self.building_centre(b), u32::from(self.goods_short(b)));
            dark.add(
                self.building_centre(b),
                u32::from(!self.building_powered(b)),
            );
            dry.add(
                self.building_centre(b),
                u32::from(!self.building_watered(b)),
            );
        }
        let supply = self.power_stats();
        let (power, water) = (supply.waiting, self.water_stats().waiting);
        let (lit, grow) = if supply.batteries_charging {
            (Need::Charging, Need::ChargingToGrow)
        } else if supply.batteries_short {
            (Need::Batteries, Need::BatteriesToGrow)
        } else {
            (Need::Power, Need::PowerToGrow)
        };
        let any_dark = dark.total > 0;
        let any_dry = dry.total > 0;
        let mut stranded = Spots::default();
        for b in self.cut_off_buildings(&self.roads.cut_off()) {
            stranded.add(self.building_centre(b), 1);
        }
        let mut unlinked = Spots::default();
        for b in self.homes_without_way_in() {
            unlinked.add(self.building_centre(b), 1);
        }
        unlinked.sign(Need::RoadOutside, 1, &mut out);
        stranded.sign(Need::CarAccess, 1, &mut out);
        dark.sign(lit, 1, &mut out);
        dry.sign(Need::Water, 1, &mut out);
        goods.sign(Need::Goods, 1, &mut out);
        // Lots that only wait for batteries to charge ask for nothing, so they go last.
        let wait = grow == Need::ChargingToGrow;
        if !any_dark && power > 0 && !wait {
            out.push(nowhere(grow, power));
        }
        if !any_dry && water > 0 {
            out.push(nowhere(Need::WaterToGrow, water));
        }
        self.home_signs(&mut out);
        let adults = self.residents.population - self.residents.children;
        let jobless = adults - self.residents.employed;
        if jobless >= MIN_JOBLESS && jobless * 100 >= adults * MIN_JOBLESS_PERCENT {
            out.push(nowhere(Need::Jobs, jobless));
        }
        self.sidewalk_sign(&mut out);
        if !any_dark && power > 0 && wait {
            out.push(nowhere(grow, power));
        }
        out
    }

    /// The road where people lose the most time to each other.
    fn sidewalk_sign(&self, out: &mut Vec<Advice>) {
        let worst = self.crowded_roads().max_by_key(|&(lost, _)| lost);
        if let Some((lost, at)) = worst.filter(|w| w.0 >= MIN_CROWDED) {
            out.push(Advice {
                need: Need::Sidewalk,
                count: lost,
                here: lost,
                at: Some(at),
            });
        }
    }

    /// Match trips on foot, not the radius of a shop's land-value bonus. Group shops by
    /// connected streets and sort west to east so a short walk only tests nearby fronts.
    fn can_walk_to_shop(&self) -> impl Fn(BuildingId, f32) -> bool + '_ {
        let components = self.roads.walk_components();
        let group = move |b| self.building_node(b).map(|n| components[n as usize]);
        let mut shops = BTreeMap::<_, Vec<_>>::new();
        for b in self.buildings.active_buildings() {
            if self.buildings.zone[b as usize].is_shop()
                && !self.building_closing(b)
                && let Some(g) = group(b)
            {
                shops
                    .entry(g)
                    .or_default()
                    .push((self.building_front(b).0, b));
            }
        }
        for row in shops.values_mut() {
            row.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        }
        move |home, limit| {
            let Some(row) = group(home).and_then(|g| shops.get(&g)) else {
                return false;
            };
            let x = self.building_front(home).0;
            let reach = limit * STROLL;
            let start = row.partition_point(|&(sx, _)| sx - x < -reach);
            row[start..]
                .iter()
                .take_while(|&&(sx, _)| sx - x <= reach)
                .any(|&(_, shop)| self.walkable(home, shop, limit))
        }
    }

    /// The signs about where people live: fire cover, schools and shops.
    fn home_signs(&self, out: &mut Vec<Advice>) {
        let population = self.residents.population;
        let fires = self.fire.enabled && population * 100 >= FIRE_THRESHOLD * FIRE_SOON_PERCENT;
        let can_shop = self.can_walk_to_shop();
        let mut uncovered = Spots::default();
        let mut unschooled = [Spots::default(), Spots::default()];
        let mut shopless = Spots::default();
        for hh in 0..self.households.active.len() {
            if !self.households.active[hh] {
                continue;
            }
            let members = &self.households.members[hh];
            let b: BuildingId = self.homes.building[self.households.home[hh] as usize];
            let at = self.building_centre(b);
            let people = members.len() as u32;
            if fires && !self.building_covered(b) {
                uncovered.add(at, people);
            }
            let mut without_shop = 0;
            for &c in members {
                if !can_shop(b, self.citizens.walk_limit[c as usize]) {
                    without_shop += 1;
                }
                if self.citizens.child[c as usize] && self.schools.school_of(c).is_none() {
                    let stage = self.school_stage(c);
                    unschooled[usize::from(stage == SchoolKind::High)].add(at, 1);
                }
            }
            shopless.add(at, without_shop);
        }
        uncovered.sign(Need::FireStation, MIN_PEOPLE, out);
        let [primary, high] = unschooled;
        primary.sign(Need::PrimarySchool, MIN_CHILDREN, out);
        high.sign(Need::HighSchool, MIN_CHILDREN, out);
        let enough = MIN_PEOPLE.max(population * MIN_SHOPLESS_PERCENT / 100);
        shopless.sign(Need::Shops, enough, out);
    }

    /// `[need, count, here, x, y]` per sign of `advice`, `x` and `y` NaN without a place.
    pub fn write_advice(&self, out: &mut Vec<f32>) {
        out.clear();
        for a in self.advice() {
            let (x, y) = a.at.unwrap_or((f32::NAN, f32::NAN));
            out.extend([f32::from(a.need as u8), a.count as f32, a.here as f32, x, y]);
        }
    }
}

#[cfg(test)]
mod tests;
