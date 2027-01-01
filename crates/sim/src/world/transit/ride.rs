//! People on buses (ADR 0069): choosing one, walking to the stop, waiting, riding, and walking
//! on from where they get off.

use super::{BUS_SEATS, LineId, Ride, StopId};
use crate::agents::AgentState;
use crate::building::BuildingId;
use crate::citizen::{Activity, CitizenId};
use crate::geometry::{Point, dist};
use crate::world::World;
use crate::world::rail::Halt;

/// How far people walk to a stop, or from one, in a straight line, metres.
const STOP_WALK: f32 = 350.0;
/// A walk that short takes this much longer than the straight line: round the corner and over the road.
const STOP_DETOUR: f32 = 1.5;
/// People give up on a bus after waiting this long, seconds, and stay off buses for a day.
const WAIT_LIMIT_S: f32 = 900.0;
const SHUN_DAYS: f32 = 1.0;
/// Platforms of one line this near each other serve its two ways, metres.
pub(super) const FACING_M: f32 = 15.0;

/// The stop of one running line nearest a place.
#[derive(Clone, Copy, Debug)]
pub(in crate::world) struct Near {
    line: LineId,
    stop: StopId,
    metres: f32,
}

impl World {
    /// The nearest stop of each running line within a walk of `b`.
    pub(in crate::world) fn stops_near(&self, b: BuildingId) -> Vec<Near> {
        let t = &self.transit;
        if t.lines.is_empty() {
            return Vec::new();
        }
        let from = self.building_front(b);
        let running = (0..t.lines.len()).filter(|&l| matches!(t.loops.get(l), Some(Some(_))));
        running
            .filter_map(|l| self.nearest_stop(l as LineId, from))
            .collect()
    }

    fn nearest_stop(&self, line: LineId, from: Point) -> Option<Near> {
        let t = &self.transit;
        (t.lines[line as usize].iter())
            .filter(|&&s| !t.via[s as usize] && t.at[s as usize].is_some())
            .map(|&stop| Near {
                line,
                stop,
                metres: dist(t.point(stop), from),
            })
            .filter(|n| n.metres <= STOP_WALK)
            .min_by(|a, b| a.metres.total_cmp(&b.metres))
    }

    /// `near`, and the platform of its line for the other way if one faces it.
    fn both_ways(&self, near: Near, from: Point) -> impl Iterator<Item = Near> {
        let t = &self.transit;
        let there = t.point(near.stop);
        let facing = |&&s: &&StopId| {
            t.inner[s as usize] && s != near.stop && dist(t.point(s), there) < FACING_M
        };
        let twin = (t.lines[near.line as usize].iter().find(facing)).map(|&stop| Near {
            stop,
            metres: dist(t.point(stop), from),
            ..near
        });
        std::iter::once(near).chain(twin)
    }

    /// Whether a bus from one of the stops `near` goes to within a walk of `b`.
    pub(in crate::world) fn bus_serves(&self, near: &[Near], b: BuildingId) -> bool {
        let to = self.building_front(b);
        (near.iter()).any(|n| {
            self.nearest_stop(n.line, to)
                .is_some_and(|t| t.stop != n.stop)
        })
    }

    /// The quickest ride from where citizen `c` is to `to` and how long it all takes, seconds:
    /// both walks, the wait for a bus with room, and the ride (ADR 0072). `None` for those who
    /// stay off buses, and where they would give up waiting.
    pub(in crate::world) fn best_ride(
        &mut self,
        c: CitizenId,
        to: BuildingId,
    ) -> Option<(f32, Ride)> {
        let i = c as usize;
        if self.transit.lines.is_empty() || self.citizens.child[i] || self.shuns_rides(c) {
            return None;
        }
        let goal = self.building_front(to);
        let speed = self.citizens.walk_speed[i];
        let to_work = self.citizens.activity[i] == Activity::Work;
        let mut best: Option<(f32, Ride)> = None;
        let home = self.citizens.location[i];
        let from = self.building_front(home);
        let pairs = (self.stops_near(home).into_iter()).flat_map(|n| {
            let to = self.nearest_stop(n.line, goal);
            let to: Vec<_> = (to.into_iter())
                .flat_map(|t| self.both_ways(t, goal))
                .collect();
            (self.both_ways(n, from)).flat_map(move |n| to.clone().into_iter().map(move |t| (n, t)))
        });
        for (n, t) in pairs.collect::<Vec<_>>() {
            if n.stop == t.stop {
                continue;
            }
            self.time_line(n.line, to_work);
            let Some((wait, ride_s)) = self.wait_and_ride_s(n.line, n.stop, t.stop) else {
                continue;
            };
            let time = (n.metres + t.metres) * STOP_DETOUR / speed + wait + ride_s;
            if wait < WAIT_LIMIT_S && best.is_none_or(|(old, _)| time < old) {
                let ride = Ride {
                    line: n.line,
                    from: n.stop,
                    to: t.stop,
                    since: u64::MAX,
                };
                best = Some((time, ride));
            }
        }
        best
    }

