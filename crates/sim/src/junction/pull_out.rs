//! Pulling out beside a junction: a trip that starts here may not take the room a car crossing the
//! junction was promised (ADR 0009), and takes turns with those that wait for some.

use super::{Control, Junctions, Light, next_lane, reverse};
use crate::agents::Agents;
use crate::road::RoadNetwork;
use crate::traffic::{Track, Traffic};

impl Junctions {
    /// Whether a car may start its trip at the beginning of `track`, as far as the junction there
    /// is concerned.
    pub(crate) fn may_pull_out(
        &self,
        net: &RoadNetwork,
        traffic: &Traffic,
        agents: &Agents,
        track: Track,
        dt: f32,
    ) -> bool {
        let node = net.lane_from[track.lane as usize];
        if net.is_joint(node) {
            return true;
        }
        let arriving =
            || (net.out_lanes(node).iter()).flat_map(|&out| Track::of(net, reverse(out)));
        // Every car cleared to cross holds a reservation, and most tracks have none.
        let reserved = (self.crossings[node as usize].iter()).any(|c| c.ends()[1] == track);
        let promised: usize = arriving()
            .filter(|_| reserved)
            .map(|from| {
                (traffic.queue(from).iter().map(|&b| (b, b as usize)))
                    .take_while(|&(_, b)| agents.cleared[b])
                    .filter(|&(id, b)| {
                        next_lane(agents, id) == Some(track.lane)
                            && agents.next_track[b] == track.index
                    })
                    .count()
            })
            .sum();
        if promised > 0 && !self.exit_clear_for(net, traffic, agents, track, promised) {
            return false;
        }
        // The last one in also started here: now it is the turn of a car at its line, if there is
        // not room for both.
        let started = |&b: &u32| agents.path_idx[b as usize] == 0;
        if !traffic.queue(track).back().is_some_and(started)
            || self.exit_clear_for(net, traffic, agents, track, promised + 1)
        {
            return true;
        }
        !arriving().any(|from| {
            traffic.waiting(from, agents).is_some_and(|b| {
                agents.stuck_ticks[b as usize] > 0
                    && next_lane(agents, b) == Some(track.lane)
                    && self.next_track(net, traffic, agents, b, dt) == Some(track)
                    && (self.control[node as usize] != Control::Signal
                        || self.light(node, from.lane, self.turn(from.lane, track.lane))
                            != Light::Red)
            })
        })
    }
}
