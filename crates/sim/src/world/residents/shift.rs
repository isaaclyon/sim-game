//! When people work (ADR 0081). A shift belongs to the job: it follows from the seed, the
//! workplace and the person, so it is the same every day, nothing about it is saved, and a new
//! job brings a new one.

use super::super::World;
use crate::building::BuildingId;
use crate::citizen::{CitizenId, LEAVES};
use crate::clock::{CLOCK_SECONDS_PER_SIM_SECOND, SECONDS_PER_DAY, clock_at};
use crate::rng::mix;
use crate::zone::Zone;

pub(super) const DAY: u32 = SECONDS_PER_DAY as u32;
const HOUR: u32 = 3600;
/// Someone still at home this long after they should have left goes to work late.
pub(super) const LATE: u32 = 2 * HOUR;
/// Whoever gets to work after their shift, or back from a break near its end, stays this long.
const SHORTEST: u32 = HOUR / 2;
/// A break leaves this much work on either side of it.
const BEFORE_BREAK: u32 = 2 * HOUR;
const AFTER_BREAK: u32 = 3 * HOUR / 2;
/// Workers in a hundred who go out in their break on a given day: at noon, and in an evening.
const GO_OUT_AT_NOON: u64 = 45;
const GO_OUT_LATER: u64 = 25;
const SHIFT_SALT: u64 = 0x7368_6966;
const BREAK_SALT: u64 = 0x6c75_6e63;

/// Clock seconds since midnight: when someone leaves home for work, and when they stop, which is
/// past the end of the day for those who work into the next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::world) struct Shift {
    pub leaves: u32,
    pub ends: u32,
}

impl Shift {
    /// Clock seconds from leaving home until `now`; below 0 for up to three hours before.
    fn since_leaving(self, now: u32) -> i64 {
        let since = i64::from((now + DAY - self.leaves) % DAY);
        if since > i64::from(DAY - 3 * HOUR) {
            since - i64::from(DAY)
        } else {
            since
        }
    }

    /// Whether someone at home at `now` should leave for work, or did not get away in time.
    pub(super) fn due(self, now: u32) -> bool {
        // The clock reads a moment early after rounding to ticks.
        (-60..i64::from(LATE)).contains(&self.since_leaving(now))
    }

    /// Clock seconds from `now` until they set out for it next.
    pub(in crate::world) fn until(self, now: u32) -> u32 {
        (self.leaves + DAY - now % DAY) % DAY
    }

    /// Clock seconds someone who is at work at `now` stays.
    pub(in crate::world) fn left(self, now: u32) -> u32 {
        let left = i64::from(self.ends - self.leaves) - self.since_leaving(now);
        left.max(i64::from(SHORTEST)) as u32
    }

    /// Whether going straight on to work at `now` makes sense.
    pub(in crate::world) fn near(self, now: u32) -> bool {
        self.since_leaving(now) < i64::from(LATE)
    }

    /// Whether the time from `from` to `to`, on one day, is free of work and the way there.
    pub(in crate::world) fn free(self, from: u32, to: u32) -> bool {
        // The way home takes about as long as the way there.
        let (start, end) = (self.leaves, self.ends + HOUR);
        to <= start && (from + DAY >= end) || from >= end
    }

    /// Works at night: asleep in the morning.
    pub(in crate::world) fn nightly(self) -> bool {
        self.leaves >= 19 * HOUR
    }
}

impl World {
    pub(in crate::world) fn second_of_day(&self) -> u32 {
        clock_at(self.totals.tick, self.cfg.dt).second_of_day
    }

    /// `c`'s shift at their job.
    pub(in crate::world) fn shift(&self, c: CitizenId) -> Option<Shift> {
        self.citizens.job[c as usize].map(|job| self.shift_at(c, job))
    }

    /// The shift `c` has, or would have, at `job`.
    pub(in crate::world) fn shift_at(&self, c: CitizenId, job: BuildingId) -> Shift {
        let i = c as usize;
        let pick = mix(
            self.cfg.seed ^ SHIFT_SALT ^ u64::from(job) << 32,
            u64::from(c),
        ) % 100;
        // How early they are among those on the same shift, and how long they stay: drawn once
        // for each person.
        let early = self.citizens.departure[i].saturating_sub(LEAVES.start);
        // Six to nine hours, and the way there.
        let length = self.citizens.work_duration[i] * CLOCK_SECONDS_PER_SIM_SECOND as u32 + HOUR;
        self.shift_of(job, pick as u32, early, length)
    }

