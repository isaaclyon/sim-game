//! Where agents are drawn (ADR 0065). Display only: nothing here feeds the sim's state.
//!
//! In the sim people share one line on the sidewalk and one point at a kerb, so each is drawn a
//! little behind and beside it, by an amount that stays theirs.

use std::f32::consts::{PI, TAU};

use super::World;
use crate::agents::{AgentId, AgentState};
use crate::junction::{Along, Curve};
use crate::rng::mix;
use crate::road::{LaneId, RoadClass};
use crate::traffic::Track;

/// A car changing track goes on easing over this far past the junction, metres.
const SETTLE: f32 = 14.0;
/// Roads that meet at less than this, radians, carry straight on.
const STRAIGHT: f32 = 0.03;
/// People walk and wait up to this far behind where the sim has them, metres...
const TRAIL: f32 = 4.0;
/// ...falling back to it over this much of a new road, metres.
const FALL_BACK: f32 = 20.0;
/// The last metres before a door, where they catch up.
const CATCH_UP: f32 = 12.0;
/// And up to this far to any side, metres: what fits between the kerb and the buildings.
const BESIDE: f32 = 0.7;
/// Riders have less room in their lane.
const RIDER_BESIDE: f32 = 0.25;
/// Those waiting half way round a left turn spread this far over the corner, metres...
const CORNER: f32 = 2.5;
/// ...from this far off.
const CORNER_FROM: f32 = 5.0;
/// Separates how people spread out from other hashes of an agent id.
const SPREAD_SALT: u64 = 0x7370_7265;

/// Three numbers from 0 to 1 that stay with `agent`.
fn own(agent: AgentId) -> [f32; 3] {
    let bits = mix(SPREAD_SALT, u64::from(agent));
    [0, 16, 32].map(|shift| ((bits >> shift) & 0xffff) as f32 / 65535.0)
}

impl World {
    /// `[x, y, heading]` of an agent driving or walking.
    pub(super) fn pose(&self, agent: AgentId) -> [f32; 3] {
        let a = agent as usize;
        let at = self.agents.pos[a];
        if self.agents.state[a] != AgentState::Walking {
            return self.on_route(agent, at);
        }
        if let Some(p) = self
            .stroll_pose(agent)
            .or_else(|| self.sidewalk_pose(agent))
        {
            return p;
        }
        let [behind, u, v] = own(agent);
        let rides = self.agents.citizen[a].is_some_and(|c| self.citizens.bike_out[c as usize]);
        // Riders already draw up behind each other, and would have to race to catch up more.
        let trail = if rides { TRAIL / 2.0 } else { TRAIL } * behind * self.trailing(agent);
        let [x, y, heading] = self.on_route(agent, at - trail);
        if rides {
            let class = self.roads.lane_class(self.agents.lane[a]);
            let inside = self.roads.side(self.agents.lane[a]).bike_inside;
            let tight = (class.is_main() || matches!(class, RoadClass::Custom(_))) && !inside;
            // Beside a main road's lanes and in a narrow bike lane there is only room towards the
            // kerb; one with cars on both sides is ridden down the middle.
            let side = if tight { u } else { u * 2.0 - 1.0 } * RIDER_BESIDE;
            let (x, y) = (x + heading.sin() * side, y - heading.cos() * side);
            let Some((node, share)) = self.at_corner(agent) else {
                return [x, y, heading];
            };
            // Off across the corner, away from the junction and the cars turning there.
            let (dx, dy) = (x - self.roads.node_x[node], y - self.roads.node_y[node]);
            let per = share * CORNER / dx.hypot(dy).max(1.0);
            let (out, over) = (v * per, (u - 0.5) * per);
            return [x + dx * out - dy * over, y + dy * out + dx * over, heading];
        }
        // The same way whichever way they walk, so nobody hops sideways turning a corner.
        let [dx, dy] = [u, v].map(|w| (w * 2.0 - 1.0) * BESIDE);
        [x + dx, y + dy, heading]
    }

