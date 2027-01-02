//! People from outside who work in town (ADR 0106). A job no resident has taken for a while gets a
//! commuter, who drives in for each shift, parks, works and drives home. Residents come first: one who
//! wants such a job has it at once. They are no citizens. Each is a seat, which is a job and what its
//! holder is doing now, so a drive that fails costs a day at work and loses nobody.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::way_in::ON_FOOT_M;
use super::{By, Errand, World};
use crate::building::BuildingId;
use crate::check::{Check, below, ensure};
use crate::clock::CLOCK_SECONDS_PER_SIM_SECOND;
use crate::rng::mix as draw;
use crate::world::residents::Shift;

pub type SeatId = u32;

/// Every building is looked at once in this many seconds, half a clock hour.
const ROUND_S: f32 = 100.0;
/// Looks in a row at which a workplace had jobs open before somebody from outside takes one: four clock hours.
const PATIENT: i8 = 8;
/// Looks it is left alone after somebody gave up on it: a day.
const SHUN: i8 = -48;
/// Jobs in a hundred that outsiders take at one workplace, at most.
const SHARE: u32 = 50;
/// Outsiders at most: this many, and one more for so many residents. The road into town has to carry them.
const FEW: u32 = 10;
const RESIDENTS_PER_SEAT: u32 = 6;
/// Failed ways to work in a row after which someone looks for a job elsewhere. A new one has one to their name:
/// until the first day at work they count for nothing.
const GIVE_UP: u8 = 4;
/// Cents a clock hour of each one's job, the least any job pays: they live, shop and pay the rest at home.
pub(in crate::world) const COMMUTER_TAX: u32 = 50;
const SHIFT_SALT: u64 = 0x636f_6d6d_7574;
const HOUR: u32 = 3600;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Day {
    /// Nobody's seat.
    Free,
    /// Home, past the edge of the map, until this tick.
    Away(u64),
    Coming,
    /// At work until this tick.
    Working(u64),
    Going,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
struct Seat {
    job: BuildingId,
    /// False once the job is gone and they only have to get home.
    kept: bool,
    day: Day,
    /// Failed ways to work since the last that did not.
    misses: u8,
}

#[derive(Default, Serialize, Deserialize)]
pub(super) struct Commuters {
    seats: Vec<Seat>,
    /// Per building: how often in a row it was seen with jobs open; below 0 while they leave it alone.
    open: Vec<i8>,
    /// Seats kept at each building, and when each seat is due; from `seats`.
    #[serde(skip)]
    held: Vec<u32>,
    #[serde(skip)]
    due: BTreeSet<(u64, SeatId)>,
}

impl Commuters {
    pub fn job(&self, seat: SeatId) -> BuildingId {
        self.seats[seat as usize].job
    }

    pub fn restore(&mut self) {
        self.due.clear();
        self.held.clear();
        for s in 0..self.seats.len() {
            let seat = self.seats[s];
            if let Day::Away(at) | Day::Working(at) = seat.day {
                self.due.insert((at, s as SeatId));
            }
            if seat.kept {
                *self.held_mut(seat.job) += 1;
            }
        }
    }

    fn held_mut(&mut self, b: BuildingId) -> &mut u32 {
        let b = b as usize;
        if self.held.len() <= b {
            self.held.resize(b + 1, 0);
        }
        &mut self.held[b]
    }

    fn held(&self, b: BuildingId) -> u32 {
        self.held.get(b as usize).copied().unwrap_or(0)
    }

    fn set(&mut self, seat: SeatId, day: Day) {
        let s = &mut self.seats[seat as usize];
        if let Day::Away(at) | Day::Working(at) = s.day {
            self.due.remove(&(at, seat));
        }
        s.day = day;
        if let Day::Away(at) | Day::Working(at) = day {
            self.due.insert((at, seat));
        }
    }

    /// The jobs of those who got to work the last time they tried.
    fn at_work(&self) -> impl Iterator<Item = BuildingId> + '_ {
        (self.seats.iter())
            .filter(|s| s.kept && s.misses == 0)
            .map(|s| s.job)
    }

    pub fn hash_into(&self, mix: &mut impl FnMut(u64)) {
        for s in &self.seats {
            mix(u64::from(s.job) << 16 | u64::from(s.misses) << 8 | u64::from(s.kept));
            mix(match s.day {
                Day::Free => 0,
                Day::Coming => 1,
                Day::Going => 2,
                Day::Away(at) => 4 * at + 4,
                Day::Working(at) => 4 * at + 5,
            });
        }
        for (b, &n) in self.open.iter().enumerate() {
            if n != 0 {
                mix((b as u64) << 8 | u64::from(n as u8));
            }
        }
    }
}