    /// The shift at `job` of someone who drew `pick` of 100, who is `early` seconds into `LEAVES`
    /// among those on the same one and is away from home for `length`.
    pub(in crate::world) fn shift_of(
        &self,
        job: BuildingId,
        pick: u32,
        early: u32,
        length: u32,
    ) -> Shift {
        let between = |from: u32, to: u32| {
            from + (u64::from(to - from) * u64::from(early) / u64::from(LEAVES.end - LEAVES.start))
                as u32
        };
        let quarter = HOUR / 4;
        let until_done = |leaves: u32| Shift {
            leaves,
            ends: leaves + length,
        };
        let zone = self.buildings.zone[job as usize];
        match zone {
            Zone::IndustrialLow | Zone::IndustrialHigh => match pick {
                0..32 => until_done(between(18 * quarter, 27 * quarter)),
                32..60 => until_done(between(27 * quarter, 35 * quarter)),
                60..80 => until_done(between(50 * quarter, 58 * quarter)),
                _ => until_done(between(80 * quarter, 92 * quarter)),
            },
            // Teachers are in before the children and stay after them.
            _ if zone.is_school() => Shift {
                leaves: between(26 * quarter, 30 * quarter),
                ends: between(61 * quarter, 67 * quarter),
            },
            _ => {
                let Some(shop) = self.venue(job) else {
                    // Offices: most in the morning, some late in it, a few who clean them
                    // in the evening, and those who mind them at night.
                    return match pick {
                        0..80 => until_done(between(25 * quarter, 37 * quarter)),
                        80..94 => until_done(between(37 * quarter, 45 * quarter)),
                        94..97 => until_done(between(82 * quarter, 90 * quarter)),
                        _ => {
                            let leaves = between(64 * quarter, 72 * quarter);
                            Shift {
                                leaves,
                                ends: leaves + 6 * HOUR,
                            }
                        }
                    };
                };
                let shut = shop.closes + HOUR / 4;
                let mut shift = match pick {
                    // Those who open, those who are there when it is busiest, those who close.
                    0..40 => until_done(between(shop.opens - HOUR, shop.opens + HOUR / 2)),
                    40..65 => until_done(between(10 * HOUR, 12 * HOUR)),
                    _ => Shift {
                        leaves: between(shut - 10 * HOUR, shut - 8 * HOUR),
                        ends: shut,
                    },
                };
                shift.ends = shift.ends.min(shut);
                shift
            }
        }
    }

    /// When `c`, on `shift`, goes out for a break on `day`, if they do: around noon, or in the
    /// evening for those who come in later. Nobody does at night.
    pub(super) fn break_at(&self, c: CitizenId, shift: Shift, day: u32) -> Option<u32> {
        let draw = mix(
            self.cfg.seed ^ BREAK_SALT ^ u64::from(day) << 32,
            u64::from(c),
        );
        let (chance, spread) = (draw % 100, (draw >> 16) as u32 % (5 * HOUR / 2));
        let (noon, evening) = (11 * HOUR + spread, 33 * HOUR / 2 + spread);
        let fits = |at: u32| shift.leaves + BEFORE_BREAK <= at && at + AFTER_BREAK <= shift.ends;
        if fits(noon) {
            (chance < GO_OUT_AT_NOON).then_some(noon)
        } else {
            (chance < GO_OUT_LATER && fits(evening)).then_some(evening)
        }
    }

    /// Whether it is time for `c`, at work, to go out for a break.
    pub(super) fn on_the_dot(&self, c: CitizenId) -> bool {
        let clock = clock_at(self.totals.tick, self.cfg.dt);
        self.shift(c)
            .and_then(|shift| self.break_at(c, shift, clock.day))
            .is_some_and(|at| at.abs_diff(clock.second_of_day) < 60)
    }

    /// Clock seconds `c`, at work now, stays: until their break if it is still to come and
    /// `break_ahead`, else until their shift ends.
    pub(super) fn work_left(&self, c: CitizenId, break_ahead: bool) -> u32 {
        let clock = clock_at(self.totals.tick, self.cfg.dt);
        let now = clock.second_of_day;
        let Some(shift) = self.shift(c) else {
            return SHORTEST;
        };
        if break_ahead
            && let Some(at) = self.break_at(c, shift, clock.day)
            && at > now + SHORTEST
        {
            return at - now;
        }
        shift.left(now)
    }
}
