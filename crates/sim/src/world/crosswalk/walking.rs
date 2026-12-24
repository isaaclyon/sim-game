use super::*;
use crate::agents::AgentState;
use crate::junction::Along;
use crate::road::{LaneId, RoadNetwork};
use crate::world::strolls::{End, Place};
use crate::world::transit::StopId;

/// Extra metres for the entire walk compared with implicit door access, including
/// both road widths if the walk changes sides twice.
const MAX_EXTRA: f32 = 60.;

#[derive(Serialize, Deserialize)]
pub(super) struct Walk {
    /// Relative to the directions of the first and last lanes.
    right: [bool; 2],
    legs: Vec<Leg>,
}
#[derive(Serialize, Deserialize)]
struct Leg {
    index: u32,
    lane: u32,
    on: Point,
    at: f32,
    /// Side at the start, then metres travelled across (negative while waiting).
    across: f32,
    done: bool,
}
/// From where `id` walks on one side of a lane's road to where they do on the other.
fn across(roads: &RoadNetwork, lane: LaneId, id: u32) -> f32 {
    [lane, lane ^ 1]
        .map(|l| Along::walking(roads, l, id).side)
        .iter()
        .sum()
}

impl World {
    /// Plans where a walk from `from` to `to`, or between stops, changes sides. False if there is
    /// no way to a platform.
    pub(in crate::world) fn plan_sides(
        &mut self,
        id: u32,
        from: u32,
        to: u32,
        off: Option<StopId>,
        board: Option<StopId>,
    ) -> bool {
        self.forget_walk(id);
        let a = id as usize;
        let path = &self.agents.path[a];
        let (first, last) = (path[0], path[path.len() - 1]);
        if self.needs_sides([first, last]) {
            let from = self.stroll_end(first, self.agents.pos[a], from, off);
            let to = self.stroll_end(last, self.agents.walk_end[a], to, board);
            return self.plan_stroll(id, from, to);
        }
        if self.crosswalks.sites.is_empty() {
            return true;
        }
        let path = &self.agents.path[a];
        let last = path.len() - 1;
        let (start, end) = (self.agents.pos[a], self.agents.walk_end[a]);
        let right = |b, s: Option<u32>, lane, at| {
            let p = self.stands_at(b, s);
            dist(p, self.roads.lane_point(lane, at, 1.))
                < dist(p, self.roads.lane_point(lane, at, -1.))
        };
        let right = [
            right(from, off, path[0], start),
            right(to, board, path[last], end),
        ];
        let mut legs = Vec::new();
        let mut budget = MAX_EXTRA;
        for i in [0, last].into_iter().take(if last == 0 { 1 } else { 2 }) {
            let (r1, r2) = (i != 0 || right[0], i != last || right[1]);
            if r1 == r2 {
                continue;
            }
            let lane = path[i];
            let len = self.roads.lane_len[lane as usize];
            let lo = if i == 0 { start } else { 0. };
            let hi = if i == last { end } else { len };
            // On one road compare both complete routes via the ends. On separate roads
            // compare the out-and-back distance from the wrong-side door to a road end.
            let via_end = if last == 0 {
                (lo + hi).min(2. * len - lo - hi)
            } else {
                let door = if i == 0 { lo } else { hi };
                hi - lo + 2. * door.min(len - door)
            };
            let width = across(&self.roads, lane, id);
            let mut best = via_end.min(hi - lo + budget - width);
            let mut choice = None;
            for site in &self.crosswalks.sites {
                if site.road != lane / 2 {
                    continue;
                }
                let at = self.along(lane, site.at);
                let metres = (at - lo).abs() + (at - hi).abs();
                if metres < best {
                    best = metres;
                    choice = Some(Leg {
                        index: i as u32,
                        lane,
                        on: site.on,
                        at,
                        across: -1.,
                        done: false,
                    });
                }
            }
            if let Some(leg) = choice {
                budget -= best - (hi - lo) + width;
                legs.push(leg);
            }
        }
        if !legs.is_empty() {
            self.crosswalks.walks.insert(id, Walk { right, legs });
        }
        true
    }

