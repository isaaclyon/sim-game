//! What a save holds about main roads' second track (ADR 0064), written after the world so the
//! world itself is laid out as in earlier versions.

use serde::{Deserialize, Serialize};

use crate::agents::{AgentId, AgentState};
use crate::check::{Check, ensure};
use crate::road::LaneId;
use crate::world::World;

#[derive(Default, Serialize, Deserialize)]
pub(super) struct Tracks {
    /// Inner queues that hold cars, front first, by lane.
    queues: Vec<(LaneId, Vec<AgentId>)>,
    /// Cars going onto an inner track next.
    next_inner: Vec<AgentId>,
    /// Reservations on an inner track: node, index there, and the tracks left and entered.
    crossings: Vec<(u32, u32, [bool; 2])>,
}

impl World {
    pub(super) fn tracks(&self) -> Tracks {
        let a = &self.agents;
        let queues = self.traffic.inner.iter().enumerate();
        Tracks {
            queues: queues
                .filter(|(_, q)| !q.is_empty())
                .map(|(lane, q)| (lane as LaneId, q.iter().copied().collect()))
                .collect(),
            next_inner: (0..a.len())
                .filter(|&i| a.state[i] == AgentState::Driving && a.next_inner[i])
                .map(|i| i as AgentId)
                .collect(),
            crossings: self.junctions.inner_crossings(),
        }
    }

    /// Puts `tracks` back into a decoded world, before `validate`. The default puts every car
    /// on its outer track, as saves before version 16 had them.
    pub(super) fn restore_tracks(&mut self, tracks: Tracks) -> Check {
        self.traffic.ensure_lanes(self.traffic.queues.len());
        let n = self.agents.len();
        self.agents.inner = vec![false; n];
        self.agents.next_inner = vec![false; n];
        self.agents.way = vec![Default::default(); n];
        self.agents.halt = vec![f32::INFINITY; n];
        self.agents.kerb = vec![false; n];
        for (lane, cars) in tracks.queues {
            let queue = self.traffic.inner.get_mut(lane as usize);
            let queue = queue.filter(|q| q.is_empty()).ok_or("inner tracks")?;
            for car in cars {
                *(self.agents.inner.get_mut(car as usize)).ok_or("inner track cars")? = true;
                queue.push_back(car);
            }
        }
        for car in tracks.next_inner {
            *(self.agents.next_inner.get_mut(car as usize)).ok_or("inner track cars")? = true;
        }
        self.agents.came_inner = vec![false; n];
        ensure(
            self.junctions.restore_crossings(&tracks.crossings),
            "inner track crossings",
        )
    }
}
