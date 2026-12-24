//! Cars going into turn lanes (ADR 0095). One bound that way leaves its track where the turn lane
//! begins, if there is room; otherwise it waits there, in the lane it came along.

use super::World;
use crate::agents::{AgentId, AgentState};
use crate::junction::Turn;
use crate::road::{BAY_TAPER, LaneId};
use crate::traffic::{SPACING, Track, braking};

/// Cars look for room in a turn lane from this far before it, metres: enough to stop from any speed.
const LOOK: f32 = 60.0;
/// A car that goes in leaves riders this much room behind and ahead of it, metres.
const RIDERS_BEHIND: f32 = 6.0;
pub(super) const RIDERS_AHEAD: f32 = 4.0;

impl World {
    /// Moves cars into the turn lanes and holds back those there is no room for. After the bus
    /// halts and crosswalk lines have been worked out, which it adds to.
    pub(super) fn tick_bays(&mut self) {
        for k in 0..self.roads.bay_lanes().len() {
            let lane = self.roads.bay_lanes()[k];
            let [left, right] = self.roads.bays(lane);
            if let Some(bay) = left {
                self.fill_bay(lane, self.roads.tracks(lane) - 1, bay, Turn::Left);
            }
            if let Some(bay) = right {
                self.fill_bay(lane, 0, bay, Turn::Right);
            }
        }
    }

    fn fill_bay(&mut self, lane: LaneId, track: u8, bay: u8, turn: Turn) {
        let (from, bay) = (Track::new(lane, track), Track::new(lane, bay));
        let start = self.roads.bay_from(lane);
        let room = self.roads.bay_room(lane);
        let mut coming = 0;
        let mut i = 0;
        while let Some(&agent) = self.traffic.queue(from).get(i) {
            i += 1;
            let a = agent as usize;
            let pos = self.agents.pos[a];
            if pos < start - LOOK {
                break;
            }
            // Past where it begins: too late, it turns from the lane it is on.
            if pos > start + BAY_TAPER || !self.takes_bay(agent, lane, turn) {
                continue;
            }
            // Those on their way over the junction make room.
            let stays = |&&b: &&AgentId| !self.agents.cleared[b as usize];
            let full = self.traffic.queue(bay).iter().filter(stays).count() + coming >= room;
            // By the time it gets there.
            let due = (start - pos).max(0.0) / self.agents.speed[a].max(1.0);
            let rider = turn == Turn::Right && self.rider_beside(lane, start, due);
            let stops = pos + braking(self.agents.speed[a]);
            let last = self.traffic.queue(bay).back();
            let behind = last.map(|&b| self.agents.pos[b as usize] - SPACING);
            if pos < start {
                if full || rider {
                    self.traffic.stop_at(from, agent, start);
                } else if let Some(line) = behind.filter(|_| coming == 0) {
                    // It goes in behind that one, which is not ahead of it in its own lane.
                    self.traffic.stop_at(from, agent, line.max(stops));
                }
                coming += 1;
                continue;
            }
            // The car before it has to have gone in farther.
            if full || rider || behind.is_some_and(|line| line < pos - 1.0) {
                // Moving or not, or it drives on past and blocks the lane it came along.
                self.traffic.stop_at(from, agent, stops);
                continue;
            }
            i -= 1;
            self.traffic.queue_mut(from).remove(i);
            let halt = self.agents.halt[a];
            self.traffic.enter(bay, pos, agent, &mut self.agents);
            self.agents.halt[a] = halt;
            self.settle_turn(agent);
        }
    }

    /// Whether driving `agent` makes this `turn` at the end of `lane` and nothing before keeps it
    /// at the kerb.
    fn takes_bay(&self, agent: AgentId, lane: LaneId, turn: Turn) -> bool {
        let a = agent as usize;
        !self.agents.cleared[a]
            && !self.agents.halt[a].is_finite()
            && (self.agents.next_lanes(agent)[0])
                .is_some_and(|next| self.junctions.turn(lane, next) == turn)
    }

    /// Whether `agent`, driving on `track`, is still to go into a turn lane: it asks to cross the
    /// junction from there.
    pub(super) fn heads_for_bay(&self, agent: AgentId, track: Track) -> bool {
        if self.roads.bay_lanes().is_empty()
            || !self.roads.has_bay(track.lane)
            || self.agents.pos[agent as usize] > self.roads.bay_from(track.lane) + BAY_TAPER
        {
            return false;
        }
        let [left, right] = self.roads.bays(track.lane);
        let inner = track.index + 1 == self.roads.tracks(track.lane);
        left.is_some() && inner && self.takes_bay(agent, track.lane, Turn::Left)
            || right.is_some() && track.index == 0 && self.takes_bay(agent, track.lane, Turn::Right)
    }

    /// Whether someone rides past where the turn lane on the right of `lane` begins, `at` metres
    /// along, in `due` seconds: cars cross the bike lane there, and give way.
    fn rider_beside(&self, lane: LaneId, at: f32, due: f32) -> bool {
        if !self.roads.side(lane).bike_lane {
            return false;
        }
        let near = at - RIDERS_BEHIND..at + RIDERS_AHEAD;
        self.walking.iter().any(|&w| {
            let a = w as usize;
            self.agents.lane[a] == lane
                && self.agents.state[a] == AgentState::Walking
                && near.contains(&(self.agents.pos[a] + due * self.agents.speed[a]))
                && (self.agents.citizen[a]).is_some_and(|c| self.citizens.bike_out[c as usize])
        })
    }

    /// How far across from its track to the turn lane a car on `lane` is, 0 to 1.
    pub(super) fn toward_bay(&self, lane: LaneId, pos: f32) -> f32 {
        let t = ((pos - self.roads.bay_from(lane)) / BAY_TAPER).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }
}
