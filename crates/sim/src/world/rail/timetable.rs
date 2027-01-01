//! Where the trains are (ADR 0118, 0120). Each follows from the clock, from when it came onto the
//! map and from which stations stood by the time it had to brake for them. So no edit moves a train
//! that is under way, and none of them is saved. All trains one way move alike and call at the same
//! stations, so none catches up with another.

use super::{CARRIAGE_M, CARRIAGES, World};
use crate::clock::clock_at;

/// Seconds between the trains one way that the line has room for.
const SLOT_S: f32 = 150.0;
/// One in so many is the state's. They come from either end in turn.
const SLOTS: i64 = 4;
/// The order in which the town's trains take the other places.
const PLACES: [i64; 3] = [2, 1, 3];
/// Most trains each way the town can run for each of the state's.
pub(super) const MOST_TRAINS: u32 = PLACES.len() as u32;
/// Before this hour every other train is left out.
const MORNING: u32 = 5;
/// Metres a second, and how fast they gain and lose it.
pub(super) const SPEED: f32 = 30.0;
pub(super) const PULL: f32 = 0.8;
/// How long one stands at a station, seconds.
pub(super) const STANDS_S: f32 = 24.0;
pub(super) const TRAIN_HALF: f32 = CARRIAGES as f32 * CARRIAGE_M / 2.0;
/// Metres to come to a stand from full speed.
pub(super) const BRAKES_M: f32 = SPEED * SPEED / PULL / 2.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Train {
    /// Which of all trains it is. Even ones go the way the line runs.
    pub number: i64,
    /// Metres along the line of its middle.
    pub at: f32,
    /// Whether it goes the way the line runs.
    pub on: bool,
}

/// A stop on a train's way: where, and when it comes to a stand, seconds since it came onto the map.
#[derive(Clone, Copy, Debug)]
pub(super) struct Call {
    pub station: usize,
    /// Metres from the end it came from.
    far: f32,
    pub arrives: f32,
}

#[derive(Clone, Debug)]
pub(super) struct Journey {
    pub number: i64,
    /// The tick at which it came, or comes, onto the map.
    pub enters: i64,
    pub calls: Vec<Call>,
}

/// Seconds to cover `d` metres to a stand, from rest or at full speed, and how many of them braking.
fn leg(d: f32, from_rest: bool) -> (f32, f32) {
    let full = SPEED / PULL;
    if !from_rest {
        return ((d - BRAKES_M).max(0.0) / SPEED + full, full);
    }
    if d >= 2.0 * BRAKES_M {
        (d / SPEED + full, full)
    } else {
        let run = 2.0 * (d / PULL).sqrt();
        (run, run / 2.0)
    }
}

/// Metres covered `s` seconds after leaving a station.
fn away(s: f32) -> f32 {
    let gaining = SPEED / PULL;
    if s < gaining {
        PULL * s * s / 2.0
    } else {
        SPEED * (s - gaining / 2.0)
    }
}

impl Journey {
    pub(super) fn on(&self) -> bool {
        self.number.rem_euclid(2) == 0
    }

    /// Metres from the end it came from, `since` seconds after it came onto the map.
    fn gone(&self, since: f32) -> f32 {
        let (mut from, mut left, mut rest) = (-TRAIN_HALF, 0.0, false);
        for call in &self.calls {
            let run = call.arrives - left;
            let spent = since - left;
            if spent < run {
                let (_, braking) = leg(call.far - from, rest);
                let to_go = run - spent;
                return if to_go < braking {
                    call.far - PULL * to_go * to_go / 2.0
                } else if rest {
                    from + away(spent)
                } else {
                    from + SPEED * spent
                };
            }
            if since < call.arrives + STANDS_S {
                return call.far;
            }
            (from, left, rest) = (call.far, call.arrives + STANDS_S, true);
        }
        let spent = since - left;
        from + if rest { away(spent) } else { SPEED * spent }
    }

    pub(super) fn call_at(&self, station: usize) -> Option<&Call> {
        self.calls.iter().find(|c| c.station == station)
    }

    /// Whether it calls at `to` after `from`.
    pub(super) fn links(&self, from: usize, to: usize) -> bool {
        let index = |s| self.calls.iter().position(|c| c.station == s);
        matches!((index(from), index(to)), (Some(a), Some(b)) if a < b)
    }
}

impl World {
    /// Ticks between one train and the next, which comes from the other end.
    fn turn_ticks(&self) -> i64 {
        self.secs_to_ticks(SLOT_S / 2.0) as i64
    }

    fn enters(&self, number: i64) -> i64 {
        number * self.turn_ticks()
    }

    /// Which of its way's places in the timetable a train has; 0 = the state's.
    pub(super) fn place(number: i64) -> i64 {
        let back = number.rem_euclid(2) * SLOTS / 2;
        (number.div_euclid(2) - back).rem_euclid(SLOTS)
    }

