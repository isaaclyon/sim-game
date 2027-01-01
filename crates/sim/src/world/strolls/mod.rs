//! People who keep to a side of the road (ADR 0094). On a road with something between its lanes
//! they walk on one sidewalk, or along a platform, and change sides only at a junction or a
//! crosswalk, one stage at a time. On roads without, people walk as they always have
//! (`walking.rs`), and only join these where they come to a road with islands.

mod edits;
mod over;
mod plan;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use self::over::{Crossing, Over};
use super::World;
use super::transit::StopId;
use crate::agents::AgentId;
use crate::citizen::CitizenId;
use crate::geometry::Point;
use crate::junction::{Along, StepOff};
use crate::rng::mix;
use crate::road::{LaneId, RoadNetwork};

pub(super) use self::plan::{End, Place};

pub(super) type Strolls = BTreeMap<AgentId, Stroll>;

/// People wait up to this far along the road from each other, metres.
const SPREAD: f32 = 1.6;
const SPREAD_SALT: u64 = 0x7374_726c;

/// Where across the road of a lane someone walks.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(super) enum Spot {
    /// The sidewalk on the lane's right, or on its left.
    Right,
    Left,
    /// A platform this far right of the road's middle, metres.
    Island(f32),
}

impl Spot {
    /// Metres right of the middle of `lane`'s road.
    fn right_of(self, net: &RoadNetwork, lane: LaneId, who: AgentId) -> f32 {
        match self {
            Self::Right => Along::walking(net, lane, who).side,
            Self::Left => -Along::walking(net, lane ^ 1, who).side,
            Self::Island(m) => m,
        }
    }
}

/// A crosswalk between junctions that is on the way.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Site {
    /// Which lane of the path, and how far along it.
    index: u32,
    at: f32,
    /// The crosswalk's own point.
    on: Point,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Stroll {
    /// Per lane of the path, where they come onto it and where they leave it; empty for the right
    /// all the way.
    spots: Vec<[Spot; 2]>,
    /// Those not crossed yet, first come first.
    sites: Vec<Site>,
    /// Metres gone on the way over a road or junction; below 0 along the road.
    over: f32,
}

impl Stroll {
    /// Keeps to the right, and stands at a junction.
    fn at_kerb() -> Self {
        Self {
            spots: Vec::new(),
            sites: Vec::new(),
            over: 0.0,
        }
    }

    fn site(&self, index: usize) -> Option<&Site> {
        self.sites.first().filter(|s| s.index as usize == index)
    }

    /// Where they are on lane `index` of the path now.
    fn spot(&self, index: usize) -> Spot {
        let end = usize::from(self.site(index).is_none());
        self.spots.get(index).map_or(Spot::Right, |s| s[end])
    }

    /// Whether they go along the sidewalk on the right of lane `index` of the path, or its left;
    /// None out on a road or on a platform.
    pub(super) fn keeps_right(&self, index: usize) -> Option<bool> {
        match self.spot(index) {
            _ if self.over >= 0.0 => None,
            Spot::Right => Some(true),
            Spot::Left => Some(false),
            Spot::Island(_) => None,
        }
    }

    fn enters(&self, index: usize) -> Spot {
        self.spots.get(index).map_or(Spot::Right, |s| s[0])
    }
}

impl World {
    /// Someone on foot at the kerb of a junction where a road has islands crosses it in stages
    /// from here on.
    pub(super) fn starts_stroll(&mut self, agent: AgentId) -> bool {
        let node = self.roads.lane_to[self.agents.lane[agent as usize] as usize];
        let islands = (self.roads.out_lanes(node).iter()).any(|&l| self.has_islands(l));
        if islands {
            self.strolls.insert(agent, Stroll::at_kerb());
        }
        islands
    }

    /// The way over that `agent` is on.
    fn crossing(&self, agent: AgentId, stroll: &Stroll) -> Option<Crossing> {
        let a = agent as usize;
        let (lane, index) = (self.agents.lane[a], self.agents.path_idx[a] as usize);
        if let Some(site) = stroll.site(index) {
            let mut c = Crossing::default();
            let [from, to] = stroll.spots[index].map(|s| {
                let right = s.right_of(&self.roads, lane, agent);
                (self.roads.lane_point(lane, site.at, right), right)
            });
            let stages = self.stages(lane);
            let last = stages.len() - 1;
            let back = !lane.is_multiple_of(2);
            c.straight(&stages, from, to, |k| {
                Over::Site(if back { last - k } else { k })
            });
            return Some(c);
        }
        let &onto = self.agents.path[a].get(index + 1)?;
        let round = self.round(self.roads.lane_to[lane as usize], agent);
        let (from, to) = ((lane, stroll.spot(index)), (onto, stroll.enters(index + 1)));
        Some(round.crossing(self, from, self.agents.pos[a], to, agent))
    }

