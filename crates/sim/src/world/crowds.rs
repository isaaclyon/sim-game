//! Busy sidewalks (ADR 0096): the more people per square metre, the slower everyone there walks.
//! Counted from where people are at the end of every tick and after every edit, so it is never saved.

use super::World;
use crate::agents::{AgentId, AgentState};
use crate::building::BuildingId;
use crate::citizen::CitizenId;
use crate::clock::{CLOCK_SECONDS_PER_SIM_SECOND, clock_at};
use crate::road::{LaneId, RoadClass, RoadNetwork};

/// Up to this many people per square metre nobody is in anyone's way.
const ROOMY: f32 = 0.1;
/// How much longer a metre takes for each person per square metre more.
const EACH: f32 = 2.0;
/// However full it is, people get on at this much of their own speed.
const SLOWEST: f32 = 0.35;
/// A sidewalk counts as this long at least, metres.
const SHORTEST: f32 = 10.0;

/// Floats per rendered segment in `write_crowds`.
pub const CROWD_STRIDE: usize = 8;

/// How fast people walk where there are `density` per square metre, of their own speed.
fn pace(density: f32) -> f32 {
    (1.0 / (1.0 + EACH * (density - ROOMY).max(0.0))).max(SLOWEST)
}

/// The sidewalk on the right of each lane.
#[derive(Default)]
pub(super) struct Crowds {
    pub(super) people: Vec<u32>,
    /// Of their own speed, how fast people go; 1 on those not in `full`.
    pub(super) pace: Vec<f32>,
    /// Those with anyone on them.
    full: Vec<LaneId>,
    /// Seconds people lost on each today and yesterday, for the sign only: not in a save.
    lost: [Vec<f32>; 2],
    day: u32,
}

impl Crowds {
    fn pace(&self, lane: LaneId) -> f32 {
        self.pace.get(lane as usize).copied().unwrap_or(1.0)
    }

    /// Whether anyone is slowed down on either side of the road of `lane`.
    fn slows(&self, lane: LaneId) -> bool {
        self.pace(lane) < 1.0 || self.pace(lane ^ 1) < 1.0
    }

    /// Seconds lost on the sidewalk of `lane` on the worse of today and yesterday.
    fn lost(&self, lane: usize) -> f32 {
        let of = |day: &Vec<f32>| day.get(lane).copied().unwrap_or(0.0);
        of(&self.lost[0]).max(of(&self.lost[1]))
    }
}

/// Square metres of the sidewalk on the right of `lane`.
fn ground(net: &RoadNetwork, lane: LaneId) -> f32 {
    let taken = net.mouth_before(lane) + net.mouth(lane);
    let wide = match net.lane_class(lane) {
        // People walk all over it.
        RoadClass::Pedestrian => RoadClass::Pedestrian.kerb(),
        _ => net.side(lane).sidewalk_m(),
    };
    (net.lane_len[lane as usize] - taken).max(SHORTEST) * wide
}

impl World {
    /// The lane on whose right `agent` goes along a sidewalk; None on a bike, a platform or a road.
    fn on_sidewalk(&self, agent: AgentId) -> Option<LaneId> {
        let a = agent as usize;
        let (lane, pos) = (self.agents.lane[a], self.agents.pos[a]);
        if self.agents.citizen[a].is_none_or(|c| self.citizens.bike_out[c as usize]) {
            return None;
        }
        if let Some(stroll) = self.strolls.get(&agent) {
            return stroll
                .keeps_right(self.agents.path_idx[a] as usize)
                .map(|right| if right { lane } else { lane ^ 1 });
        }
        // At a junction people wait at the corner, and are soon out on the road.
        if pos < self.roads.mouth_before(lane)
            || pos >= self.roads.lane_len[lane as usize] - self.roads.mouth(lane)
        {
            return None;
        }
        self.keeps_right(agent)
            .map(|right| if right { lane } else { lane ^ 1 })
    }