impl World {
    /// People from outside with a job in town they get to.
    pub fn commuters(&self) -> u32 {
        self.outside.commuters.at_work().count() as u32
    }

    /// The same at building `b`.
    pub fn commuters_at(&self, b: BuildingId) -> u32 {
        let c = &self.outside.commuters;
        match c.held(b) {
            0 => 0,
            _ => c.at_work().filter(|&job| job == b).count() as u32,
        }
    }

    /// Where each of them works.
    pub(in crate::world) fn commuter_jobs(&self) -> impl Iterator<Item = BuildingId> + '_ {
        (self.outside.commuters.at_work()).filter(|&b| self.buildings.active[b as usize])
    }

    /// The buildings to look at this tick, so that each comes up once in `seconds`.
    pub(super) fn buildings_due(&self, seconds: f32) -> std::ops::Range<BuildingId> {
        let round = self.secs_to_ticks(seconds);
        let n = self.residents.registered as u64;
        let k = self.totals.tick % round;
        (n * k / round) as BuildingId..(n * (k + 1) / round) as BuildingId
    }

    pub(in crate::world) fn tick_commuters(&mut self) {
        if !self.has_way_in() {
            return;
        }
        for b in self.buildings_due(ROUND_S) {
            self.look_for_commuters(b);
        }
        while let Some(&(at, seat)) = self.outside.commuters.due.first()
            && at <= self.totals.tick
        {
            match self.outside.commuters.seats[seat as usize].day {
                Day::Away(_) => self.set_out_for_work(seat),
                _ => self.leave_work(seat),
            }
        }
    }

    /// Fills jobs at `b` that stay open, and takes back those that are no more.
    fn look_for_commuters(&mut self, b: BuildingId) {
        let i = b as usize;
        let c = &mut self.outside.commuters;
        if c.open.len() <= i {
            c.open.resize(self.residents.registered, 0);
        }
        let held = c.held(b);
        if !self.buildings.active[i] || self.building_closing(b) {
            self.outside.commuters.open[i] = 0;
            return self.drop_commuters(b, held);
        }
        let jobs = self.residents.jobs[i];
        let most = (jobs * SHARE)
            .div_ceil(100)
            .min(jobs - self.residents.workers[i]);
        // Teachers have to live here, and on the first day the first families take the first jobs.
        let first_day = self.is_young() && self.totals.tick < self.clock_ticks(24 * HOUR);
        let wanted = jobs > 0
            && held < most
            && !self.buildings.zone[i].is_service()
            && !first_day
            && self.building_accepts_assignments(b)
            && self.building_powered(b)
            && self.building_watered(b);
        let open = &mut self.outside.commuters.open[i];
        *open = if wanted || *open < 0 {
            (*open + 1).min(PATIENT)
        } else {
            0
        };
        if !wanted
            || *open < PATIENT
            || self.way_in_from_outside(b).is_none() && !self.near_station(b)
        {
            return;
        }
        // One or two at a look, so that people who move in still find jobs.
        let room = (FEW + self.residents.population / RESIDENTS_PER_SEAT)
            .saturating_sub(self.outside.commuters.held.iter().sum());
        for _ in 0..(1 + jobs / 20).min(most - held).min(room) {
            self.take_seat(b);
        }
    }

    fn take_seat(&mut self, job: BuildingId) {
        let c = &mut self.outside.commuters;
        let seat = Seat {
            job,
            kept: true,
            day: Day::Free,
            misses: 1,
        };
        let free = c.seats.iter().position(|s| s.day == Day::Free);
        let s = free.unwrap_or(c.seats.len());
        if s == c.seats.len() {
            c.seats.push(seat);
        } else {
            c.seats[s] = seat;
        }
        *c.held_mut(job) += 1;
        self.wait_for_shift(s as SeatId);
    }

    /// A resident took a job at `b`: an outsider has to go if that was the last one open.
    pub(in crate::world) fn make_way_at(&mut self, b: BuildingId) {
        let i = b as usize;
        let taken = self.residents.workers[i] + self.outside.commuters.held(b);
        self.drop_commuters(b, taken.saturating_sub(self.residents.jobs[i]));
    }

    /// The last `n` outsiders to come to `b` lose their jobs. Those at work leave now, those on the way
    /// turn round there.
    fn drop_commuters(&mut self, b: BuildingId, mut n: u32) {
        for s in (0..self.outside.commuters.seats.len()).rev() {
            if n == 0 {
                return;
            }
            let seat = self.outside.commuters.seats[s];
            if !seat.kept || seat.job != b {
                continue;
            }
            n -= 1;
            self.end_seat(s as SeatId);
        }
    }

    fn end_seat(&mut self, seat: SeatId) {
        let now = self.totals.tick;
        let c = &mut self.outside.commuters;
        let s = &mut c.seats[seat as usize];
        s.kept = false;
        let (job, day) = (s.job, s.day);
        *c.held_mut(job) -= 1;
        match day {
            Day::Away(_) => c.set(seat, Day::Free),
            Day::Working(_) => c.set(seat, Day::Working(now)),
            Day::Free | Day::Coming | Day::Going => {}
        }
    }

    /// The hours of `seat` at its job: those of anyone there.
    fn commuter_shift(&self, seat: SeatId) -> Shift {
        let job = self.outside.commuters.job(seat);
        let d = draw(
            self.cfg.seed ^ SHIFT_SALT ^ u64::from(job) << 32,
            u64::from(seat),
        );
        let part = |shift: u32, of: u32| (d >> shift) as u32 % of;
        self.shift_of(
            job,
            part(0, 100),
            part(16, 2 * HOUR),
            7 * HOUR + part(32, 3 * HOUR),
        )
    }

    fn clock_ticks(&self, clock: u32) -> u64 {
        self.secs_to_ticks(clock as f32 / CLOCK_SECONDS_PER_SIM_SECOND as f32)
    }

    fn wait_for_shift(&mut self, seat: SeatId) {
        let wait = self.commuter_shift(seat).until(self.second_of_day());
        let at = self.totals.tick + self.clock_ticks(wait);
        self.outside.commuters.set(seat, Day::Away(at));
    }

    /// The end of the road they live past.
    fn commuter_gate(&self, seat: SeatId) -> Option<crate::road::NodeId> {
        let gates = self.outside.gates.len() as u64;
        if gates == 0 {
            return None;
        }
        let pick = draw(self.cfg.seed ^ SHIFT_SALT, u64::from(seat)) % gates;
        self.gate(pick as usize)
    }

    fn set_out_for_work(&mut self, seat: SeatId) {
        let job = self.outside.commuters.job(seat);
        let (from, to) = (self.commuter_gate(seat), self.way_in_from_outside(job));
        let open = self.buildings.active[job as usize] && !self.building_closing(job);
        if open && self.near_station(job) {
            let day = match self.commute_by_train(seat, job) {
                Ok(()) => Day::Coming,
                Err(later) => Day::Away(later),
            };
            return self.outside.commuters.set(seat, day);
        }
        if let (Some(from), Some(to), true) = (from, to, open) {
            self.outside.commuters.set(seat, Day::Coming);
            self.send_car(Errand::ToWork(seat), from, to);
        } else {
            self.commuter_missed(seat);
        }
    }

    /// The car of `seat` is where it stops for their job.
    pub(super) fn commuter_at_work(&mut self, car: usize, seat: SeatId) {
        let agent = self.outside.cars[car].agent;
        let s = self.outside.commuters.seats[seat as usize];
        let at = self.agents.node[agent as usize];
        let open = s.kept && self.buildings.active[s.job as usize] && !self.building_closing(s.job);
        // Cars stop short of a street that is only for walking.
        let on_foot = self.outside.cars[car].by == By::Foot;
        let far = (self.building_node(s.job) != Some(at)).then_some(ON_FOOT_M);
        if open
            && (on_foot
                || self.park_outsider(seat, s.job, at, far)
                || self.side_door(s.job).is_some())
        {
            self.stow(car);
            let stays = self.commuter_shift(seat).left(self.second_of_day());
            let until = self.totals.tick + self.clock_ticks(stays);
            self.outside.commuters.seats[seat as usize].misses = 0;
            self.outside.commuters.set(seat, Day::Working(until));
            return;
        }
        // Nowhere to park, or no job any more.
        self.outside.commuters.seats[seat as usize].misses += 1;
        if let Some(gate) = self.commuter_gate(seat).filter(|_| !on_foot) {
            self.outside.commuters.set(seat, Day::Going);
            self.outside.set(car, Errand::FromWork(seat));
            self.set_off(agent, gate);
        } else {
            self.stow(car);
            self.commuter_home(seat);
        }
    }

    fn leave_work(&mut self, seat: SeatId) {
        let job = self.outside.commuters.job(seat);
        let parked = self.unpark_outsider(seat);
        self.refresh_resident_connectivity();
        if parked.is_none() && self.walk_to_train(seat, job) {
            return self.outside.commuters.set(seat, Day::Going);
        }
        let gate = self.commuter_gate(seat);
        let from = gate.and_then(|gate| {
            (parked.filter(|&n| self.linked(gate, n)))
                .or_else(|| self.stop_for(gate, job))
                .or_else(|| self.nearest_linked(gate, self.building_front(job)))
        });
        if let (Some(from), Some(gate)) = (from, gate)
            && from != gate
        {
            self.outside.commuters.set(seat, Day::Going);
            self.send_car(Errand::FromWork(seat), from, gate);
        } else {
            // No road out: they get home unseen.
            self.commuter_home(seat);
        }
    }

    /// They did not get to work today.
    pub(super) fn commuter_missed(&mut self, seat: SeatId) {
        self.outside.commuters.seats[seat as usize].misses += 1;
        self.commuter_home(seat);
    }

    /// Off the map again, until the next shift if there is one.
    pub(super) fn commuter_home(&mut self, seat: SeatId) {
        let s = self.outside.commuters.seats[seat as usize];
        if s.kept && s.misses < GIVE_UP {
            return self.wait_for_shift(seat);
        }
        if s.kept {
            self.end_seat(seat);
            if let Some(open) = self.outside.commuters.open.get_mut(s.job as usize) {
                *open = SHUN;
            }
        }
        self.outside.commuters.set(seat, Day::Free);
    }

    pub(super) fn check_commuters(&self) -> Check {
        let c = &self.outside.commuters;
        below(
            c.seats.iter().map(|s| &s.job),
            self.residents.registered,
            "commuters' jobs",
        )?;
        ensure(c.open.len() <= self.residents.registered, "open jobs")?;
        let mut held = vec![0; self.residents.registered];
        for (s, seat) in c.seats.iter().enumerate() {
            held[seat.job as usize] += u32::from(seat.kept);
            ensure(!seat.kept || seat.day != Day::Free, "a free seat is kept")?;
            ensure(
                seat.day.at_work() || !self.parking.has_outsider(s as SeatId),
                "commuters' cars",
            )?;
        }
        ensure(
            self.parking.outsiders() <= c.seats.len(),
            "commuters' parking",
        )?;
        let (jobs, workers) = (&self.residents.jobs, &self.residents.workers);
        ensure(
            (held.iter().zip(jobs).zip(workers))
                .all(|((&h, jobs), workers)| h == 0 || h + workers <= *jobs),
            "commuters within jobs",
        )?;
        let mut on_road: Vec<Option<bool>> = vec![None; c.seats.len()];
        for car in &self.outside.cars {
            let (seat, coming) = match car.errand {
                Errand::ToWork(seat) => (seat, true),
                Errand::FromWork(seat) => (seat, false),
                _ => continue,
            };
            let slot = on_road.get_mut(seat as usize);
            ensure(
                slot.is_some_and(|s| s.replace(coming).is_none()),
                "a car each",
            )?;
        }
        ensure(
            on_road.iter().zip(&c.seats).all(|(on, seat)| match on {
                Some(true) => seat.day == Day::Coming,
                Some(false) => seat.day == Day::Going,
                None => !matches!(seat.day, Day::Coming | Day::Going),
            }),
            "commuters on the road",
        )
    }
}

impl Day {
    fn at_work(self) -> bool {
        matches!(self, Self::Working(_))
    }
}