    /// One tick of walking; true when `agent` has arrived.
    pub(super) fn step_stroll(&mut self, agent: AgentId, speed: f32) -> bool {
        let Some(mut stroll) = self.strolls.remove(&agent) else {
            return false;
        };
        let done = self.stroll_on(agent, &mut stroll, speed);
        self.strolls.insert(agent, stroll);
        done
    }

    fn stroll_on(&mut self, agent: AgentId, stroll: &mut Stroll, speed: f32) -> bool {
        let a = agent as usize;
        let step = speed * self.cfg.dt;
        let (lane, index) = (self.agents.lane[a], self.agents.path_idx[a] as usize);
        let last = index + 1 == self.agents.path[a].len();
        self.agents.speed[a] = speed;
        if stroll.over < 0.0 {
            let (pos, site) = (self.agents.pos[a], stroll.site(index));
            let goal = match site {
                Some(site) => site.at,
                None if last => self.agents.walk_end[a],
                None => self.junctions.kerb(&self.roads, lane).max(pos),
            };
            if (goal - pos).abs() > step {
                self.agents.pos[a] += step.copysign(goal - pos);
                return false;
            }
            self.agents.pos[a] = goal;
            if site.is_none() && last {
                return true;
            }
            stroll.over = 0.0;
            self.agents.stuck_ticks[a] = 0;
            return false;
        }
        let Some(way) = self.crossing(agent, stroll) else {
            stroll.over = -1.0; // An edit took the rest of the way.
            return false;
        };
        let next = stroll.over + step;
        let ahead = |&&(from, ..): &&(f32, f32, Over)| from >= stroll.over - 1e-3 && from < next;
        if let Some(&(from, _, over)) = way.stages.iter().find(ahead)
            && !(self.finds_room(agent, stroll, over == way.last_stage())
                && self.may_start(agent, stroll, over))
        {
            stroll.over = from;
            self.agents.speed[a] = 0.0;
            return false;
        }
        stroll.over = next;
        self.agents.stuck_ticks[a] = 0;
        if next < way.len() {
            if let Some(Over::Arm(reach)) = way.on(next) {
                self.junctions.take_reach(reach);
            }
            return false;
        }
        stroll.over = -1.0;
        if stroll.site(index).is_some() {
            stroll.sites.remove(0);
            return false;
        }
        let onto = self.agents.path[a][index + 1];
        self.agents.path_idx[a] += 1;
        self.agents.lane[a] = onto;
        self.note_passing(agent, false);
        self.agents.pos[a] = self.junctions.clear_of(&self.roads, onto);
        self.settle_turn(agent);
        false
    }

    /// Whether the stage `over` lets `agent` start; if not, they ask for it.
    fn may_start(&mut self, agent: AgentId, stroll: &Stroll, over: Over) -> bool {
        let a = agent as usize;
        let reach = match over {
            Over::Arm(reach) => reach,
            Over::Site(k) => {
                let index = self.agents.path_idx[a] as usize;
                let on = stroll.site(index).map(|s| s.on);
                return on.is_none_or(|on| self.crosswalks.ask(on, k));
            }
        };
        let waited = self.agents.stuck_ticks[a];
        let answer = self.junctions.step_over(
            &self.roads,
            &self.traffic,
            &self.agents,
            reach,
            waited,
            self.totals.tick,
            self.cfg.dt,
        );
        match answer {
            StepOff::Go => return true,
            StepOff::Red => self.agents.stuck_ticks[a] = 0,
            StepOff::Wait => self.agents.stuck_ticks[a] = waited.saturating_add(1),
            StepOff::Next => {
                self.junctions.take_reach(reach);
                self.agents.stuck_ticks[a] = waited.saturating_add(1);
            }
        }
        false
    }

    /// Someone bound for a full platform waits before the last stage of the way there.
    fn finds_room(&mut self, agent: AgentId, stroll: &Stroll, last: bool) -> bool {
        if !last || !self.onto_island(agent, stroll) {
            return true;
        }
        let Some(c) = self.agents.citizen[agent as usize] else {
            return true;
        };
        let Some(stop) = self.transit.ride(c).map(|r| r.from) else {
            return true;
        };
        let Some(room) = self.transit.room_left(&self.roads, stop) else {
            return true;
        };
        // Those on their way over count too.
        let coming = (self.strolls.iter())
            .filter(|&(&other, s)| self.reaches_platform(other, s, stop))
            .take(room)
            .count();
        if coming < room {
            return true;
        }
        self.transit.starts_waiting(c, self.totals.tick);
        false
    }

    /// Whether the road that `agent` is crossing, or comes to next, leads them onto an island.
    fn onto_island(&self, agent: AgentId, stroll: &Stroll) -> bool {
        let index = self.agents.path_idx[agent as usize] as usize;
        let to = match stroll.site(index) {
            Some(_) => stroll.spots[index][1],
            None => stroll.enters(index + 1),
        };
        matches!(to, Spot::Island(_))
    }

