//! Where people go when it is neither home, work nor school (ADR 0081). `World::venue` is all
//! that choosing, opening hours and staffing know about a place, so a new kind of place needs
//! one more arm there. A place is a building, for saves, routes and doors alike.

use super::{ParkKind, World};
use crate::building::BuildingId;
use crate::citizen::{Activity, CitizenId, Traits, traits};
use crate::clock::{SECONDS_PER_DAY, Season, clock_at};
use crate::rng::mix;
use crate::zone::Zone;

const DAY: u32 = SECONDS_PER_DAY as u32;
const HOUR: u32 = 3600;
/// Nobody sets out for a place that shuts within this long of getting there, clock seconds.
const WORTH_IT: u32 = HOUR / 4;
/// How far people walk in a break, metres as the crow flies: most, and one in four. 150 m there
/// and back takes over an hour of the clock.
const BREAK_WALK_M: f32 = 150.0;
const LONG_BREAK_WALK_M: f32 = 300.0;
/// With nothing that near, one in `DRIVES_OUT` who came by car or bike takes it this far.
const BREAK_DRIVE_M: f32 = 1_200.0;
const BREAK_RIDE_M: f32 = 600.0;
const DRIVES_OUT: u64 = 3;
/// Children do not go farther out of their way after school.
const AFTER_SCHOOL_M: f32 = 300.0;
/// Children in a hundred who go somewhere before home on a given day.
const AFTER_SCHOOL_PERCENT: u64 = 25;
/// Adults in a hundred who mean to go out on a given day, without a job and with one. Those with
/// one go only if it falls in their free time.
const GO_OUT_PERCENT: u64 = 85;
const GO_OUT_WORKING_PERCENT: u64 = 60;
/// When they do.
const OUT_FROM: u32 = 9 * HOUR;
const OUT_UNTIL: u32 = 22 * HOUR;
/// One in this many goes out late instead, where a place is still open.
const NIGHT_OWLS: u64 = 10;
const LATE_FROM: u32 = 21 * HOUR;
const LATE_UNTIL: u32 = 24 * HOUR;
/// Whoever works nights gets up about now.
const NIGHT_WORKERS_RISE: u32 = 13 * HOUR;
/// Out, and there and back.
const OUTING: u32 = 2 * HOUR;
/// How much of its draw a beach keeps on a day that is not warm.
const COOL_DAY: f32 = 0.1;
/// And how much more than usual a warm day in summer gives it (ADR 0115).
const SUMMER_DAY: f32 = 4.0;
const VENUE_SALT: u64 = 0x7665_6e75;

/// Why someone goes out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::world) enum Purpose {
    /// A worker in their break.
    Lunch,
    /// An adult with something to buy.
    Errand,
    /// An adult with time to spare.
    Leisure,
    /// A child on the way home from school.
    AfterSchool,
}

/// A place to go.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::world) struct Venue {
    /// Clock seconds since midnight; past the end of the day for a place that shuts after it.
    pub opens: u32,
    pub closes: u32,
    /// How much people like it, by `Purpose`: 1 is a shop for someone with shopping to do, and
    /// twice as much brings people from twice as far. 0 is never.
    pub appeal: [f32; 4],
}

impl Venue {
    /// Whether it is open to someone who gets there at clock second `at`.
    fn open(self, at: u32) -> bool {
        let at = at % DAY;
        let open = |at| (self.opens..self.closes.saturating_sub(WORTH_IT)).contains(&at);
        open(at) || open(at + DAY)
    }
}

/// What `choose_destination` looks for.
#[derive(Clone, Copy, Debug)]
pub(in crate::world) enum Want {
    Job,
    /// Somewhere to go, open at clock second `at` and no farther than `within` metres.
    Outing {
        purpose: Purpose,
        at: u32,
        within: f32,
    },
}

#[cfg(test)]
impl Want {
    /// Shops at noon, whatever the clock says.
    pub const SHOPPING: Self = Self::Outing {
        purpose: Purpose::Errand,
        at: 12 * HOUR,
        within: f32::INFINITY,
    };
}

