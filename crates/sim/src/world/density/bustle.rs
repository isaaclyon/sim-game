//! How busy each place is (ADR 0112): who passes by, whether streets meet there, and the bus stops and homes
//! close by. Shops look for busy places, so whoever shapes how a town moves shapes where its middle is.

use serde::{Deserialize, Serialize};

use super::access::Reach;
use super::pace::DAY_S;
use super::{ROUND_S, STEP_S, SURVEYS, World};
use crate::agents::AgentId;
use crate::building::Wait;
use crate::check::{Check, ensure};
use crate::lot::LotId;
use crate::road::{NodeId, RoadClass, RoadId};
use crate::zone::Zone;

/// What a score is made of. They add up to 1.
const PASSING: f32 = 0.45;
const CORNER: f32 = 0.20;
const STOP: f32 = 0.10;
const HOMES: f32 = 0.25;
/// Someone driving by counts as this much of someone on foot: few of them stop.
const WHEELS: f32 = 0.25;
/// On a corner, this much of the busiest other street counts too.
const ACROSS: f32 = 0.5;
/// People a day that make a street half as busy as one can be: these, and this share of the busiest street in
/// town. So every town has a middle and an edge, whatever its size.
const HALF_PASSING: f32 = 80.0;
const HALF_PEAK: f32 = 0.5;
/// The same for people who live close by, and how close: one this far off counts half, metres of street by
/// the time they take.
const HALF_HOMES: f32 = 150.0;
const NEARBY: Reach = Reach {
    half_ms: 12_000.0,
    far_ms: 40_000,
};
/// A lot is on a corner if it begins within this of where the streets meet, metres, and is not at all with as
/// much again in between.
const CORNER_M: f32 = 14.0;
/// Where three streets meet is worth this much of where more do.
const THREE_WAYS: f32 = 0.7;
/// A bus stop counts less with distance, up to this, metres.
const STOP_M: f32 = 120.0;
/// And the station, which more people come to (ADR 0118), up to this.
const STATION_M: f32 = 300.0;
/// Shops hold out for a busier place that is free: at a difference of `SPAN`, until the town lacks this share
/// of its people in shop jobs, and never fewer than `LEAST`.
const SPAN: f32 = 0.35;
const PATIENCE: f32 = 0.12;
const LEAST: f32 = 10.0;
/// Two roads that meet are one street if they turn by less than this between them, radians.
const STRAIGHT: f32 = 0.4;

/// Saved after `Pace`. Empty while no land is zoned for shops or for the town to decide.
#[derive(Default, Serialize, Deserialize)]
pub(in crate::world) struct Bustle {
    /// Per road, how many went by in a day, lately: on foot or by bike, and by car or bus.
    pub(super) passing: Vec<[f32; 2]>,
    /// Per junction, the people who live nearby, nearer ones counting more.
    pub(super) homes: Vec<f32>,
    next_node: u32,
    /// The busiest road, as `weigh` has it.
    peak: f32,
    /// The score of the busiest free lot a shop could go up on.
    pub(super) best: f32,
}

/// What makes a place busy, for its card.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Footfall {
    /// 0 to 1.
    pub score: f32,
    /// People who pass in a day on foot or by bike, and cars and buses.
    pub on_foot: u32,
    pub driving: u32,
    pub corner: bool,
    pub stop: bool,
}

fn weigh([foot, wheels]: [f32; 2]) -> f32 {
    foot + wheels * WHEELS
}

impl Bustle {
    pub(in crate::world) fn check(&self) -> Check {
        let all = (self.passing.iter().flatten())
            .chain(&self.homes)
            .chain([&self.peak, &self.best]);
        ensure(
            all.into_iter().all(|v| v.is_finite() && *v >= 0.0),
            "people passing",
        )
    }

