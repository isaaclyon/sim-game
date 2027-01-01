use super::super::World;
use super::shift::DAY;
use crate::agents::AgentState;
use crate::citizen::{Activity, CitizenId};
use crate::clock::{CLOCK_SECONDS_PER_SIM_SECOND, clock_at};
use crate::rng::mix;
use crate::world::ParkKind;
use crate::world::outings::{Purpose, Want};
use std::cmp::Reverse;

/// Workers in a hundred who go by a shop on the way home.
const SHOP_AFTER_WORK_PERCENT: u32 = 20;
/// An outing starts this close to its time, clock seconds, or not at all.
const LATEST_START: u32 = 60;

fn sim_s(clock: u32) -> f32 {
    clock as f32 / CLOCK_SECONDS_PER_SIM_SECOND as f32
}

impl World {
    pub(in crate::world) fn schedule_activity(&mut self, c: CitizenId, seconds: f32) {
        let at = self.totals.tick + self.secs_to_ticks(seconds);
        self.citizens.due[c as usize] = at;
        self.residents.activities.push(Reverse((at, c)));
    }
    pub(in crate::world) fn schedule_search(&mut self, c: CitizenId, seconds: f32) {
        self.start_seeking(c);
        let at = self.totals.tick + self.secs_to_ticks(seconds);
        self.citizens.job_due[c as usize] = at;
        self.residents.searches.push(Reverse((at, c)));
    }
    pub(in crate::world) fn tick_residents(&mut self) {
        self.register_buildings();
        self.admit_households();
        self.tick_families();
        self.tick_schools();
        for _ in 0..8 {
            let Some(&Reverse((at, c))) = self.residents.searches.peek() else {
                break;
            };
            if at > self.totals.tick {
                break;
            }
            self.residents.searches.pop();
            let i = c as usize;
            if !self.citizens.active[i] || self.citizens.job_due[i] != at {
                continue;
            }
            self.citizens.job_due[i] = u64::MAX;
            if self.citizens.job[i].is_some() {
                continue;
            }
            if let Some(b) = self.choose_destination(c, Want::Job) {
                self.citizens.job[i] = Some(b);
                self.note_job(c, true);
                self.citizens.any_job_at[i] = u64::MAX;
                self.residents.workers[b as usize] += 1;
                self.residents.employed += 1;
                self.make_way_at(b);
                // Employment changes the next departure, not the current activity.
                if self.citizens.activity[i] == Activity::Home
                    && self.citizens.destination[i].is_none()
                {
                    self.schedule_day(c);
                }
            } else {
                self.schedule_search(c, 120.0);
            }
        }
        for _ in 0..32 {
            let Some(&Reverse((at, c))) = self.residents.activities.peek() else {
                break;
            };
            if at > self.totals.tick {
                break;
            }
            self.residents.activities.pop();
            let i = c as usize;
            if !self.citizens.active[i] || self.citizens.due[i] != at {
                continue;
            }
            self.citizens.due[i] = u64::MAX;
            if self.ride_overdue(c) {
                continue;
            }
            if self.citizens.destination[i].is_some() {
                self.start_citizen_trip(c);
                continue;
            }
            if self.wakes_early(c) {
                self.schedule_day(c);
                continue;
            }
            let on_break = self.citizens.activity[i] == Activity::Work && self.on_the_dot(c);
            // Children wait for whoever fetches them until the shift ends.
            if !on_break && self.lift_decides(c) {
                continue;
            }
            let next = match self.citizens.activity[i] {
                // A child's only trip from home is to their school; no draw is made.
                Activity::Home if self.citizens.child[i] => self
                    .school_building(c)
                    .map(|school| (school, Activity::School)),
                Activity::Home => match (self.citizens.job[i], self.shift(c)) {
                    (Some(job), Some(shift)) if shift.due(self.second_of_day()) => {
                        Some((job, Activity::Work))
                    }
                    _ => self
                        .outing_now(c)
                        .and_then(|why| self.go_out(c, why))
                        .map(|b| (b, Activity::Shop)),
                },
                Activity::Work if on_break => match self.lunch(c) {
                    Some(b) => Some((b, Activity::Break)),
                    None => {
                        let left = self.work_left(c, false);
                        self.schedule_activity(c, sim_s(left));
                        continue;
                    }
                },
                Activity::Break => Some(match self.citizens.job[i] {
                    Some(job) => (job, Activity::Work),
                    None => (self.home_building(c), Activity::Home),
                }),
                Activity::Work => {
                    let shop = if self.residents.rng.below(100) < SHOP_AFTER_WORK_PERCENT {
                        self.go_out(c, Purpose::Errand)
                    } else {
                        None
                    };
                    Some(shop.map_or((self.home_building(c), Activity::Home), |b| {
                        (b, Activity::Shop)
                    }))
                }
                Activity::School => Some(
                    self.after_school(c)
                        .map_or((self.home_building(c), Activity::Home), |b| {
                            (b, Activity::Shop)
                        }),
                ),
                Activity::Shop | Activity::SchoolRun => {
                    Some((self.home_building(c), Activity::Home))
                }
            };
            if let Some((b, activity)) = next {
                // Only the day's trip to work is a commute, and only a commute is timed.
                let commutes =
                    activity == Activity::Work && self.citizens.activity[i] != Activity::Break;
                self.citizens.trip_start[i] = if commutes { self.totals.tick } else { u64::MAX };
                self.citizens.destination[i] = Some(b);
                self.citizens.activity[i] = activity;
                self.start_citizen_trip(c);
            } else {
                self.schedule_day(c);
            }
        }
    }