    /// Whether `c` does without buses and trains for now.
    pub(in crate::world) fn shuns_rides(&self, c: CitizenId) -> bool {
        let until = self.transit.shun.get(c as usize);
        until.is_some_and(|&t| t > self.totals.tick)
    }

    pub(in crate::world) fn shun_rides(&mut self, c: CitizenId) {
        let (t, i) = (&mut self.transit, c as usize);
        if t.rides.len() <= i {
            t.rides.resize(i + 1, None);
            t.shun.resize(i + 1, 0);
        }
        self.transit.shun[i] = self.totals.tick + self.days_to_ticks(SHUN_DAYS);
    }

    /// Citizen `c` sets out to catch a bus.
    pub(in crate::world) fn take_bus(&mut self, c: CitizenId, ride: Ride) {
        let i = c as usize;
        let t = &mut self.transit;
        if t.rides.len() <= i {
            t.rides.resize(i + 1, None);
            t.shun.resize(i + 1, 0);
        }
        t.rides[i] = Some(ride);
        t.headed[ride.from as usize] += 1;
    }

    /// Someone who found no way to or from a stop or station does without them for a day.
    pub(in crate::world) fn shun_buses(&mut self, c: CitizenId) {
        if self.transit.ride(c).is_some() || self.by_train(c).is_some() {
            self.shun_rides(c);
        }
    }

    /// Where on its road stop `s` stands, for walking there or on.
    pub(in crate::world) fn stop_frontage(&self, s: StopId) -> Option<(u32, f32)> {
        self.transit.at.get(s as usize).copied().flatten()
    }

    /// Citizen `c` finished walking. True if that was to a stop: they wait there now.
    pub(in crate::world) fn reached_stop(&mut self, c: CitizenId) -> bool {
        let Some(ride) = self.transit.ride(c) else {
            return false;
        };
        let a = self.citizens.agent[c as usize].expect("a walker has a slot") as usize;
        self.agents.state[a] = AgentState::AtStop;
        self.agents.speed[a] = 0.0;
        self.transit.rides[c as usize] = Some(Ride {
            since: self.totals.tick,
            ..ride
        });
        self.transit.waiting[ride.from as usize].push(c);
        true
    }

    /// Forgets `c`'s ride and takes them out of the queue or the bus.
    pub(in crate::world) fn leave_transit(&mut self, c: CitizenId) {
        self.leave_train(c);
        let ride = self.transit.rides.get_mut(c as usize);
        let Some(ride) = ride.and_then(Option::take) else {
            return;
        };
        self.note_quicker(c, None);
        let t = &mut self.transit;
        t.waiting[ride.from as usize].retain(|&w| w != c);
        for b in &mut t.buses {
            if let Some(k) = b.aboard.iter().position(|&w| w == c) {
                b.aboard.remove(k);
                return;
            }
        }
        t.headed[ride.from as usize] -= 1;
    }

    /// People get off bus `b` on visit `v`: those going there, those whose stop it no longer
    /// reaches, or, if `all`, everyone. Answers how many.
    pub(super) fn let_off(&mut self, b: usize, v: usize, all: bool) -> usize {
        let bus = &self.transit.buses[b];
        let stop = bus.stop;
        let trip = self.transit.loops[bus.line as usize].as_ref();
        let trip = trip.expect("the line runs");
        let off: Vec<CitizenId> = (bus.aboard.iter().copied())
            .filter(|&c| {
                let to = self.transit.ride(c).map(|r| r.to);
                all || to.is_none_or(|to| to == stop || !trip.heads_for(v, to))
            })
            .collect();
        for &c in &off {
            self.walk_on_from(c, stop);
        }
        off.len()
    }