impl World {
    /// What building `b` is to someone going out; `None` if nobody goes there but to work or
    /// to live.
    pub(in crate::world) fn venue(&self, b: BuildingId) -> Option<Venue> {
        if let Some(kind) = self.park_kind(b) {
            let (opens, closes) = kind.hours();
            let mut appeal = kind.appeal();
            if kind == ParkKind::Beach {
                let day = clock_at(self.totals.tick, self.cfg.dt).day;
                let draw = match (self.warm_day(day), Season::of(day)) {
                    (false, _) => COOL_DAY,
                    (true, Season::Summer) => SUMMER_DAY,
                    (true, _) => 1.0,
                };
                appeal = appeal.map(|a| a * draw);
            }
            return Some(Venue {
                opens: u32::from(opens) * HOUR,
                closes: u32::from(closes) * HOUR,
                appeal,
            });
        }
        let zone = self.buildings.zone[b as usize];
        if !zone.is_shop() {
            return None;
        }
        let draw = mix(self.cfg.seed ^ VENUE_SALT, u64::from(b));
        let spread = |shift: u32, over: u32| (draw >> shift) as u32 % over;
        // One in four of the larger ones is a bar or a late shop.
        let late = zone != Zone::CommercialLow && draw.is_multiple_of(4);
        Some(Venue {
            opens: 8 * HOUR + spread(8, 3 * HOUR / 2),
            closes: if late { 24 * HOUR } else { 20 * HOUR } + spread(32, 2 * HOUR),
            appeal: [1.0, 1.0, 0.5, 0.5],
        })
    }

    /// How much `b` draws someone who wants an outing for `purpose` at `at`; 0 = not at all.
    pub(in crate::world) fn appeal(&self, b: BuildingId, purpose: Purpose, at: u32) -> f32 {
        self.venue(b)
            .filter(|v| v.open(at))
            .map_or(0.0, |v| v.appeal[purpose as usize])
    }

    /// The public spaces with as many people there or on their way as they hold.
    pub(in crate::world) fn full_parks(&self) -> Vec<BuildingId> {
        let mut parks: Vec<(BuildingId, u32)> = (self.parks.ids())
            .map(|i| (self.parks.building[i], self.parks.kind[i].capacity()))
            .collect();
        if parks.is_empty() {
            return Vec::new();
        }
        parks.sort_unstable();
        let p = &self.citizens;
        for i in 0..p.active.len() {
            let at = p.destination[i].unwrap_or(p.location[i]);
            if self.buildings.zone[at as usize] == Zone::PublicSpace
                && p.active[i]
                && let Ok(k) = parks.binary_search_by_key(&at, |park| park.0)
            {
                parks[k].1 = parks[k].1.saturating_sub(1);
            }
        }
        parks.retain(|park| park.1 == 0);
        parks.into_iter().map(|park| park.0).collect()
    }

    /// Whether `c` would go from `origin` to `b` for an outing: anywhere but a public space, and
    /// to one of those only on foot or by bike. A beach is worth the drive.
    pub(in crate::world) fn near_enough(
        &self,
        c: CitizenId,
        origin: BuildingId,
        b: BuildingId,
    ) -> bool {
        self.buildings.zone[b as usize] != Zone::PublicSpace
            || self.park_kind(b) == Some(ParkKind::Beach)
            || self.walkable(origin, b, self.citizens.walk_limit[c as usize])
            || self.rideable(c, origin, b)
    }

    /// Somewhere to go now for `purpose`.
    fn outing(&mut self, c: CitizenId, purpose: Purpose, within: f32) -> Option<BuildingId> {
        let want = Want::Outing {
            purpose,
            at: self.second_of_day() + HOUR / 4,
            within,
        };
        self.choose_destination(c, want)
    }

