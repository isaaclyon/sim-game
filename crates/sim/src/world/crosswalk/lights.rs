use super::*;
use crate::road::{LaneId, Stage};
use crate::traffic::{SPACING, Track};

/// Seconds: minimum car green, button latency and the window to leave the kerb.
const GREEN: f32 = 15.;
const DELAY: f32 = 3.;
const WALK: f32 = 4.;
/// Centres stay at least this far from the stripes' centre. Bikes are shorter.
const LINE: f32 = 6.;
pub(super) const BIKE_LINE: f32 = 4.;

#[derive(Default, Serialize, Deserialize)]
pub(in crate::world) struct Light {
    age: f32,
    call: Option<f32>,
    red: bool,
    /// None during vehicle green and while the last vehicles clear on red.
    /// Some during the walk invitation and the following clearance interval.
    elapsed: Option<f32>,
}
impl Light {
    #[cfg(test)]
    pub(super) fn spoil(&mut self) {
        self.age = f32::NAN;
    }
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
        for i in 0..self.crosswalks.sites.len() {
            let lane = 2 * self.crosswalks.sites[i].road;
            if self.has_islands(lane) {
                for (k, stage) in self.stages(lane).into_iter().enumerate() {
                    self.tick_stage(i, k, stage);
                }
            } else {
                let half = self.roads.lane_class(lane).half_m();
                self.tick_stage(i, 0, Stage::whole(half));
            }
        }
    }

    /// The light over one stage of site `i`: the tracks it covers and nobody else.
    fn tick_stage(&mut self, i: usize, k: usize, stage: Stage) {
        let s = &self.crosswalks.sites[i];
        let (road, on) = (s.road, s.on);
        let whole = stage.tracks == [u8::MAX; 2];
        let (lo, hi) = (2 * road, 2 * road + 1);
        let sides = [
            (lo, s.at, stage.tracks[0]),
            (hi, self.along(hi, s.at), stage.tracks[1]),
        ];
        let Some(light) = s.lights().nth(k) else {
            return;
        };
        let draining = light.red && light.elapsed.is_none();
        let clear = draining
            && sides.iter().all(|&(lane, centre, tracks)| {
                let within = |&a: &u32| (self.agents.pos[a as usize] - centre).abs() < LINE;
                let on = |t: &Track| tracks & 1 << t.index != 0;
                let cars = Track::of(&self.roads, lane).filter(on);
                let rides = |a: &u32| {
                    let a = *a as usize;
                    self.agents.lane[a] == lane
                        && (self.agents.pos[a] - centre).abs() < BIKE_LINE
                        && self.agents.citizen[a]
                            .is_some_and(|c| self.citizens.bike_out[c as usize])
                };
                let bikes = whole || self.rides_over(lane, stage);
                !(cars.into_iter()).any(|t| self.traffic.queue(t).iter().any(within))
                    && !(bikes && self.walking.iter().any(rides))
            });
        let waits = light.elapsed.is_some();
        let occupied = waits && (whole && self.occupied(on) || self.strolls_over(on, k));
        let width = if whole {
            2. * self.roads.road_class(road).kerb()
        } else {
            stage.hi - stage.lo
        };
        let dt = self.cfg.dt;
        let light = self.crosswalks.sites[i].light_mut(k).expect("found above");
        light.step(dt, clear, occupied, width);
        let (green, walking) = (light.green(), light.elapsed.is_some());
        for (lane, centre, tracks) in sides {
            for track in Track::of(&self.roads, lane) {
                if tracks & 1 << track.index == 0 {
                    continue;
                }
                let mut ahead = f32::INFINITY;
                for j in 0..self.traffic.queue(track).len() {
                    let agent = self.traffic.queue(track)[j];
                    let pos = self.agents.pos[agent as usize];
                    // Keep the box clear on green too: there must be a whole space beyond it.
                    let blocked = ahead < centre + LINE + SPACING;
                    // A siren can go through the draining red, not through people.
                    let emergency = self.fire.is_truck(agent) && !walking;
                    if pos <= centre - LINE && (blocked || !green && !emergency) {
                        self.traffic.stop_at(track, agent, centre - LINE);
                    }
                    ahead = pos;
                }
            }
        }
    }

    /// Whether riders on `lane` pass over `stage`, given along the road's lane `2k`.
    fn rides_over(&self, lane: LaneId, stage: Stage) -> bool {
        let stage = if lane.is_multiple_of(2) {
            stage
        } else {
            stage.turned()
        };
        let at = self.roads.side(lane).rider_m();
        stage.lo <= at && at <= stage.hi
    }

    /// Whether the light of `site` that riders on `lane` go by is green.
    pub(super) fn green_for_bikes(&self, site: &Site, lane: LaneId) -> bool {
        if site.more.is_empty() {
            return site.light.green();
        }
        let stages = self.stages(site.road * 2).into_iter().zip(site.lights());
        (stages.into_iter())
            .filter(|&(stage, _)| self.rides_over(lane, stage))
            .all(|(_, light)| light.green())
    }
}