    pub(super) fn hash_into(&self, mix: &mut impl FnMut(u64)) {
        // Towns without such land hash as they did before.
        if self.passing.is_empty() {
            return;
        }
        for v in (self.passing.iter().flatten()).chain(&self.homes) {
            mix(u64::from(v.to_bits()));
        }
        mix(u64::from(self.next_node));
        mix(u64::from(self.peak.to_bits()) << 32 | u64::from(self.best.to_bits()));
    }
}

impl World {
    /// `agent` has come onto the road it is on from another.
    pub(in crate::world) fn note_passing(&mut self, agent: AgentId, driving: bool) {
        let road = self.agents.lane[agent as usize] as usize / 2;
        if let Some(p) = self.bustle.passing.get_mut(road) {
            p[usize::from(driving)] += 1.0;
        }
    }

    /// Lets go of old passers-by, and looks at who lives near the next few junctions.
    pub(super) fn tick_bustle(&mut self) {
        if !self.zones.chunks.needs_bustle() {
            if !self.bustle.passing.is_empty() {
                self.bustle = Bustle::default();
            }
            return;
        }
        self.follow_roads();
        let keep = (-STEP_S / DAY_S).exp();
        for p in self.bustle.passing.iter_mut().flatten() {
            *p *= keep;
        }
        self.bustle.peak = (self.roads.active_roads())
            .map(|r| weigh(self.bustle.passing[r as usize]))
            .fold(0.0, f32::max);
        self.survey_homes();
        self.bustle.best = (self.buildings.lots_waiting(Wait::Demand))
            .filter(|&l| {
                let zone = self.lots.zone(l, &self.zones);
                zone.is_shop() && !zone.is_home()
            })
            .filter(|&l| !self.fire.ruined(l) && !self.nothing_may_stand(l))
            .map(|l| self.footfall(l).score)
            .fold(0.0, f32::max);
    }

    /// Makes room for new roads. One that carries on straight from another, as the rest of a road does that
    /// was split, starts as busy as that.
    fn follow_roads(&mut self) {
        let (had, slots) = (self.bustle.passing.len(), self.roads.road_slots());
        for road in had as RoadId..slots as RoadId {
            let from = [2 * road, 2 * road + 1].into_iter().find_map(|lane| {
                let node = self.roads.lane_from[lane as usize];
                let out = self.roads.lane_heading(lane, 0.0);
                (self.roads.out_lanes(node).iter())
                    .find(|&&other| {
                        let turn = self.roads.lane_heading(other, 0.0) - out;
                        (other as usize / 2) < had
                            && self.roads.road_class(other / 2) == self.roads.road_class(road)
                            && turn.cos() < -STRAIGHT.cos()
                    })
                    .map(|&other| self.bustle.passing[other as usize / 2])
            });
            self.bustle.passing.push(from.unwrap_or_default());
        }
    }

    fn survey_homes(&mut self) {
        let nodes = self.roads.node_count();
        self.bustle.homes.resize(nodes, 0.0);
        if nodes == 0 {
            return;
        }
        let mut people = vec![0.0; nodes];
        for (h, household) in self.homes.household.iter().enumerate() {
            if let Some(hh) = household
                && let Some(n) = self.building_node(self.homes.building[h])
            {
                people[n as usize] += self.households.members[*hh as usize].len() as f32;
            }
        }
        let mut times = vec![u32::MAX; nodes];
        let steps = ROUND_S as usize / STEP_S as usize;
        for _ in 0..(nodes / steps + 1).min(SURVEYS) {
            let n = self.bustle.next_node as usize % nodes;
            self.bustle.next_node = ((n + 1) % nodes) as u32;
            self.bustle.homes[n] = self.within(n as NodeId, &people, NEARBY, &mut times);
        }
    }

    /// Who passes on `road`, weighed.
    fn passers(&self, road: RoadId) -> f32 {
        self.bustle
            .passing
            .get(road as usize)
            .map_or(0.0, |&p| weigh(p))
    }

