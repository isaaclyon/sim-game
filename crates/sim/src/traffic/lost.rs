//! Cars on tracks and turn lanes that a change to the roads took away.

use super::{Track, Traffic};
use crate::agents::{AgentId, Agents};
use crate::junction::{Turn, next_lane};
use crate::road::{LaneId, RoadNetwork};

/// Which way `agent` turns at the end of `lane`; None if its trip ends there.
fn turn(net: &RoadNetwork, agents: &Agents, lane: LaneId, agent: AgentId) -> Option<Turn> {
    let arriving = net.lane_heading(lane, net.lane_len[lane as usize]);
    next_lane(agents, agent).map(|to| Turn::between(arriving, net.lane_heading(to, 0.0)))
}

impl Traffic {
    fn there(net: &RoadNetwork, track: Track) -> bool {
        track.index < net.tracks(track.lane) || net.bays(track.lane).contains(&Some(track.index))
    }

    /// Whether every queue is on a track or turn lane there is.
    pub(crate) fn fits(&self, net: &RoadNetwork) -> bool {
        self.more.iter().enumerate().all(|(k, queues)| {
            queues.iter().enumerate().all(|(lane, q)| {
                q.is_empty() || Self::there(net, Track::new(lane as LaneId, k as u8 + 1))
            })
        })
    }

    /// Moves cars off tracks that a class change took away (ADR 0048), onto the innermost one
    /// left, or from a turn lane to the kerb if they turn right: the queues become one, cars
    /// already cleared to cross first, then by position. Cars that overlap wait until there is
    /// space.
    pub fn merge_lost_tracks(&mut self, net: &RoadNetwork, agents: &mut Agents) {
        let mut lost = Vec::new();
        for (k, queues) in self.more.iter().enumerate() {
            for (lane, queue) in queues.iter().enumerate() {
                let track = Track::new(lane as LaneId, k as u8 + 1);
                if track.index < net.tracks(track.lane) || queue.is_empty() {
                    continue;
                }
                // A turn lane may begin elsewhere now, or be on the other side.
                let from = net.bay_from(track.lane);
                let [left, _] = net.bays(track.lane);
                let hand = if left == Some(track.index) {
                    Turn::Left
                } else {
                    Turn::Right
                };
                let there = |&a: &AgentId| {
                    agents.pos[a as usize] >= from
                        && (agents.cleared[a as usize]
                            || turn(net, agents, track.lane, a) == Some(hand))
                };
                if !Self::there(net, track) || !queue.iter().all(there) {
                    lost.push(track);
                }
            }
        }
        for track in lost {
            let cars = std::mem::take(self.queue_mut(track));
            let innermost = Track::within(net, track.lane, track.index);
            for &agent in &cars {
                let right = turn(net, agents, track.lane, agent) == Some(Turn::Right);
                let index = if right { 0 } else { innermost.index };
                agents.on_track[agent as usize] = index;
                self.queue_mut(Track::new(track.lane, index))
                    .push_back(agent);
            }
            for index in [0, innermost.index] {
                let queue = self.queue_mut(Track::new(track.lane, index));
                queue.make_contiguous().sort_by(|&a, &b| {
                    let (a, b) = (a as usize, b as usize);
                    (agents.cleared[b].cmp(&agents.cleared[a]))
                        .then(agents.pos[b].total_cmp(&agents.pos[a]))
                });
            }
        }
    }
}
