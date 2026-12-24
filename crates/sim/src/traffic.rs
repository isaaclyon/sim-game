//! Lane-queue traffic.
//!
//! Each lane keeps its vehicles ordered front to back, and a vehicle only looks at the one
//! directly ahead. A tick is O(vehicles) with no spatial queries or collision checks, and jams
//! still emerge because a full lane refuses new entries.
//!
//! A `LaneId` is one direction of a road. That direction may have up to four queues side by
//! side, its tracks (ADR 0064, 0089); a car keeps its track until the junction ahead.

mod join;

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

/// One queue of cars: a lane's track 0 beside the kerb, or one further in. Ordered by lane, then
/// from the kerb inward.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Track {
    pub lane: LaneId,
    pub index: u8,
}

impl Track {
    pub fn new(lane: LaneId, index: u8) -> Self {
        Self { lane, index }
    }

    /// The one beside the kerb, which every lane has.
    pub fn kerb(lane: LaneId) -> Self {
        Self::new(lane, 0)
    }

    /// The same for a car that is on it, maybe in a turn lane.
    pub(crate) fn there(net: &RoadNetwork, lane: LaneId, index: u8) -> Self {
        if index < net.queues(lane) {
            Self::new(lane, index)
        } else {
            Self::within(net, lane, index)
        }
    }

    /// Track `index` of `lane` for a car driving onto it, or its innermost if the road has lost
    /// that one since.
    pub fn within(net: &RoadNetwork, lane: LaneId, index: u8) -> Self {
        Self::new(lane, index.min(net.tracks(lane) - 1))
    }

    /// Every queue of `lane`: its tracks from the kerb inward, then its turn lanes (ADR 0095).
    pub fn of(net: &RoadNetwork, lane: LaneId) -> impl ExactSizeIterator<Item = Self> + use<> {
        (0..net.queues(lane)).map(move |index| Self::new(lane, index))
    }

    /// The tracks of `lane` that a car may drive onto or, if `kerb`, a bus or fire truck: on a
    /// road with bus lanes each has its own (ADR 0077).
    pub fn open_to(
        net: &RoadNetwork,
        lane: LaneId,
        kerb: bool,
    ) -> impl DoubleEndedIterator<Item = Self> + ExactSizeIterator + use<> {
        net.open_tracks(lane, kerb)
            .map(move |index| Self::new(lane, index))
    }
}

#[derive(Default, Serialize, Deserialize)]
pub struct Traffic {
    /// Per lane, the cars on its kerb track, front vehicle first.
    pub queues: Vec<VecDeque<AgentId>>,
    /// The same for the tracks from 1 inward. Saved after the world (`persist::tracks`).
    #[serde(skip)]
    more: [Vec<VecDeque<AgentId>>; MAX_TRACKS - 1],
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
    pub fn ensure_lanes(&mut self, lane_count: usize) {
        if self.queues.len() < lane_count {
            self.queues.resize_with(lane_count, VecDeque::new);
        }
        for queues in &mut self.more {
            queues.resize_with(self.queues.len(), VecDeque::new);
        }
        self.still.resize(self.queues.len(), [0; MAX_TRACKS]);
        self.halting.resize(self.queues.len(), false);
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

    pub fn queue(&self, track: Track) -> &VecDeque<AgentId> {
        let lane = track.lane as usize;
        let side = match track.index {
            0 => &self.queues,
            index => &self.more[index as usize - 1],
        };
        &side[lane]
    }

    /// For taking cars off `track`; `enter` puts them on.
    pub fn queue_mut(&mut self, track: Track) -> &mut VecDeque<AgentId> {
        self.still[track.lane as usize][track.index as usize] = 0;
        self.side_mut(track)
    }

    fn side_mut(&mut self, track: Track) -> &mut VecDeque<AgentId> {
        let lane = track.lane as usize;
        let side = match track.index {
            0 => &mut self.queues,
            index => &mut self.more[index as usize - 1],
        };
        &mut side[lane]
    }

    /// Every car on `lane`, the kerb track's first; none for a lane without queues yet.
    pub fn cars(&self, lane: LaneId) -> impl Iterator<Item = AgentId> + '_ {
        let lane = lane as usize;
        (std::iter::once(&self.queues).chain(&self.more))
            .filter_map(move |side| side.get(lane))
            .flatten()
            .copied()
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

    /// Moves cars off tracks that a class change took away (ADR 0048), onto the innermost one
    /// left: the queues become one, cars already cleared to cross first, then by position. Cars that overlap
    /// wait until there is space.
    pub fn merge_lost_tracks(&mut self, net: &RoadNetwork, agents: &mut Agents) {
        let mut lost = Vec::new();
        for (k, queues) in self.more.iter().enumerate() {
            for (lane, queue) in queues.iter().enumerate() {
                let track = Track::new(lane as LaneId, k as u8 + 1);
                if track.index < net.tracks(track.lane) {
                    continue;
                }
                // A turn lane may begin elsewhere now, or be on the other side.
                let from = net.bay_from(track.lane);
                let there = |&a: &AgentId| agents.pos[a as usize] >= from;
                if track.index >= net.queues(track.lane) || !queue.iter().all(there) {
                    lost.push(track);
                }
            }
        }
        for track in lost {
            let cars = std::mem::take(self.queue_mut(track));
            if cars.is_empty() {
                continue;
            }
            let left = Track::within(net, track.lane, track.index);
            for &agent in &cars {
                agents.on_track[agent as usize] = left.index;
            }
            let queue = self.queue_mut(left);
            queue.extend(cars);
            queue.make_contiguous().sort_by(|&a, &b| {
                let (a, b) = (a as usize, b as usize);
                (agents.cleared[b].cmp(&agents.cleared[a]))
                    .then(agents.pos[b].total_cmp(&agents.pos[a]))
            });
        }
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
        crate::check::ensure(
            self.queues.len() <= lanes && self.more.iter().all(|q| q.len() == self.queues.len()),
            "lane queues",
        )?;
        let queued = (self.queues.iter())
            .chain(self.more.iter().flatten())
            .flatten();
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