    /// Where a walk meets the road at building `b`, or at a stop, `pos` metres along `lane`.
    fn stroll_end(&self, lane: LaneId, pos: f32, b: u32, stop: Option<StopId>) -> End {
        let at = self.along(lane, pos);
        if let Some((of, m)) = stop.and_then(|s| self.transit.island(&self.roads, s)) {
            let place = Place::Platform(of, m);
            return End { at, place };
        }
        let p = self.stands_at(b, stop);
        let off = |side| dist(p, self.roads.lane_point(lane & !1, at, side));
        let place = Place::Side(off(1.) < off(-1.));
        End { at, place }
    }

    /// The middle of building `b`, or a stop.
    fn stands_at(&self, b: u32, stop: Option<StopId>) -> Point {
        if let Some(s) = stop {
            return self.transit.kerb(&self.roads, s);
        }
        let ring = self.buildings.footprint(b);
        let n = ring.len() as f32;
        let sum = |axis: fn(&Point) -> f32| ring.iter().map(axis).sum::<f32>() / n;
        (sum(|p| p.0), sum(|p| p.1))
    }
    /// A rider setting out from a door on the stripes joins behind the stop line,
    /// never in the middle of an active pedestrian phase.
    pub(in crate::world) fn bike_entry(&mut self, id: u32) {
        let a = id as usize;
        let lane = self.agents.lane[a];
        for s in &self.crosswalks.sites {
            if s.road == lane / 2 && !self.green_for_bikes(s, lane) {
                let at = self.along(lane, s.at);
                if (self.agents.pos[a] - at).abs() < lights::BIKE_LINE {
                    self.agents.pos[a] = at - lights::BIKE_LINE;
                }
            }
        }
    }
    pub(super) fn prune_walks(&mut self) {
        let sites = &self.crosswalks.sites;
        self.crosswalks.walks.retain(|&id, w| {
            // The road behind a walker may now be shorter (a reverse lane's
            // offset changes), even if it kept its ID. Only the route ahead matters.
            w.legs.retain(|leg| {
                leg.index >= self.agents.path_idx[id as usize]
                    // Over islands people go in stages.
                    && (sites.iter()).any(|s| {
                        s.on == leg.on && s.road == leg.lane / 2 && s.more.is_empty()
                    })
            });
            !w.legs.is_empty() && self.agents.state[id as usize] == AgentState::Walking
        });
        self.prune_strolls();
    }
    pub(in crate::world) fn forget_walk(&mut self, id: u32) {
        self.crosswalks.walks.remove(&id);
        self.strolls.remove(&id);
    }
    /// A door can be a few metres past the crossing. Walk back to it, and back from it.
    pub(in crate::world) fn midblock(&mut self, id: u32, speed: f32, ride: bool) -> bool {
        if self.crosswalks.sites.is_empty() {
            return false;
        }
        let a = id as usize;
        let lane = self.agents.lane[a];
        let pos = self.agents.pos[a];
        let step = speed * self.cfg.dt;
        if ride {
            for s in &self.crosswalks.sites {
                if s.road != lane / 2 || self.green_for_bikes(s, lane) {
                    continue;
                }
                let line = self.along(lane, s.at) - lights::BIKE_LINE;
                if self.agents.path_idx[a] as usize + 1 == self.agents.path[a].len()
                    && self.agents.walk_end[a] <= line
                {
                    continue;
                }
                if pos <= line && pos + step >= line {
                    self.agents.pos[a] = line;
                    self.agents.speed[a] = 0.;
                    return true;
                }
            }
            return false;
        }
        let Some(w) = self.crosswalks.walks.get_mut(&id) else {
            return false;
        };
        let Some(l) = w
            .legs
            .iter_mut()
            .find(|l| l.index == self.agents.path_idx[a] && l.lane == lane)
        else {
            return false;
        };
        let last = l.index as usize + 1 == self.agents.path[a].len();
        let end = self.agents.walk_end[a];
        if l.done {
            if last && pos > end {
                self.agents.pos[a] = (pos - step).max(end);
                return true;
            }
            return false;
        }
        if pos + step < l.at && (!last || pos + step < end) {
            return false;
        }
        self.agents.speed[a] = speed;
        if (pos - l.at).abs() > step {
            self.agents.pos[a] += step.copysign(l.at - pos);
            return true;
        }
        self.agents.pos[a] = l.at;
        let s = self
            .crosswalks
            .sites
            .iter_mut()
            .find(|s| s.on == l.on)
            .unwrap();
        if l.across < 0. {
            if !s.light.walk() {
                s.light.press();
                self.agents.speed[a] = 0.;
                return true;
            }
            l.across = 0.;
        }
        l.across += step;
        l.done = l.across >= across(&self.roads, lane, id);
        true
    }
    /// Whether `id` goes along the sidewalk on the right of their lane, or its left; None while
    /// out on a crosswalk.
    pub(in crate::world) fn keeps_right(&self, id: u32) -> Option<bool> {
        let Some(w) = self.crosswalks.walks.get(&id) else {
            return Some(true);
        };
        let index = self.agents.path_idx[id as usize];
        let Some(l) = w.legs.iter().find(|l| l.index == index) else {
            return Some(true);
        };
        let starts = index != 0 || w.right[0];
        (l.done || l.across < 0.).then_some(starts != l.done)
    }
    pub(in crate::world) fn sidewalk_pose(&self, id: u32) -> Option<[f32; 3]> {
        let a = id as usize;
        let lane = self.agents.lane[a];
        let at = self.agents.pos[a];
        let w = self.crosswalks.walks.get(&id)?;
        let l = w
            .legs
            .iter()
            .find(|l| l.index == self.agents.path_idx[a] && l.lane == lane)?;
        let right = l.index != 0 || w.right[0];
        // Where they walk on this side of the road and on the other.
        let [near, far] = [lane, lane ^ 1].map(|l| Along::walking(&self.roads, l, id).side);
        let [near, far] = if right { [near, far] } else { [far, near] };
        // Either side of the stripes the normal right sidewalk uses junction curves.
        if right && !l.done && at < l.at - 6. || !right && l.done && at > l.at + 6. {
            return None;
        }
        let sign = if right { 1. } else { -1. };
        let h = self.roads.lane_heading(lane, at);
        let crossing = !l.done && l.across >= 0.;
        let back = if l.done {
            l.index as usize + 1 == self.agents.path[a].len() && at > self.agents.walk_end[a]
        } else {
            at > l.at
        };
        let offset = if l.done {
            -far * sign
        } else {
            (near - l.across.max(0.)) * sign
        };
        // Keep groups visible at the button and on the stripes.
        let spread = ((id % 7) as f32 - 3.) * 0.35 * (1. - (at - l.at).abs() / 5.).max(0.);
        let (x, y) = self.roads.lane_point(lane, at + spread, offset);
        let angle = if crossing {
            sign * std::f32::consts::FRAC_PI_2
        } else if back {
            std::f32::consts::PI
        } else {
            0.
        };
        Some([x, y, h + angle])
    }
    pub(super) fn valid_walks(&self) -> bool {
        self.crosswalks.walks.iter().all(|(&id, w)| {
            let a = id as usize;
            self.agents.state.get(a) == Some(&AgentState::Walking)
                && (1..=2).contains(&w.legs.len())
                && w.legs.iter().all(|l| {
                    self.agents.path[a].get(l.index as usize) == Some(&l.lane)
                        && l.across.is_finite()
                        && l.at.is_finite()
                        && self.crosswalks.sites.iter().any(|s| {
                            s.on == l.on
                                && s.road == l.lane / 2
                                && (self.along(l.lane, s.at) - l.at).abs() < 0.1
                                && (l.done || l.across < 0. || !s.light.green())
                        })
                })
        })
    }
    pub(super) fn occupied(&self, on: Point) -> bool {
        self.crosswalks.walks.values().any(|w| {
            w.legs
                .iter()
                .any(|l| l.on == on && !l.done && l.across >= 0.)
        })
    }
}
