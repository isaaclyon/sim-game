//! The rush that is coming (ADR 0072). Whoever leaves for work first sees empty roads, and has
//! the jam form around them. So people ask those who leave when they do how long it took them
//! last time. Every worker's last trip to work is saved for their mood (ADR 0058), so this adds
//! nothing to saves.

use super::World;
use crate::citizen::CitizenId;
use crate::clock::{CLOCK_SECONDS_PER_SIM_SECOND, SECONDS_PER_DAY};

/// People who leave within this of now are asked, clock seconds.
const SAME_TIME_S: u32 = 10 * 60;
/// Fewer drivers than this say nothing.
const ENOUGH: u32 = 5;
/// How fast a car gets nearer to its goal on clear streets, junctions and corners included, m/s.
const CLEAR_SPEED: f32 = 9.0;

/// What a junction costs someone on a bike, seconds: slowing down for it, and the wait for a gap
/// in the traffic, for each time longer than on clear roads that cars take.
const JUNCTION_S: f32 = 1.0;
const GAP_S: f32 = 4.0;

/// How many steps of twice `SAME_TIME_S` ahead people are asked about: six hours.
const AHEAD: usize = 18;

/// What was found, and the tick that was in.
#[derive(Clone, Debug, Default)]
pub(super) struct Rush {
    tick: Option<u64>,
    /// For those who leave now, and at each later step of the clock; asked when wanted.
    slower: [Option<f32>; AHEAD],
    /// Junctions per metre of road, and the roads they were counted on.
    corners: f32,
    roads: Option<u32>,
    /// Everyone with a job by when they leave for it: put in order once, then kept so as people
    /// are taken on and let go, for this is asked at most hours of the day.
    pub(super) leaving: Option<Vec<(u32, CitizenId)>>,
}

impl World {
    /// How many times longer than on clear roads the drive to work took those who leave at this
    /// time of day, last time they went; 1 or more, and 1 where nobody can say.
    pub(super) fn rush(&mut self) -> f32 {
        self.rush_within(0.0)
    }

    /// The worst `rush` from now until `seconds` from now.
    pub(super) fn rush_within(&mut self, seconds: f32) -> f32 {
        let tick = Some(self.totals.tick);
        if self.rush.tick != tick {
            (self.rush.slower, self.rush.tick) = ([None; AHEAD], tick);
        }
        let step = (2 * SAME_TIME_S) as f32 / CLOCK_SECONDS_PER_SIM_SECOND as f32;
        let last = ((seconds / step).round() as usize).min(AHEAD - 1);
        (0..=last).fold(1.0, |worst, step| {
            let slower = self.rush.slower[step].unwrap_or_else(|| self.ask_around(step as u32));
            self.rush.slower[step] = Some(slower);
            f32::max(worst, slower)
        })
    }

    /// Seconds someone on a bike waits at junctions, per metre of the way.
    pub(super) fn held_up_s(&mut self) -> f32 {
        if self.rush.roads != Some(self.roads.version) {
            let roads =
                (0..self.roads.lane_count() as u32 / 2).filter(|&r| self.roads.is_road_active(r));
            let (n, metres) = roads.fold((0.0, 0.0), |(n, m), r| {
                (n + 1.0, m + self.roads.lane_len[r as usize * 2])
            });
            self.rush.roads = Some(self.roads.version);
            self.rush.corners = n / f32::max(metres, 1.0);
        }
        self.rush.corners * (JUNCTION_S + GAP_S * (self.rush() - 1.0))
    }

    /// `c` was just taken on, or is about to be let go.
    pub(super) fn note_job(&mut self, c: CitizenId, taken_on: bool) {
        let (Some(shift), Some(leaving)) = (self.shift(c), self.rush.leaving.as_mut()) else {
            return;
        };
        let entry = (shift.leaves, c);
        match leaving.binary_search(&entry) {
            Err(at) if taken_on => leaving.insert(at, entry),
            Ok(at) if !taken_on => {
                leaving.remove(at);
            }
            _ => {}
        }
    }

    pub(super) fn put_in_order(&self) -> Vec<(u32, CitizenId)> {
        let mut leaving: Vec<_> = (0..self.citizens.job.len() as CitizenId)
            .filter_map(|c| Some((self.shift(c)?.leaves, c)))
            .collect();
        leaving.sort_unstable();
        leaving
    }

    /// Asks those who leave `step` steps from now.
    fn ask_around(&mut self, step: u32) -> f32 {
        let leaving = match self.rush.leaving.take() {
            Some(leaving) => leaving,
            None => self.put_in_order(),
        };
        let day = SECONDS_PER_DAY as u32;
        let from = (self.second_of_day() + day - SAME_TIME_S + step * 2 * SAME_TIME_S) % day;
        let until = from + 2 * SAME_TIME_S;
        let at = |time: u32| leaving.partition_point(|&(leaves, _)| leaves < time);
        // The step may run past midnight.
        let today = &leaving[at(from)..at(until)];
        let tomorrow = &leaving[..at(until.saturating_sub(day))];
        let (mut drivers, mut took, mut clear) = (0, 0.0, 0.0);
        for &(_, c) in today.iter().chain(tomorrow) {
            if let Some((time, metres)) = self.last_drive(c) {
                drivers += 1;
                took += time;
                clear += metres / CLEAR_SPEED;
            }
        }
        self.rush.leaving = Some(leaving);
        if drivers < ENOUGH {
            1.0
        } else {
            f32::max(took / clear, 1.0)
        }
    }

    /// Seconds `c`'s last trip to work took and the metres there, if they drove. Nobody notes how
    /// they went: those who never ride and live too far off to walk drove, unless it took them as
    /// long as walking does.
    fn last_drive(&self, c: CitizenId) -> Option<(f32, f32)> {
        let (p, i) = (&self.citizens, c as usize);
        let minutes = p.commute[i];
        if minutes == 0 || !p.owns_car[i] || !p.active[i] {
            return None;
        }
        let (home, job) = (self.home_building(c), p.job[i]?);
        if self.ride_limit(c) > 0.0 || self.walkable(home, job, p.walk_limit[i]) {
            return None;
        }
        let time = f32::from(minutes) * 60.0 / CLOCK_SECONDS_PER_SIM_SECOND as f32;
        (time < self.walk_s(c, home, job)).then(|| (time, self.front_distance(home, job)))
    }
}
