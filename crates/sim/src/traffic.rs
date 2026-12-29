//! Lane-queue traffic.
//!
//! Each lane keeps its vehicles ordered front to back, and a vehicle only looks at the one
//! directly ahead. A tick is O(vehicles) with no spatial queries or collision checks, and jams
//! still emerge because a full lane refuses new entries.
//!
//! A `LaneId` is one direction of a road. That direction may have up to four queues side by
//! side, its tracks (ADR 0064, 0089), and turn lanes near its end (ADR 0095); a car keeps its track until the junction ahead.

mod join;
mod lost;
mod track;

#[cfg(test)]
mod tests;

pub use track::Track;

use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

use crate::agents::{AgentId, Agents};
use crate::road::{LaneId, MAX_TRACKS, RoadNetwork};

/// Front-to-front distance between queued cars, metres. Car length plus a safety gap.
pub const SPACING: f32 = 7.0;
/// Acceleration, m/s².
pub const ACCEL: f32 = 3.0;
/// How hard drivers choose to brake, m/s². They look far enough ahead never to need more, unless
/// someone pulls out in front of them.
pub const BRAKE: f32 = 3.5;
/// A car asks the junction ahead for permission this long before it would have to start braking
/// for the stop line, seconds, so it can keep its speed through when the way is clear.
pub const LOOKAHEAD_S: f32 = 0.4;
/// Farther than anyone needs to brake from the highest speed limit, metres.
const SIGHT: f32 = 70.0;
/// A stopped car does not bother to close a gap smaller than this, metres.
const CLOSE: f32 = 0.05;

type Queue = VecDeque<AgentId>;

#[derive(Default, Serialize, Deserialize)]
pub struct Traffic {
    /// Every lane has a kerb queue, front vehicle first. It is part of the original save layout.
    queues: Vec<Queue>,
    /// Per lane, allocate only up to the innermost track a car has used. Most streets need
    /// none of the five possible extra queues. Saved after the world (`persist::tracks`).
    #[serde(skip)]
    more: Vec<Vec<Queue>>,
    /// Per lane and track, how many cars at the front stand still behind a first car that may not
    /// go. They are skipped until it may, or one leaves the queue. Derived: safe to forget.
    #[serde(skip)]
    still: Vec<[u32; MAX_TRACKS]>,
    /// Per lane, whether a bus on it stops partway (ADR 0069), and which lanes those are.
    /// Worked out every tick.
    #[serde(skip)]
    halting: Vec<bool>,
    #[serde(skip)]
    halts: Vec<LaneId>,
    /// Nearest mid-block stop line per vehicle this tick. Never reused as a bus halt:
    /// crossing a signal does not end a leg of the route.
    #[serde(skip)]
    lines: std::collections::BTreeMap<AgentId, f32>,
    /// Scratch reused between ticks.
    #[serde(skip)]
    exits: Vec<Track>,
}

impl Traffic {
    pub(crate) fn lane_count(&self) -> usize {
        self.queues.len()
    }

    pub fn ensure_lanes(&mut self, lane_count: usize) {
        let lanes = lane_count.max(self.lane_count());
        self.queues.resize_with(lanes, Queue::new);
        self.more.resize_with(lanes, Vec::new);
        self.still.resize(lanes, [0; MAX_TRACKS]);
        self.halting.resize(lanes, false);
    }

    /// A red light or a queue across the box. The same car may see several crossings.
    pub(crate) fn stop_at(&mut self, track: Track, id: AgentId, line: f32) {
        self.mark_halt(track.lane);
        self.wake(track);
        self.lines
            .entry(id)
            .and_modify(|p| *p = p.min(line))
            .or_insert(line);
    }

    /// A temporary line must not grant an early reservation at the next junction.
    pub(crate) fn at_crosswalk(&self, id: AgentId) -> bool {
        self.lines.contains_key(&id)
    }

    /// Reset bus halts and crosswalk lines before working them out again.
    pub(crate) fn clear_halts(&mut self) {
        self.lines.clear();
        for lane in self.halts.drain(..) {
            self.halting[lane as usize] = false;
        }
    }

    /// A bus on `lane` stops at its `Agents::halt`.
    pub(crate) fn mark_halt(&mut self, lane: LaneId) {
        self.halting[lane as usize] = true;
        self.halts.push(lane);
    }

