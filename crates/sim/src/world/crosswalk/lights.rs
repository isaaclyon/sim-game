use super::*;
use crate::traffic::{SPACING, Track};

/// Seconds: minimum car green, button latency and the window to leave the kerb.
const GREEN: f32 = 15.;
const DELAY: f32 = 3.;
const WALK: f32 = 4.;
/// Centres stay at least this far from the stripes' centre. Bikes are shorter.
const LINE: f32 = 6.;
pub(super) const BIKE_LINE: f32 = 4.;

#[derive(Default, Serialize, Deserialize)]
pub(super) struct Light {
    age: f32,
    call: Option<f32>,
    red: bool,
    /// None during vehicle green and while the last vehicles clear on red.
    /// Some during the walk invitation and the following clearance interval.
    elapsed: Option<f32>,
}
impl Light {
    pub(super) fn valid(&self) -> bool {
        let seconds = |s: f32| s.is_finite() && s >= 0.;
        seconds(self.age)
            && self.call.is_none_or(seconds)
            && self.elapsed.is_none_or(seconds)
            && (self.red || self.elapsed.is_none())
    }
    pub(super) fn green(&self) -> bool {
        !self.red
    }
    pub(super) fn walk(&self) -> bool {
        self.elapsed.is_some_and(|t| t < WALK)
    }
    pub(super) fn press(&mut self) {
        self.call.get_or_insert(0.);
    }
    fn step(&mut self, dt: f32, clear: bool, occupied: bool, width: f32) {
        self.age = (self.age + dt).min(GREEN);
        if let Some(wait) = &mut self.call {
            *wait += dt;
        }
        if !self.red {
            if self.age >= GREEN && self.call.is_some_and(|t| t >= DELAY) {
                self.red = true;
            }
        } else if let Some(t) = &mut self.elapsed {
            *t += dt;
            if *t >= WALK + width / 1.2 + 1. && !occupied {
                self.red = false;
                self.elapsed = None;
                self.age = 0.;
            }
        } else if clear {
            self.elapsed = Some(0.);
            self.call = None;
        }
    }
}
impl World {
    pub(in crate::world) fn tick_crosswalks(&mut self) {
        if self.crosswalks.sites.is_empty() {
            return;
        }
        for i in 0..self.crosswalks.sites.len() {
            let s = &self.crosswalks.sites[i];
            let road = s.road;
            let (lo, hi) = (2 * road, 2 * road + 1);
            let at = [s.at, self.along(hi, s.at)];
            let draining = s.light.red && s.light.elapsed.is_none();
            let mut clear = draining;
            for (lane, centre) in [(lo, at[0]), (hi, at[1])] {
                if !clear {
                    break;
                }
                let within = |a: u32| {
                    let p = self.agents.pos[a as usize];
                    p > centre - LINE && p < centre + LINE
                };
                if self.traffic.cars(lane).any(within)
                    || self.walking.iter().any(|&a| {
                        self.agents.lane[a as usize] == lane
                            && self.agents.citizen[a as usize]
                                .is_some_and(|c| self.citizens.bike_out[c as usize])
                            && self.agents.pos[a as usize] > centre - BIKE_LINE
                            && self.agents.pos[a as usize] < centre + BIKE_LINE
                    })
                {
                    clear = false
                }
            }
            let occupied = s.light.elapsed.is_some() && self.occupied(s.on);
            let light = &mut self.crosswalks.sites[i].light;
            light.step(
                self.cfg.dt,
                clear,
                occupied,
                2. * self.roads.road_class(road).kerb(),
            );
            for (lane, centre) in [(lo, at[0]), (hi, at[1])] {
                for track in Track::of(&self.roads, lane) {
                    let mut ahead = f32::INFINITY;
                    for j in 0..self.traffic.queue(track).len() {
                        let agent = self.traffic.queue(track)[j];
                        let pos = self.agents.pos[agent as usize];
                        // Keep the box clear on green too: there must be a whole space beyond it.
                        let blocked = ahead < centre + LINE + SPACING;
                        // A siren can go through the draining red, not through people.
                        let emergency = self.fire.is_truck(agent) && light.elapsed.is_none();
                        if pos <= centre - LINE && (blocked || !light.green() && !emergency) {
                            self.traffic.stop_at(track, agent, centre - LINE);
                        }
                        ahead = pos;
                    }
                }
            }
        }
    }
}