    /// The node a rider is turning left at in two goes, if near the corner where they wait for
    /// the second light, and how near: 1 there, 0 from the kerb or `CORNER_FROM` metres off.
    fn at_corner(&self, agent: AgentId) -> Option<(usize, f32)> {
        let a = agent as usize;
        let (agents, roads) = (&self.agents, &self.roads);
        let (lane, pos) = (agents.lane[a], agents.pos[a]);
        let (path, idx) = (&agents.path[a], agents.path_idx[a] as usize);
        let twice = |from, to| self.junctions.crossings(roads, from, to).second.is_some();
        let (node, off, reach) = if let Some(&next) = path.get(idx + 1)
            && pos > agents.way[a].from
            && twice(lane, next)
        {
            let way = agents.way[a];
            (
                roads.lane_to[lane as usize],
                way.end - pos,
                way.end - way.from,
            )
        } else if pos < roads.mouth_before(lane)
            && let Some(last) = self.came_from(agent)
            && twice(last, lane)
        {
            let curve = Curve::between(roads, self.beside(agent, last), self.beside(agent, lane))?;
            let entry = curve.way(false).entry;
            let edge = self.junctions.clear_of(roads, lane);
            (roads.lane_from[lane as usize], pos - entry, edge - entry)
        } else {
            return None;
        };
        let share = 1.0 - off / reach.clamp(0.1, CORNER_FROM);
        (share > 0.0).then_some((node as usize, share.min(1.0)))
    }

    /// The lane `agent` came onto its lane from, unless an edit has taken it.
    fn came_from(&self, agent: AgentId) -> Option<LaneId> {
        let a = agent as usize;
        let lane = self.agents.lane[a] as usize;
        let k = (self.agents.path_idx[a] as usize).checked_sub(1)?;
        let last = self.agents.path[a][k];
        (self.roads.is_road_active(last / 2)
            && self.roads.lane_to[last as usize] == self.roads.lane_from[lane])
            .then_some(last)
    }

    /// How much of its trail someone on foot keeps, 0 to 1. All of it along a road and at the
    /// kerb; none once over a crossing, whose light turns when the sim says they are.
    fn trailing(&self, agent: AgentId) -> f32 {
        let a = agent as usize;
        let agents = &self.agents;
        let (lane, pos) = (agents.lane[a], agents.pos[a]);
        let idx = agents.path_idx[a] as usize;
        let edge = self.junctions.clear_of(&self.roads, lane);
        let len = self.roads.lane_len[lane as usize];
        let since = if idx == 0 {
            1.0
        } else {
            (pos - edge) / FALL_BACK
        };
        let until = if idx + 1 < agents.path[a].len() {
            let end = agents.way[a].end.min(len);
            let kerb = (len - edge).min(end);
            (end - pos) / (end - kerb).max(0.1)
        } else {
            (agents.walk_end[a] - pos) / CATCH_UP
        };
        since.min(until).clamp(0.0, 1.0)
    }

    /// `[x, y, heading]` of `agent` at `pos` on its lane, or as far back on the lane before as
    /// `pos` falls short of where it comes onto this one.
    fn on_route(&self, agent: AgentId, pos: f32) -> [f32; 3] {
        let a = agent as usize;
        let (agents, roads) = (&self.agents, &self.roads);
        let (lane, turn) = (agents.lane[a], &agents.way[a]);
        let (path, idx) = (&agents.path[a], agents.path_idx[a] as usize);
        let here = self.along_track(agent, lane, agents.on_track[a]);
        if pos > turn.from {
            // Nobody drives onto a road in a turn lane.
            let onto = Track::within(roads, path[idx + 1], agents.next_track[a]).index;
            let next = self.along_track(agent, path[idx + 1], onto);
            if let Some(pose) = self.changing_track(here, next, pos, false) {
                return pose;
            }
            let curve = Curve::between(roads, here, next);
            if let Some(pose) = curve.and_then(|c| c.pose(pos, false)) {
                return pose;
            }
        }
        if let Some(last) = self.came_from(agent)
            && pos < roads.mouth_before(lane) + SETTLE
        {
            let before = self.along_track(agent, last, agents.came_track[a]);
            if let Some(pose) = self.changing_track(before, here, pos, true) {
                return pose;
            }
            let curve = Curve::between(roads, before, here);
            let len = roads.lane_len[last as usize];
            let (end, entry) = curve.as_ref().map_or((len, 0.0), |c| {
                let way = c.way(false);
                (way.end.min(len), way.entry)
            });
            // Someone trailing behind has yet to come round the corner.
            let short = (entry - pos).max(0.0);
            let (on, at) = if short > 0.0 {
                (before, (end - short).max(0.0))
            } else {
                (here, pos)
            };
            if let Some(pose) = curve.and_then(|c| c.pose(at, short == 0.0)) {
                return pose;
            }
            return self.beside_lane(on.lane, on.side, at);
        }
        if agents.on_track[a] >= roads.tracks(lane) && agents.state[a] == AgentState::Driving {
            return self.entering_bay(lane, here.side, agents.on_track[a], pos);
        }
        self.beside_lane(lane, here.side, pos.max(0.0))
    }