    /// Looks at every car on `track` again next tick: one standing there drives on.
    pub(crate) fn wake(&mut self, track: Track) {
        self.still[track.lane as usize][track.index as usize] = 0;
    }

    /// Looks at every car again next tick, after lanes or cars changed under them.
    pub fn wake_all(&mut self) {
        self.still.fill([0; MAX_TRACKS]);
    }

    pub fn queue(&self, track: Track) -> &Queue {
        static EMPTY: Queue = Queue::new();
        let lane = track.lane as usize;
        match track.index {
            0 => &self.queues[lane],
            index => self.more[lane].get(index as usize - 1).unwrap_or(&EMPTY),
        }
    }

    /// For taking cars off `track`; `enter` puts them on.
    pub fn queue_mut(&mut self, track: Track) -> &mut Queue {
        self.still[track.lane as usize][track.index as usize] = 0;
        self.side_mut(track)
    }

    fn side_mut(&mut self, track: Track) -> &mut Queue {
        let lane = track.lane as usize;
        let index = track.index as usize;
        if index == 0 {
            return &mut self.queues[lane];
        }
        let inner = &mut self.more[lane];
        if inner.len() < index {
            assert!(index < MAX_TRACKS);
            // Most multi-track lanes have just one inner queue, not Vec's initial four.
            inner.reserve_exact(index - inner.len());
            inner.resize_with(index, Queue::new);
        }
        &mut inner[index - 1]
    }

    fn lane_queues(&self, lane: usize) -> impl Iterator<Item = &Queue> {
        self.queues
            .get(lane)
            .into_iter()
            .chain(self.more.get(lane).into_iter().flatten())
    }

    /// Every car on `lane`, the kerb track's first; none for a lane without queues yet.
    pub fn cars(&self, lane: LaneId) -> impl Iterator<Item = AgentId> + '_ {
        self.lane_queues(lane as usize).flatten().copied()
    }

    /// All nonempty queues in lane and track order, including tracks just removed by an edit.
    pub(crate) fn occupied(&self) -> impl Iterator<Item = (Track, &Queue)> {
        (0..self.lane_count()).flat_map(|lane| {
            self.lane_queues(lane)
                .enumerate()
                .filter_map(move |(index, q)| {
                    (!q.is_empty()).then_some((Track::new(lane as LaneId, index as u8), q))
                })
        })
    }

    /// The cars on `lane` in the tracks a car takes to drive through or, if `kerb`, a bus.
    pub fn sharing<'a>(
        &'a self,
        net: &RoadNetwork,
        lane: LaneId,
        kerb: bool,
    ) -> impl Iterator<Item = AgentId> + use<'a> {
        (net.main_tracks(lane, kerb))
            .flat_map(move |index| self.queue(Track::new(lane, index)).iter().copied())
    }

    /// Takes driving `agent` off its lane, wherever it is in the queue.
    pub fn remove(&mut self, agent: AgentId, agents: &Agents) {
        self.queue_mut(agents.track(agent)).retain(|&b| b != agent);
    }

    /// True if a vehicle can start on `track` at `entry` without overlapping the last one.
    pub fn has_room(&self, track: Track, entry: f32, agents: &Agents) -> bool {
        match self.queue(track).back() {
            None => true,
            Some(&last) => agents.pos[last as usize] >= entry + SPACING,
        }
    }

    /// Puts `agent` on `track`, `pos` metres from its start, keeping its current speed. The
    /// caller settles its next turn (`World::settle_entered`).
    pub fn enter(&mut self, track: Track, pos: f32, agent: AgentId, agents: &mut Agents) {
        agents.put_on(track, pos, agent);
        // At the back, so the cars standing still in front are none the wiser.
        self.side_mut(track).push_back(agent);
    }

    /// Index in `track`'s queue of the first vehicle not yet cleared through the junction ahead.
    /// Cleared vehicles are always a prefix of the queue: only this one may ask, and a cleared
    /// vehicle stays cleared until it leaves the lane.
    pub fn first_waiting(&self, track: Track, agents: &Agents) -> Option<usize> {
        self.queue(track)
            .iter()
            .position(|&b| !agents.cleared[b as usize])
    }

    /// The vehicle `first_waiting` points at.
    pub fn waiting(&self, track: Track, agents: &Agents) -> Option<AgentId> {
        self.first_waiting(track, agents)
            .map(|k| self.queue(track)[k])
    }

    /// True if `agent`, not cleared, is close enough to `lane`'s stop line to ask the junction:
    /// `LOOKAHEAD_S` before it would have to brake, so it can keep its speed through.
    pub fn wants_to_ask(
        net: &RoadNetwork,
        agents: &Agents,
        stop: &[f32],
        lane: LaneId,
        agent: AgentId,
    ) -> bool {
        let (a, l) = (agent as usize, lane as usize);
        let ask_from = if stop[l] < net.lane_len[l] {
            stop[l] - (braking(agents.speed[a]) + agents.speed[a] * LOOKAHEAD_S).max(0.5)
        } else {
            stop[l]
        };
        agents.pos[a] >= ask_from
    }

    /// Moves every vehicle forward and returns tracks where the front vehicle reached the end, or
    /// the first vehicle not yet cleared is about to reach the `stop` line. The caller decides
    /// what happens next (cross, next lane, arrival, or waiting).
    pub fn advance(
        &mut self,
        net: &RoadNetwork,
        agents: &mut Agents,
        stop: &[f32],
        dt: f32,
    ) -> Vec<Track> {
        let mut exits = std::mem::take(&mut self.exits);
        exits.clear();
        for lane in 0..self.queues.len() {
            for track in Track::of(net, lane as LaneId) {
                let index = track.index as usize;
                let mut still = self.still[lane][index];
                if self.advance_queue(track, net, agents, stop, dt, &mut still) {
                    exits.push(track);
                }
                self.still[lane][index] = still;
            }
        }
        exits
    }

    /// Hands the buffer from `advance` back so its allocation is reused next tick.
    pub fn recycle_exits(&mut self, exits: Vec<Track>) {
        self.exits = exits;
    }
}