    /// Plans when `c`, at home, next has something to do. A child's day is their school day; a
    /// child without a seat stays home (ADR 0054, 0055). An adult's is their shift and, on some
    /// days, an outing (ADR 0081).
    pub(in crate::world) fn schedule_day(&mut self, c: CitizenId) {
        let clock = clock_at(self.totals.tick, self.cfg.dt);
        let now = clock.second_of_day;
        let until = |target: u32| (target + DAY - now - 1) % DAY + 1;
        let delay = if self.citizens.child[c as usize] {
            if self.school_building(c).is_none() {
                return;
            }
            until(self.school_departure(c))
        } else {
            let outings = [0, 1].into_iter().filter_map(|k| {
                let (at, _) = self.outing_on(c, clock.day + k)?;
                (k * DAY + at)
                    .checked_sub(now)
                    .filter(|&d| d > LATEST_START)
            });
            let work = self.shift(c).map(|shift| {
                if shift.due(now) {
                    // Too late by a little: they get ready and go, not all in one moment.
                    60 + mix(self.cfg.seed, u64::from(c)) as u32 % 1800
                } else {
                    until(shift.leaves)
                }
            });
            // With nothing to do on either day they think again tomorrow.
            outings.chain(work).min().unwrap_or(DAY)
        };
        self.schedule_activity(c, sim_s(delay));
    }

    /// What adult `c`, at home, goes out for at this moment, if anything.
    fn outing_now(&self, c: CitizenId) -> Option<Purpose> {
        let clock = clock_at(self.totals.tick, self.cfg.dt);
        self.outing_on(c, clock.day)
            .filter(|&(at, _)| at.abs_diff(clock.second_of_day) <= LATEST_START)
            .map(|(_, why)| why)
    }

    /// Whether adult `c` is at home with nothing to do now: a plan of a city saved before
    /// shifts, or of a job they no longer have.
    fn wakes_early(&self, c: CitizenId) -> bool {
        self.citizens.activity[c as usize] == Activity::Home
            && !self.citizens.child[c as usize]
            && !self.shift(c).is_some_and(|s| s.due(self.second_of_day()))
            && self.outing_now(c).is_none()
    }

    pub(in crate::world) fn start_citizen_trip(&mut self, c: CitizenId) {
        let i = c as usize;
        let Some(destination) = self.citizens.destination[i] else {
            return;
        };
        if destination == self.citizens.location[i] {
            self.citizen_arrived(c);
            return;
        }
        let stranded = self.choose_mode(c, destination);
        let (Some(from), Some(to)) = (
            self.building_node(self.citizens.location[i]),
            self.building_node(destination),
        ) else {
            self.schedule_activity(c, 30.0);
            return;
        };
        // Nowhere a car gets to and back from, and no other way: they find other work, and walk
        // anywhere else.
        if stranded && self.citizens.activity[i] == Activity::Work {
            self.dismiss(c, destination);
            return;
        }
        if from == to && self.takes_car(c) {
            self.citizen_arrived(c);
            return;
        }
        let agent = if let Some(a) = self.citizens.agent[i] {
            a
        } else {
            let a = self.agents.push(from);
            self.agents.citizen[a as usize] = Some(c);
            self.agents.state[a as usize] = AgentState::Dormant;
            self.citizens.agent[i] = Some(a);
            a
        };
        let a = agent as usize;
        debug_assert!(matches!(self.agents.state[a], AgentState::Dormant));
        self.agents.node[a] = from;
        self.agents.dest[a] = to;
        self.agents.state[a] = AgentState::AwaitingPath;
        self.path_queue.push_back(agent);
    }

    /// Count the trip at the destination, never at an intermediate stop, parking search
    /// or hand-off between driving and walking.
    pub(in crate::world) fn citizen_arrived(&mut self, c: CitizenId) {
        self.totals.trips_completed += 1;
        let i = c as usize;
        let on_break = self.on_break(c);
        self.citizens.location[i] = self.citizens.destination[i]
            .take()
            .expect("trip destination");
        self.note_visit(c);
        if let Some(a) = self.citizens.agent[i] {
            self.agents.state[a as usize] = AgentState::Dormant;
        }
        match self.citizens.activity[i] {
            Activity::Home => {
                self.citizens.car_out[i] = false;
                self.citizens.bike_out[i] = false;
                self.schedule_day(c);
                self.lift_arrived_home(c);
            }
            Activity::Work => {
                self.note_commute(c);
                let left = self.work_left(c, !on_break);
                self.schedule_activity(c, sim_s(left));
            }
            Activity::School => self.schedule_activity(c, self.school_stay(c)),
            Activity::SchoolRun => self.school_run_arrived(c),
            Activity::Shop | Activity::Break => {
                let beach = self.park_kind(self.citizens.location[i]) == Some(ParkKind::Beach);
                let seconds = if beach && self.citizens.activity[i] == Activity::Shop {
                    // One to two hours of the clock, or twice that without a job to be back for.
                    let long = if self.citizens.job[i].is_none() { 2 } else { 1 };
                    long * (200 + self.residents.rng.below(201))
                } else {
                    // 6 to 30 clock minutes.
                    20 + self.residents.rng.below(81)
                };
                self.schedule_activity(c, seconds as f32);
            }
        }
    }

    pub(in crate::world) fn retry_citizen_trip(&mut self, c: CitizenId) {
        self.leave_transit(c);
        let i = c as usize;
        self.parking.cancel_journey(c);
        if let Some(a) = self.citizens.agent[i] {
            self.forget_walk(a);
            self.agents.state[a as usize] = AgentState::Dormant;
            self.agents.cleared[a as usize] = false;
            if let Some(node) = self.building_node(self.citizens.location[c as usize]) {
                self.agents.node[a as usize] = node;
            }
        }
        self.schedule_activity(c, 30.0);
    }
}