    /// Whether `agent` is on the last stage before the platform of `stop`, or walks along it.
    fn reaches_platform(&self, agent: AgentId, stroll: &Stroll, stop: StopId) -> bool {
        let a = agent as usize;
        let bound = |c| (self.transit.ride(c)).is_some_and(|r| r.from == stop);
        if !self.agents.citizen[a].is_some_and(bound) {
            return false;
        }
        if stroll.over < 0.0 {
            let index = self.agents.path_idx[a] as usize;
            return matches!(stroll.spot(index), Spot::Island(_));
        }
        self.onto_island(agent, stroll)
            && (self.crossing(agent, stroll)).is_some_and(|way| {
                !way.stages.is_empty() && way.on(stroll.over) == Some(way.last_stage())
            })
    }

    /// Everyone walking who was held before a full platform and gave up at `limit` ticks.
    pub(super) fn held_too_long(&self, limit: u64) -> Vec<CitizenId> {
        let citizen = |&agent: &AgentId| self.agents.citizen[agent as usize];
        let now = self.totals.tick;
        // Nobody else on foot has begun to wait.
        (self.strolls.keys().filter_map(citizen))
            .filter(|&c| {
                (self.transit.ride(c)).is_some_and(|r| r.since.saturating_add(limit) < now)
            })
            .collect()
    }

    /// Tells the lights who is out on a crossing, before they decide.
    pub(super) fn mark_strolls(&mut self) {
        let out: Vec<LaneId> = (self.strolls.iter())
            .filter(|(_, s)| s.over > 0.0)
            .filter_map(|(&agent, s)| match self.crossing(agent, s)?.on(s.over)? {
                Over::Arm(reach) => Some(reach.arm),
                Over::Site(_) => None,
            })
            .collect();
        for arm in out {
            self.junctions.walker_on(self.roads.lane_from[arm as usize]);
        }
    }

    /// Whether `agent`, who keeps to a side, is out on a stage of a road.
    #[cfg(test)]
    pub(super) fn strolls_on_road(&self, agent: AgentId) -> bool {
        let stroll = &self.strolls[&agent];
        stroll.over > 0.0
            && (self.crossing(agent, stroll)).is_some_and(|way| way.on(stroll.over).is_some())
    }

    /// Whether someone is on stage `k` of the crosswalk at `on`.
    pub(super) fn strolls_over(&self, on: Point, k: usize) -> bool {
        self.strolls.iter().any(|(&agent, s)| {
            let index = self.agents.path_idx[agent as usize] as usize;
            s.over > 0.0
                && s.site(index).is_some_and(|site| site.on == on)
                && (self.crossing(agent, s)).is_some_and(|c| c.on(s.over) == Some(Over::Site(k)))
        })
    }

    /// `[x, y, heading]` of someone who keeps to a side.
    pub(super) fn stroll_pose(&self, agent: AgentId) -> Option<[f32; 3]> {
        let stroll = self.strolls.get(&agent)?;
        let a = agent as usize;
        let (lane, pos) = (self.agents.lane[a], self.agents.pos[a]);
        let index = self.agents.path_idx[a] as usize;
        let bits = mix(SPREAD_SALT, u64::from(agent));
        let [u, v] = [0, 16].map(|s| ((bits >> s) & 0xffff) as f32 / 65535.0 * 2.0 - 1.0);
        // Those at a kerb or on an island stand beside each other, along the road they cross.
        if stroll.over >= 0.0
            && let Some(way) = self.crossing(agent, stroll)
        {
            let [x, y, heading] = way.pose(stroll.over);
            let ends = stroll.over.min(way.len() - stroll.over) / 2.0;
            let beside = u * SPREAD * ends.clamp(0.0, 1.0);
            let (sin, cos) = heading.sin_cos();
            return Some([x + sin * beside, y - cos * beside, heading]);
        }
        let spot = stroll.spot(index);
        let goal = match stroll.site(index) {
            Some(site) => site.at,
            None if index + 1 == self.agents.path[a].len() => self.agents.walk_end[a],
            None => f32::INFINITY,
        };
        let turned = if goal < pos {
            std::f32::consts::PI
        } else {
            0.0
        };
        let room = if matches!(spot, Spot::Island(_)) {
            0.5
        } else {
            0.0
        };
        let right = spot.right_of(&self.roads, lane, agent) + v * room;
        let (x, y) = self.roads.lane_point(lane, pos, right);
        Some([x, y, self.roads.lane_heading(lane, pos) + turned])
    }

    pub(super) fn hash_strolls(&self, mix: &mut impl FnMut(u64)) {
        if !self.strolls.is_empty() {
            for b in postcard::to_allocvec(&self.strolls).expect("plain data") {
                mix(u64::from(b));
            }
        }
    }
}
