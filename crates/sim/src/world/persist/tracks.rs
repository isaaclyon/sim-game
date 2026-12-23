//! What a save holds about main roads' second track, track 1 (ADR 0064), written after the world so the
//! world itself is laid out as in earlier versions.

use serde::{Deserialize, Serialize};

use crate::agents::{AgentId, AgentState};
use crate::check::{Check, ensure};
use crate::road::LaneId;
use crate::traffic::Track;
use crate::world::World;

#[derive(Default, Serialize, Deserialize)]
pub(super) struct Tracks {
    /// Queues of track 1 that hold cars, front first, by lane.
    queues: Vec<(LaneId, Vec<AgentId>)>,
    /// Cars going onto track 1 next.
    next_inner: Vec<AgentId>,
    /// Reservations that leave or enter track 1: node, index there, and whether each of them is.
    crossings: Vec<(u32, u32, [bool; 2])>,
}

impl World {
    pub(super) fn tracks(&self) -> Tracks {
        let a = &self.agents;
        let queues = (0..self.traffic.queues.len() as LaneId)
            .map(|lane| (lane, self.traffic.queue(Track::new(lane, 1))));
        Tracks {
            queues: queues
                .filter(|(_, q)| !q.is_empty())
                .map(|(lane, q)| (lane, q.iter().copied().collect()))
                .collect(),
            next_inner: (0..a.len())
                .filter(|&i| a.state[i] == AgentState::Driving && a.next_track[i] > 0)
                .map(|i| i as AgentId)
                .collect(),
            crossings: self.junctions.inner_crossings(),
        }
    }

    /// Puts `tracks` back into a decoded world, before `validate`. The default puts every car
    /// on its kerb track, as saves before version 16 had them.
    pub(super) fn restore_tracks(&mut self, tracks: Tracks) -> Check {
        self.traffic.ensure_lanes(self.traffic.queues.len());
        let n = self.agents.len();
        self.agents.on_track = vec![0; n];
        self.agents.next_track = vec![0; n];
        self.agents.way = vec![Default::default(); n];
        self.agents.halt = vec![f32::INFINITY; n];
        self.agents.kerb = vec![false; n];
        for (lane, cars) in tracks.queues {
            ensure((lane as usize) < self.traffic.queues.len(), "inner tracks")?;
            let queue = self.traffic.queue_mut(Track::new(lane, 1));
            ensure(queue.is_empty(), "inner tracks")?;
            for car in cars {
                *(self.agents.on_track.get_mut(car as usize)).ok_or("inner track cars")? = 1;
                queue.push_back(car);
            }
        }
        for car in tracks.next_inner {
            *(self.agents.next_track.get_mut(car as usize)).ok_or("inner track cars")? = 1;
        }
        self.agents.came_track = vec![0; n];
        ensure(
            self.junctions.restore_crossings(&tracks.crossings),
            "inner track crossings",
        )
    }
}