    /// How much of a corner `lot` is on, 0 to 1, and how busy the busiest street across it is.
    fn corner(&self, lot: LotId) -> (f32, f32) {
        let road = self.lots.road[lot as usize];
        let along = self.roads.road_offset(road, self.lots.front(lot));
        let (a, b) = self.roads.road_ends(road);
        let len = self.roads.lane_len[road as usize * 2];
        let half = self.lots.frontage[lot as usize] / 2.0;
        let end = |node: NodeId, far: f32| {
            let mut streets = 0;
            let mut across = 0.0f32;
            for &lane in self.roads.out_lanes(node) {
                let other = lane / 2;
                let class = self.roads.road_class(other);
                if matches!(class, RoadClass::Alley | RoadClass::Outside) {
                    continue;
                }
                streets += 1;
                if other != road {
                    across = across.max(self.passers(other));
                }
            }
            let near = (2.0 - (far - half) / CORNER_M).clamp(0.0, 1.0);
            let worth = match streets {
                0..=2 => 0.0,
                3 => THREE_WAYS,
                _ => 1.0,
            };
            (near * worth, near * across * f32::from(worth > 0.0))
        };
        let (p, q) = (end(a, along), end(b, len - along));
        (p.0.max(q.0), p.1.max(q.1))
    }

    /// How busy the place of `lot` is, and why.
    pub(super) fn footfall(&self, lot: LotId) -> Footfall {
        let l = lot as usize;
        let road = self.lots.road[l];
        let (corner, across) = self.corner(lot);
        let flow = self.passers(road) + ACROSS * across;
        // Squared, so that the few busiest streets stand out from all that have some traffic.
        let half = HALF_PASSING + HALF_PEAK * self.bustle.peak;
        let passing = flow * flow / (flow * flow + half * half);
        let front = self.lots.front(lot);
        let near =
            |far: Option<f32>, most: f32| (1.0 - far.unwrap_or(f32::INFINITY) / most).max(0.0);
        let stop = near(self.transit.nearest_stop(front), STOP_M);
        let stop = stop.max(near(self.to_station(front), STATION_M));
        let homes = self.between_ends(lot, &self.bustle.homes);
        let homes = homes / (homes + HALF_HOMES);
        let [on_foot, driving] = (self.bustle.passing)
            .get(road as usize)
            .map_or([0, 0], |p| p.map(|v| v.round() as u32));
        Footfall {
            score: PASSING * passing + CORNER * corner + STOP * stop + HOMES * homes,
            on_foot,
            driving,
            corner: corner >= THREE_WAYS / 2.0,
            stop: stop > 0.0,
        }
    }

    /// People the town must lack in shop jobs, over what the land asks, before a shop settles for `lot` while
    /// a busier one is free.
    pub(in crate::world) fn holds_out(&self, lot: LotId) -> i32 {
        if self.bustle.best == 0.0 {
            return 0;
        }
        let short = ((self.bustle.best - self.footfall(lot).score) / SPAN).clamp(0.0, 1.0);
        let people = (self.residents.population as f32 * PATIENCE).max(LEAST);
        (short * people) as i32
    }

    /// How busy the place of building `b` is, if that is what it lives off.
    pub fn shop_footfall(&self, b: crate::building::BuildingId) -> Option<Footfall> {
        let i = b as usize;
        let shop = self.buildings.active.get(i) == Some(&true) && self.buildings.zone[i].is_shop();
        (shop && !self.bustle.passing.is_empty()).then(|| self.footfall(self.buildings.lot[i]))
    }

    /// `[level, n, x0, y0, …]` per zoned lot: how busy its place is, 0 to 1 in steps of a twentieth, then
    /// its outline.
    pub fn write_bustle_map(&self, out: &mut Vec<f32>) {
        out.clear();
        if self.bustle.passing.is_empty() {
            return;
        }
        for lot in self.lots.active_lots() {
            if self.lots.zone(lot, &self.zones) == Zone::None {
                continue;
            }
            let ring = self.lots.outline(lot);
            let level = (self.footfall(lot).score * 20.0).round() / 20.0;
            out.extend([level, ring.len() as f32]);
            out.extend(ring.iter().flat_map(|p| [p.0, p.1]));
        }
    }
}
