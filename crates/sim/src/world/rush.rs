//! The rush that is coming (ADR 0072). Whoever leaves for work first sees empty roads, and has
//! the jam form around them. So people ask those who leave when they do how long it took them
//! last time. Every worker's last trip to work is saved for their mood (ADR 0058), so this adds
//! nothing to saves.

use super::World;
use crate::building::BuildingId;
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
    /// For those who leave now, and at each later step of the clock.
    slower: [f32; AHEAD],
    /// Junctions per metre of road, and the roads they were counted on.
    corners: f32,
    roads: Option<u32>,
    /// Per citizen, a job and when they leave for it: worked out once, asked every tick.
    leaves: Vec<Option<(BuildingId, u32)>>,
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
            self.note_shifts();
            (self.rush.slower, self.rush.tick) = (self.ask_around(), tick);
        }
        let step = (2 * SAME_TIME_S) as f32 / CLOCK_SECONDS_PER_SIM_SECOND as f32;
        let last = ((seconds / step).round() as usize).min(AHEAD - 1);
        self.rush.slower[..=last]
            .iter()
            .copied()
            .fold(1.0, f32::max)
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

    /// Brings `leaves` up to date with who works where.
    fn note_shifts(&mut self) {
        self.rush.leaves.resize(self.citizens.job.len(), None);
        for i in 0..self.citizens.job.len() {
            let job = self.citizens.job[i];
            if self.rush.leaves[i].map(|(at, _)| at) != job {
                self.rush.leaves[i] = job.map(|b| (b, self.shift_at(i as CitizenId, b).leaves));
            }
        }
    }

    fn ask_around(&self) -> [f32; AHEAD] {
        let (now, day) = (self.second_of_day(), SECONDS_PER_DAY as u32);
        let c = &self.citizens;
        let mut asked = [(0, 0.0, 0.0); AHEAD];
        for (i, &minutes) in c.commute.iter().enumerate() {
            let Some(job) = c.job[i].filter(|_| minutes > 0 && c.owns_car[i] && c.active[i]) else {
                continue;
            };
            let leaves = self.rush.leaves[i].map_or(0, |(_, leaves)| leaves);
            let step = ((leaves + SAME_TIME_S + day - now) % day / (2 * SAME_TIME_S)) as usize;
            if step >= AHEAD {
                continue;
            }
            // Nobody notes how they went. Those who never ride and live too far off to walk
            // drove, unless it took them as long as walking does.
            let home = self.home_building(i as CitizenId);
            if self.ride_limit(i as CitizenId) > 0.0 || self.walkable(home, job, c.walk_limit[i]) {
                continue;
            }
            let time = f32::from(minutes) * 60.0 / CLOCK_SECONDS_PER_SIM_SECOND as f32;
            if time >= self.walk_s(i as CitizenId, home, job) {
                continue;
            }
            let (drivers, took, clear) = &mut asked[step];
            *drivers += 1;
            *took += time;
            *clear += self.front_distance(home, job) / CLEAR_SPEED;
        }
        asked.map(|(drivers, took, clear)| {
            if drivers < ENOUGH {
                1.0
            } else {
                f32::max(took / clear, 1.0)
            }
        })
    }
}
