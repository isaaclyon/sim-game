//! What a save holds about the tracks past the kerb's (ADR 0064, 0091), written after the world so
//! the world itself is laid out as in earlier versions.

use serde::{Deserialize, Serialize};

use crate::agents::{AgentId, AgentState};
use crate::check::{Check, ensure};
use crate::road::{LaneId, MAX_TRACKS};
use crate::traffic::Track;
use crate::world::World;

#[derive(Default, Serialize, Deserialize)]
pub(super) struct Tracks {
    /// Queues that hold cars, front first, by lane and track.
    queues: Vec<(LaneId, u8, Vec<AgentId>)>,
    /// Cars going onto one of these tracks next, and which.
    next: Vec<(AgentId, u8)>,
    /// Reservations that leave or enter one: node, index there, and the two tracks.
    crossings: Vec<(u32, u32, [u8; 2])>,
}

/// The same in versions 16 to 28, when track 1 was the only one past the kerb's.
#[derive(Deserialize)]
pub(super) struct TwoTracks {
    queues: Vec<(LaneId, Vec<AgentId>)>,
    next_inner: Vec<AgentId>,
    crossings: Vec<(u32, u32, [bool; 2])>,
}

impl From<TwoTracks> for Tracks {
    fn from(old: TwoTracks) -> Self {
        let queues = old.queues.into_iter().map(|(lane, cars)| (lane, 1, cars));
        let crossings = old.crossings.into_iter();
        Tracks {
            queues: queues.collect(),
            next: old.next_inner.into_iter().map(|car| (car, 1)).collect(),
            crossings: crossings
                .map(|(n, k, inner)| (n, k, inner.map(u8::from)))
                .collect(),
        }
    }
}

impl World {
    pub(super) fn tracks(&self) -> Tracks {
        let a = &self.agents;
        let mut queues = Vec::new();
        for lane in 0..self.traffic.queues.len() as LaneId {
            for index in 1..MAX_TRACKS as u8 {
                let queue = self.traffic.queue(Track::new(lane, index));
                if !queue.is_empty() {
                    queues.push((lane, index, queue.iter().copied().collect()));
                }
            }
        }
        Tracks {
            queues,
            next: (0..a.len())
                .filter(|&i| a.state[i] == AgentState::Driving && a.next_track[i] > 0)
                .map(|i| (i as AgentId, a.next_track[i]))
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
        self.agents.inner = vec![false; n];
        let inner = |index: u8| (1..MAX_TRACKS as u8).contains(&index);
        for (lane, index, cars) in tracks.queues {
            let known = (lane as usize) < self.traffic.queues.len() && inner(index);
            ensure(known, "inner tracks")?;
            let queue = self.traffic.queue_mut(Track::new(lane, index));
            ensure(queue.is_empty(), "inner tracks")?;
            for car in cars {
                *(self.agents.on_track.get_mut(car as usize)).ok_or("inner track cars")? = index;
                queue.push_back(car);
            }
        }
        for (car, index) in tracks.next {
            ensure(inner(index), "inner track cars")?;
            *(self.agents.next_track.get_mut(car as usize)).ok_or("inner track cars")? = index;
        }
        self.agents.came_track = vec![0; n];
        ensure(
            self.junctions.restore_crossings(&tracks.crossings),
            "inner track crossings",
        )
    }
}