    /// The same for a car in turn lane `track`, `side` metres right of the middle, which it eases
    /// into from the track beside it.
    fn entering_bay(&self, lane: LaneId, side: f32, track: u8, pos: f32) -> [f32; 3] {
        let beside = if self.roads.bays(lane)[1] == Some(track) {
            0
        } else {
            self.roads.tracks(lane) - 1
        };
        let from = self.roads.side(lane).track_m(beside);
        let at = |pos: f32| from + (side - from) * self.toward_bay(lane, pos);
        let [x, y, heading] = self.beside_lane(lane, at(pos), pos);
        // To the left as it goes over to there.
        [x, y, heading - (at(pos + 0.5) - at(pos - 0.5)).atan()]
    }

    /// `[x, y, heading]` at `pos` along `lane`, `side` metres right of the centreline.
    fn beside_lane(&self, lane: LaneId, side: f32, pos: f32) -> [f32; 3] {
        let (x, y) = self.roads.lane_point(lane, pos, side);
        [x, y, self.roads.lane_heading(lane, pos)]
    }

    /// A car going straight on from one track of a main road to the other eases over, on into
    /// the next road: within the junction alone it would dart across. `None` for anything else.
    fn changing_track(&self, a: Along, b: Along, pos: f32, arrived: bool) -> Option<[f32; 3]> {
        let roads = &self.roads;
        let len = roads.lane_len[a.lane as usize];
        // Across a bike lane it is over before the junction ends, as riders there wait for it.
        if roads.side(a.lane).bike_inside || roads.side(b.lane).bike_inside {
            return None;
        }
        if roads.tracks(a.lane) < 2 || roads.tracks(b.lane) < 2 || (a.side - b.side).abs() < 0.1 {
            return None;
        }
        let (h0, h1) = (
            roads.lane_heading(a.lane, len),
            roads.lane_heading(b.lane, 0.0),
        );
        if wrapped(h1 - h0).abs() > STRAIGHT {
            return None;
        }
        let before = roads.mouth(a.lane);
        // Done well before the junction after, where it may change again.
        let after =
            (roads.mouth_before(b.lane) + SETTLE).min(roads.lane_len[b.lane as usize] * 0.6);
        let (lane, gone) = if arrived {
            (b.lane, before + pos)
        } else {
            (a.lane, before + pos - len)
        };
        let t = (gone / (before + after)).clamp(0.0, 1.0);
        let over = b.side - a.side;
        let side = a.side + over * t * t * (3.0 - 2.0 * t);
        let slope = over * 6.0 * t * (1.0 - t) / (before + after);
        let [x, y, heading] = self.beside_lane(lane, side, pos);
        Some([x, y, heading - slope.atan()])
    }

    /// The line `agent` keeps to on `lane`.
    fn along_track(&self, agent: AgentId, lane: LaneId, track: u8) -> Along {
        if self.agents.state[agent as usize] == AgentState::Walking {
            return self.beside(agent, lane);
        }
        Along::driving(&self.roads, Track::there(&self.roads, lane, track))
    }
}

/// An angle from -π to π.
fn wrapped(angle: f32) -> f32 {
    (angle + PI).rem_euclid(TAU) - PI
}