    /// `c` gets off at `stop` and walks the rest. Time on the bus and waiting for it counts half
    /// toward their commute: they need not drive.
    fn walk_on_from(&mut self, c: CitizenId, stop: StopId) {
        let i = c as usize;
        let ride = self.transit.ride(c);
        let since = ride.map_or(u64::MAX, |r| r.since);
        self.leave_transit(c);
        if self.citizens.trip_start[i] != u64::MAX {
            self.citizens.trip_start[i] += self.totals.tick.saturating_sub(since) / 2;
        }
        let agent = self.citizens.agent[i].expect("a rider has a slot");
        if self.plan_walk(agent, c, Some(Halt::Stop(stop))) {
            self.walking.push(agent);
        } else {
            self.transit.shun[i] = self.totals.tick + self.days_to_ticks(SHUN_DAYS);
            self.retry_citizen_trip(c);
        }
    }

    /// People waiting for bus `b` on visit `v` get on while there is room, if it goes their way.
    /// Answers how many.
    pub(super) fn let_on(&mut self, b: usize, v: usize) -> usize {
        let bus = &self.transit.buses[b];
        let (line, stop) = (bus.line as usize, bus.stop as usize);
        let mut room = BUS_SEATS.saturating_sub(bus.aboard.len());
        let trip = self.transit.loops[line].as_ref().expect("the line runs");
        let on: Vec<CitizenId> = (self.transit.waiting[stop].iter().copied())
            .filter(|&c| {
                let goes =
                    (self.transit.ride(c)).is_some_and(|r| trip.heads_for(v, r.to)) && room > 0;
                room -= usize::from(goes);
                goes
            })
            .collect();
        for &c in &on {
            let a = self.citizens.agent[c as usize].expect("a rider has a slot");
            self.agents.state[a as usize] = AgentState::Riding;
        }
        let t = &mut self.transit;
        t.waiting[stop].retain(|c| !on.contains(c));
        t.headed[stop] -= on.len() as u32;
        t.boarded[line][0] += on.len() as u32;
        t.buses[b].aboard.extend(&on);
        self.collect_fares(on.len());
        on.len()
    }

    /// Those who have waited too long start their trip again another way.
    pub(super) fn give_up_waiting(&mut self) {
        let limit = self.secs_to_ticks(WAIT_LIMIT_S);
        let now = self.totals.tick;
        let fed_up: Vec<CitizenId> = (self.transit.waiting.iter().flatten().copied())
            .filter(|&c| {
                (self.transit.ride(c)).is_some_and(|r| r.since.saturating_add(limit) < now)
            })
            .chain(self.held_too_long(limit))
            .collect();
        for c in fed_up {
            if let Some(a) = self.citizens.agent[c as usize]
                && self.agents.state[a as usize] == AgentState::Walking
            {
                self.walking.retain(|&w| w != a);
            }
            self.transit.shun[c as usize] = now + self.days_to_ticks(SHUN_DAYS);
            self.retry_citizen_trip(c);
        }
    }

    /// After a change to lines or roads: people bound for a stop that is gone, or whose line no
    /// longer runs there, start their trip again. Those on a bus get off at its next stop.
    pub(super) fn check_riders(&mut self) {
        for c in 0..self.transit.rides.len() as CitizenId {
            let Some(r) = self.transit.ride(c) else {
                continue;
            };
            let agent = self.citizens.agent[c as usize];
            let state = agent.map(|a| self.agents.state[a as usize]);
            let runs = (self.transit.loops[r.line as usize].as_ref())
                .is_some_and(|t| t.between(r.from, r.to).is_some());
            if runs || state == Some(AgentState::Riding) {
                continue;
            }
            if matches!(state, Some(AgentState::Walking | AgentState::AtStop)) {
                if let Some(a) = agent {
                    self.walking.retain(|&w| w != a);
                }
                self.retry_citizen_trip(c);
            } else {
                // Not on their way yet: they choose again when they are.
                self.leave_transit(c);
            }
        }
    }
}