    /// Today's luck of `c`, the same all day.
    fn day_draw(&self, c: CitizenId, day: u32) -> u64 {
        traits::moment_draw(self.cfg.seed, c, traits::OUTING_SALT, u64::from(day))
    }

    /// When adult `c` goes out from home on `day`, if they do, and what for.
    pub(in crate::world) fn outing_on(&self, c: CitizenId, day: u32) -> Option<(u32, Purpose)> {
        let draw = self.day_draw(c, day);
        let (from, until) = if (draw >> 48).is_multiple_of(NIGHT_OWLS) {
            (LATE_FROM, LATE_UNTIL)
        } else {
            (OUT_FROM, OUT_UNTIL)
        };
        let at = from + (draw >> 8) as u32 % (until - from);
        let shift = self.shift(c);
        let base = match shift {
            None => GO_OUT_PERCENT,
            Some(_) => GO_OUT_WORKING_PERCENT,
        } as i32;
        let percent =
            (base + Traits::of(self.cfg.seed, c).outing_chance_delta()).clamp(5, 95) as u64;
        let free = shift
            .is_none_or(|s| s.free(at, at + OUTING) && (!s.nightly() || at >= NIGHT_WORKERS_RISE));
        let purpose = if (draw >> 40) % 5 < 2 {
            Purpose::Leisure
        } else {
            Purpose::Errand
        };
        (free && draw % 100 < percent).then_some((at, purpose))
    }

    /// Where `c`, at home, goes out to now.
    pub(in crate::world) fn go_out(&mut self, c: CitizenId, why: Purpose) -> Option<BuildingId> {
        self.outing(c, why, f32::INFINITY)
    }

    /// Where child `c`, done with school, goes before home.
    pub(in crate::world) fn after_school(&mut self, c: CitizenId) -> Option<BuildingId> {
        let day = clock_at(self.totals.tick, self.cfg.dt).day;
        if self.day_draw(c, day) % 100 >= AFTER_SCHOOL_PERCENT {
            return None;
        }
        self.outing(c, Purpose::AfterSchool, AFTER_SCHOOL_M)
    }

    /// Where `c` spends their break: near enough to walk, else for some a drive or ride away.
    pub(in crate::world) fn lunch(&mut self, c: CitizenId) -> Option<BuildingId> {
        let i = c as usize;
        let day = clock_at(self.totals.tick, self.cfg.dt).day;
        let draw = self.day_draw(c, day);
        let walk = if draw.is_multiple_of(4) {
            LONG_BREAK_WALK_M
        } else {
            BREAK_WALK_M
        };
        if let Some(near) = self.outing(c, Purpose::Lunch, walk) {
            return Some(near);
        }
        let far = match (self.citizens.car_out[i], self.citizens.bike_out[i]) {
            (true, _) => BREAK_DRIVE_M,
            (_, true) => BREAK_RIDE_M,
            _ => return None,
        };
        if !(draw >> 4).is_multiple_of(DRIVES_OUT) {
            return None;
        }
        self.outing(c, Purpose::Lunch, far)
    }

    /// Whether `c` is on their way to or from a break, or having it. Going back to work is a trip
    /// there that is not timed as a commute.
    pub(in crate::world) fn on_break(&self, c: CitizenId) -> bool {
        let i = c as usize;
        match self.citizens.activity[i] {
            Activity::Break => true,
            Activity::Work => {
                self.citizens.destination[i].is_some() && self.citizens.trip_start[i] == u64::MAX
            }
            _ => false,
        }
    }

    /// Whether `c` takes their car on the trip under way: it is out with them, and not left at
    /// work while they walk to a place nearby in their break.
    pub(in crate::world) fn takes_car(&self, c: CitizenId) -> bool {
        let i = c as usize;
        self.citizens.car_out[i]
            && !(self.on_break(c)
                && self.citizens.destination[i].is_some_and(|to| {
                    self.walkable(self.citizens.location[i], to, LONG_BREAK_WALK_M)
                }))
    }
}
