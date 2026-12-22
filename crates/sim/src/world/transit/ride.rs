//! People on buses (ADR 0069): choosing one, walking to the stop, waiting, riding, and walking
//! on from where they get off.

use super::{BUS_SEATS, LineId, Ride, StopId};
use crate::agents::AgentState;
use crate::building::BuildingId;
use crate::citizen::{Activity, CitizenId};
use crate::geometry::{Point, dist};
use crate::rng::mix;
use crate::world::World;

/// How far people walk to a stop, or from one, in a straight line, metres.
const STOP_WALK: f32 = 350.0;
/// Streets are this much longer than a straight line.
const DETOUR: f32 = 1.25;
/// How fast a drive goes on average, m/s, for choosing. Traffic slows buses and cars alike.
const DRIVE_SPEED: f32 = 8.0;
/// Someone with a car takes the bus if it costs them less than this much longer, seconds, drawn
/// per person from nothing to the most.
const MOST_PATIENCE_S: u32 = 600;
/// People give up on a bus after waiting this long, seconds, and stay off buses for a day.
const WAIT_LIMIT_S: f32 = 900.0;
const SHUN_DAYS: f32 = 1.0;
const PATIENCE_SALT: u64 = 0x6275_7365;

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
            .filter(|&&s| t.at[s as usize].is_some())
            .map(|&stop| Near {
                line,
                stop,
                metres: dist(t.point(stop), from),
            })
            .filter(|n| n.metres <= STOP_WALK)
            .min_by(|a, b| a.metres.total_cmp(&b.metres))
    }

    /// Whether a bus from one of the stops `near` goes to within a walk of `b`.
    pub(in crate::world) fn bus_serves(&self, near: &[Near], b: BuildingId) -> bool {
        let to = self.building_front(b);
        (near.iter()).any(|n| {
            self.nearest_stop(n.line, to)
                .is_some_and(|t| t.stop != n.stop)
        })
    }

    /// The quickest ride from `a` to `b` for citizen `c` and how long it all takes, seconds:
    /// both walks, half the time between buses and one bus more for every busload already at
    /// the stop or on its way there, and the ride.
    fn best_ride(&self, c: CitizenId, a: BuildingId, b: BuildingId) -> Option<(f32, Ride)> {
        let to = self.building_front(b);
        let speed = self.citizens.walk_speed[c as usize];
        let mut best: Option<(f32, Ride)> = None;
        for n in self.stops_near(a) {
            let Some(t) = self.nearest_stop(n.line, to).filter(|t| t.stop != n.stop) else {
                continue;
            };
            let trip = self.transit.loops[n.line as usize].as_ref();
            let trip = trip.expect("only running lines are near");
            let Some(ride_s) = trip.ride_s(n.stop, t.stop) else {
                continue;
            };
            let every = trip.seconds / self.transit.units[n.line as usize] as f32;
            let busloads = self.transit.headed[n.stop as usize] as usize / BUS_SEATS;
            let wait = every * (0.5 + busloads as f32);
            let time = (n.metres + t.metres) * DETOUR / speed + wait + ride_s;
            if best.is_none_or(|(old, _)| time < old) {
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

    /// Whether `c`, about to leave for `to`, takes the bus, and which. Their mode is chosen
    /// without one already: `car_out` says whether they would drive (ADR 0026).
    pub(in crate::world) fn choose_ride(&mut self, c: CitizenId, to: BuildingId) {
        let i = c as usize;
        if self.transit.lines.is_empty() {
            return;
        }
        self.leave_transit(c);
        let from = self.citizens.location[i];
        let shunned = (self.transit.shun.get(i)).is_some_and(|&t| t > self.totals.tick);
        let drives = self.citizens.car_out[i];
        if self.citizens.child[i]
            || shunned
            || self.citizens.bike_out[i]
            || self.citizens.activity[i] == Activity::SchoolRun
            || (drives && from != self.home_building(c))
        {
            return;
        }
        let Some((time, ride)) = self.best_ride(c, from, to) else {
            return;
        };
        let metres = self.front_distance(from, to) * DETOUR;
        let takes = if drives {
            let seed = mix(self.cfg.seed ^ PATIENCE_SALT, u64::from(c));
            let patience = (seed % u64::from(MOST_PATIENCE_S)) as f32;
            time <= metres / DRIVE_SPEED + patience
        } else {
            let limit = self.citizens.walk_limit[i];
            time < metres / self.citizens.walk_speed[i] || !self.walkable(from, to, limit)
        };
        if takes {
            let t = &mut self.transit;
            if t.rides.len() <= i {
                t.rides.resize(i + 1, None);
                t.shun.resize(i + 1, 0);
            }
            t.rides[i] = Some(ride);
            t.headed[ride.from as usize] += 1;
            self.citizens.car_out[i] = false;
        }
    }

    /// Someone who found no way to or from a stop does without buses for a day.
    pub(in crate::world) fn shun_buses(&mut self, c: CitizenId) {
        if self.transit.ride(c).is_some() {
            self.transit.shun[c as usize] = self.totals.tick + self.days_to_ticks(SHUN_DAYS);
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
        let t = &mut self.transit;
        let Some(ride) = t.rides.get_mut(c as usize).and_then(Option::take) else {
            return;
        };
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
        if self.plan_walk(agent, c, Some(stop)) {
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
            .collect();
        for c in fed_up {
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
                .is_some_and(|t| t.ride_s(r.from, r.to).is_some());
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