impl Traffic {
    /// Internal consistency of loaded lane queues (ADR 0033).
    pub(crate) fn check(&self, lanes: usize, agents: usize) -> crate::check::Check {
        crate::check::ensure(self.lane_count() <= lanes, "lane queues")?;
        let queued = self.occupied().flat_map(|(_, queue)| queue);
        crate::check::below(queued, agents, "queued agents")
    }
}

/// Whether agent `a` is on the last lane of its route.
fn last_lane(agents: &Agents, a: usize) -> bool {
    agents.path_idx[a] as usize + 1 == agents.path[a].len()
}

/// Distance a car needs to stop from `speed`, metres.
pub(crate) fn braking(speed: f32) -> f32 {
    speed * speed / (2.0 * BRAKE)
}

/// The fastest a car may go this tick and still stop in time by braking at `BRAKE`. `room` is
/// the square of the speed it could brake from in the space it has: `2 * BRAKE * gap`, plus the
/// square of the speed of whatever is there.
fn safe_speed(room: f32, dt: f32) -> f32 {
    let step = BRAKE * dt;
    (step * step + room).max(0.0).sqrt() - step
}

impl Traffic {
    /// Moves the cars of one queue one tick, front first. True if its front car is ready to
    /// leave the lane or stands waiting to, or its first car not yet cleared should ask to cross.
    #[inline]
    #[allow(clippy::too_many_arguments)] // One tick's inputs, then the queue's sleeping cars.
    fn advance_queue(
        &self,
        track: Track,
        net: &RoadNetwork,
        agents: &mut Agents,
        stop: &[f32],
        dt: f32,
        still: &mut u32,
    ) -> bool {
        let queue = self.queue(track);
        let Some(&front) = queue.front() else {
            return false;
        };
        let f = front as usize;
        let lane = track.lane as usize;
        let limit = net.track_speed(track.lane, track.index);
        let (len, stop_at) = (net.lane_len[lane], stop[lane]);
        // Only a car on its way to the next lane has a curve to slow for: a cleared one, or any
        // where no junction holds them.
        let junction = stop_at < len;
        // How far from the end cars start to think about the curve there, however slow it is.
        let halting = self.halting[lane];
        let bend_from = net.mouth(track.lane) + 2.0 * limit * dt + 1.0;
        // Position and speed of whatever the next car must stay behind.
        let mut ahead = (f32::INFINITY, 0.0);
        let per_s = 1.0 / dt;
        let mut asker = None;
        if agents.cleared[f] || !junction {
            *still = 0;
            // Too far from the end to mind what is past it.
            if len - agents.pos[f] < SIGHT {
                ahead = self.beyond(front, len, net, agents);
            }
        } else if *still > 0 {
            asker = Some(front);
            let last = queue[*still as usize - 1] as usize;
            ahead = (agents.pos[last] - SPACING, 0.0);
        }
        let skipped = *still as usize;
        let mut all_still = junction && !agents.cleared[f];
        for &agent in queue.range(skipped..) {
            let a = agent as usize;
            let (old, speed) = (agents.pos[a], agents.speed[a]);
            let cleared = asker.is_none() && agents.cleared[a];
            if !cleared && asker.is_none() {
                asker = Some(agent);
            }
            let mut line = if cleared || !junction {
                f32::INFINITY
            } else {
                (stop_at - old).max(0.0)
            };
            let mut line_at = stop_at;
            if halting {
                let bus = if last_lane(agents, a) {
                    agents.halt[a]
                } else {
                    f32::INFINITY
                };
                let halt = self
                    .lines
                    .get(&agent)
                    .copied()
                    .unwrap_or(f32::INFINITY)
                    .min(bus);
                // A red light can release a stationary leader even though the junction
                // ahead did not change. Never sleep through that release.
                if halt < line_at.min(len) {
                    all_still = false;
                    line_at = halt;
                    line = (line_at - old).max(0.);
                }
            }
            let gap = ahead.0 - old;
            // Stopped at the line or behind something stopped: most of a jam, and nothing to
            // work out.
            if speed == 0.0 && (line == 0.0 || (gap <= CLOSE && ahead.1 == 0.0)) {
                ahead = (old - SPACING, 0.0);
                *still += u32::from(all_still);
                continue;
            }
            all_still = false;
            // The tightest of what it must slow for: the car ahead, then the stop line, then the
            // curve. One square root covers all three.
            let mut room = 2.0 * BRAKE * gap + ahead.1 * ahead.1;
            let mut reach = gap;
            if line < SIGHT {
                // Nobody creeps past the stop line without being cleared.
                room = room.min(2.0 * BRAKE * line);
                reach = reach.min(line);
            }
            let mut end = len;
            if (cleared || !junction) && len - old < bend_from + braking(speed) {
                let way = agents.way[a];
                // On the curve it only keeps to the curve's speed, however fast it came in.
                let step = BRAKE * dt;
                let keep = way.speed * way.speed + 2.0 * step * way.speed;
                room = room.min(2.0 * BRAKE * (way.from - old).max(0.0) + keep);
                if cleared || way.open {
                    end = f32::INFINITY;
                }
            }
            let top = (speed + ACCEL * dt).min(limit).min(safe_speed(room, dt));
            let mut new = (old + (top * dt).min(reach).max(0.0)).min(end);
            // Braking closes in on the line ever slower; its wait starts once it is there.
            if line < SIGHT && line_at - new < 0.01 {
                new = new.max(line_at);
            }
            agents.pos[a] = new;
            agents.speed[a] = (new - old) * per_s;
            // As it was before this tick (Krauss): the next car need not wait for the sums above.
            ahead = (old - SPACING, speed);
        }
        let leaves = (agents.cleared[f] || !junction) && {
            let way = agents.way[f];
            agents.pos[f] >= way.end.min(len)
                || (agents.speed[f] == 0.0
                    && (agents.cleared[f] || way.open)
                    && !self.at_crosswalk(front))
        };
        leaves
            || agents.pos[f] >= len
            || asker.is_some_and(|b| Self::wants_to_ask(net, agents, stop, track.lane, b))
    }

    /// Where `front`, the first car on its lane of `len` metres, must stay behind, and how fast
    /// that is moving: the last car on the lane it drives onto next, if it may.
    fn beyond(&self, front: AgentId, len: f32, net: &RoadNetwork, agents: &Agents) -> (f32, f32) {
        let f = front as usize;
        let way = agents.way[f];
        let next = agents.next_lanes(front)[0];
        let Some(lane) = next.filter(|_| agents.cleared[f] || way.open) else {
            return (f32::INFINITY, 0.0);
        };
        let onto = Track::within(net, lane, agents.next_track[f]);
        match self.queue(onto).back() {
            Some(&last) if last != front => {
                let l = last as usize;
                let end = way.end.min(len);
                let at = end + agents.pos[l] - way.entry - SPACING;
                (at, agents.speed[l])
            }
            _ => (f32::INFINITY, 0.0),
        }
    }
}