    /// Whether train `number` runs.
    fn runs(&self, number: i64) -> bool {
        let tick = self.enters(number).max(0) as u64;
        if self.railway.thins_out.is_none_or(|end| tick < end) {
            return true;
        }
        let place = Self::place(number);
        let units = self.railway.service.trains_at(tick) as usize;
        if place != 0 && !PLACES[..units].contains(&place) {
            return false;
        }
        let hour = clock_at(tick, self.cfg.dt).second_of_day / 3600;
        hour >= MORNING || number.div_euclid(2 * SLOTS).rem_euclid(2) == 0
    }

    pub(super) fn journey(&self, number: i64) -> Journey {
        let length = self.land.rail.length();
        let mut out = Journey {
            number,
            enters: self.enters(number),
            calls: Vec::new(),
        };
        let on = out.on();
        let mut stops: Vec<(f32, usize)> = (self.every_station())
            .map(|(s, at)| (if on { at } else { length - at }, s))
            .collect();
        stops.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (mut from, mut left, mut rest) = (-TRAIN_HALF, 0.0, false);
        for (far, station) in stops {
            let (run, braking) = leg(far - from, rest);
            let brakes = out.enters + ((left + run - braking) / self.cfg.dt).ceil() as i64;
            if !self.railway.service.stands(station, brakes.max(0) as u64) {
                continue;
            }
            let arrives = left + run;
            out.calls.push(Call {
                station,
                far,
                arrives,
            });
            (from, left, rest) = (far, arrives + STANDS_S, true);
        }
        out
    }

    /// Ticks within which a train has crossed the map.
    fn longest(&self) -> i64 {
        let stops = self.every_station().count() as f32;
        let run = (self.land.rail.length() + 2.0 * TRAIN_HALF) / SPEED;
        self.secs_to_ticks(run + stops * (STANDS_S + SPEED / PULL) + 1.0) as i64
    }

    /// The trains that come onto the map from `from` to `to`, the first first.
    pub(super) fn journeys(&self, from: i64, to: i64) -> impl Iterator<Item = Journey> + '_ {
        let turn = self.turn_ticks();
        (from.div_euclid(turn)..=to.div_euclid(turn))
            .filter(|&n| self.runs(n))
            .map(|n| self.journey(n))
    }

    /// Those on the map, or coming within `ahead` ticks.
    pub(super) fn under_way(&self, ahead: i64) -> impl Iterator<Item = Journey> + '_ {
        let now = self.totals.tick as i64;
        self.journeys(now - self.longest(), now + ahead)
    }

    /// The trains on the line `ahead` seconds from now.
    pub(super) fn trains(&self, ahead: f32) -> Vec<Train> {
        if self.land.rail.station().is_none() {
            return Vec::new();
        }
        let length = self.land.rail.length();
        let ticks = (ahead / self.cfg.dt).round() as i64;
        let now = self.totals.tick as i64 + ticks;
        self.under_way(ticks)
            .filter_map(|j| {
                let gone = j.gone((now - j.enters) as f32 * self.cfg.dt);
                let (on, number) = (j.on(), j.number);
                let at = if on { gone } else { length - gone };
                (gone < length + TRAIN_HALF).then_some(Train { number, at, on })
            })
            .collect()
    }

    /// The tick at which a train comes to a stand at `call`.
    pub(super) fn arrival(&self, j: &Journey, call: &Call) -> i64 {
        j.enters + (call.arrives / self.cfg.dt).ceil() as i64
    }

    /// The trains that stand at `station` now.
    pub(super) fn standing(&self, station: usize) -> impl Iterator<Item = Journey> + '_ {
        let now = self.totals.tick as i64;
        let stands = self.secs_to_ticks(STANDS_S) as i64;
        self.under_way(0).filter(move |j| {
            j.call_at(station)
                .is_some_and(|c| (0..stands).contains(&(now - self.arrival(j, c))))
        })
    }

    /// The tick at which the next train comes to a stand at `station`, later than now.
    pub(super) fn next_train(&self, station: usize) -> u64 {
        let now = self.totals.tick as i64;
        // At night the state's come half as often.
        let ahead = self.longest() + 4 * SLOTS * self.turn_ticks();
        let next = (self.under_way(ahead))
            .filter_map(|j| Some(self.arrival(&j, j.call_at(station)?)))
            .filter(|&t| t > now)
            .min();
        next.unwrap_or(now + ahead) as u64
    }

    /// When someone at `from` by tick `ready` gets away to `to`, and when they are there.
    pub(super) fn next_link(&self, from: usize, to: usize, ready: i64) -> Option<(i64, i64)> {
        let ahead = ready - self.totals.tick as i64 + 4 * SLOTS * self.turn_ticks();
        let stands = self.secs_to_ticks(STANDS_S) as i64;
        self.under_way(ahead)
            .filter(|j| j.links(from, to))
            .filter_map(|j| {
                let [a, b] = [from, to].map(|s| self.arrival(&j, j.call_at(s).expect("a call")));
                (a + stands > ready).then_some((a + stands, b))
            })
            .min()
    }
}