    /// Counts who is on every sidewalk, after a tick, an edit or a load.
    pub(super) fn count_crowds(&mut self) {
        let mut crowds = std::mem::take(&mut self.crowds);
        for lane in crowds.full.drain(..) {
            crowds.people[lane as usize] = 0;
            crowds.pace[lane as usize] = 1.0;
        }
        crowds.people.resize(self.roads.lane_count(), 0);
        crowds.pace.resize(self.roads.lane_count(), 1.0);
        for &agent in &self.walking {
            if self.agents.state[agent as usize] != AgentState::Walking {
                continue;
            }
            if let Some(lane) = self.on_sidewalk(agent) {
                let people = &mut crowds.people[lane as usize];
                if *people == 0 {
                    crowds.full.push(lane);
                }
                *people += 1;
            }
        }
        for &lane in &crowds.full {
            let l = lane as usize;
            crowds.pace[l] = pace(crowds.people[l] as f32 / ground(&self.roads, lane));
        }
        self.crowds = crowds;
    }

    /// Adds up what a tick of crowds cost, for the sign.
    pub(super) fn note_crowds(&mut self) {
        let day = clock_at(self.totals.tick, self.cfg.dt).day;
        let crowds = &mut self.crowds;
        if crowds.day != day {
            crowds.day = day;
            crowds.lost.swap(0, 1);
            crowds.lost[0].clear();
        }
        for &lane in &crowds.full {
            let l = lane as usize;
            if crowds.pace[l] < 1.0 {
                if crowds.lost[0].len() <= l {
                    crowds.lost[0].resize(crowds.people.len(), 0.0);
                }
                crowds.lost[0][l] += crowds.people[l] as f32 * (1.0 - crowds.pace[l]) * self.cfg.dt;
            }
        }
    }

    /// How fast `agent` walks where they are, of their own speed.
    pub(super) fn crowd_pace(&self, agent: AgentId) -> f32 {
        if !self.crowds.slows(self.agents.lane[agent as usize]) {
            return 1.0;
        }
        self.on_sidewalk(agent)
            .map_or(1.0, |lane| self.crowds.pace(lane))
    }

    /// How much longer a metre on foot takes on the two sidewalks of `lane`'s road as they are now.
    pub(super) fn crowd_delay(&self, lane: LaneId) -> f32 {
        (1.0 / self.crowds.pace(lane) + 1.0 / self.crowds.pace(lane ^ 1)) / 2.0
    }

    /// Seconds from the door of `from` to that of `to` on foot, among the people out on the
    /// streets of both.
    pub(super) fn walk_s(&self, c: CitizenId, from: BuildingId, to: BuildingId) -> f32 {
        let delay = |b: BuildingId| {
            self.building_access(b)
                .map_or(1.0, |(road, _)| self.crowd_delay(2 * road))
        };
        let slow = (delay(from) + delay(to)) / 2.0;
        let metres = self.front_distance(from, to) * super::modes::DETOUR * slow;
        (metres + self.uphill_m(from, to, false)) / self.own_pace(c, false)
    }

    /// Per road, the clock minutes people lose there on a day, and its middle.
    pub fn crowded_roads(&self) -> impl Iterator<Item = (u32, (f32, f32))> + '_ {
        let minutes = CLOCK_SECONDS_PER_SIM_SECOND as f32 / 60.0;
        self.roads.active_roads().filter_map(move |road| {
            let lane = 2 * road as usize;
            let lost = (self.crowds.lost(lane) + self.crowds.lost(lane + 1)) * minutes;
            let at = self
                .roads
                .lane_point(2 * road, self.roads.lane_len[lane] / 2.0, 0.0);
            (lost >= 1.0).then_some((lost as u32, at))
        })
    }

    /// `[ax, ay, bx, by, class, road, left, right]` per rendered segment of each road with people
    /// on its sidewalks, in road ID order (`CROWD_STRIDE`): how much slower they walk on its left
    /// and its right, 0 as fast as they like to 1 the slowest, or -1 for nobody.
    pub fn write_crowds(&self, out: &mut Vec<f32>) {
        out.clear();
        let slow = |lane: LaneId| match self.crowds.people.get(lane as usize) {
            None | Some(0) => -1.0,
            _ => (1.0 - self.crowds.pace(lane)) / (1.0 - SLOWEST),
        };
        for road in self.roads.active_roads() {
            let (right, left) = (slow(2 * road), slow(2 * road + 1));
            if left < 0.0 && right < 0.0 {
                continue;
            }
            let class = self.roads.road_class(road).code() as f32;
            for (_, a, _, b) in self.roads.shape(road).segments() {
                out.extend([a.0, a.1, b.0, b.1, class, road as f32, left, right]);
            }
        }
    }
}
