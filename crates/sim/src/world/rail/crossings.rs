//! Level crossings (ADR 0118). Nobody places them: there is one wherever a road goes over the track.

use super::{TRAIN_HALF, World};
use crate::agents::AgentId;
use crate::geometry::{Point, dist, lerp};
use crate::rail::{HALF, Rail};
use crate::road::{LaneId, RoadClass, RoadId, RoadNetwork};
use crate::traffic::{SPACING, Track, braking};

/// The barriers come down this long before a train is there. For the first seconds of it only those
/// stop who can do so in time.
pub(super) const WARNING_S: f32 = 11.0;
const AMBER_S: f32 = 3.0;
/// From the edge of the railway's ground to the stop line, metres.
const LINE: f32 = 2.5;
/// Floats per crossing in `World::write_level_crossings`.
pub const LEVEL_CROSSING_STRIDE: usize = 6;

pub(super) struct Crossing {
    pub road: RoadId,
    /// Metres along the road's lane `2k`, and along the line.
    pub at: f32,
    on_line: f32,
    /// From the middle of the track to the stop lines along the road, metres.
    line: f32,
    pub closed: bool,
    /// Nobody may still slip through.
    shut: bool,
}

/// Metres along lane `2k` of the road, metres along the line and the sine of the angle between them,
/// wherever `road` crosses the track.
fn on_road(net: &RoadNetwork, rail: &Rail, road: RoadId) -> Vec<(f32, f32, f32)> {
    if rail.is_empty() {
        return Vec::new();
    }
    let mut from = 0.0;
    let mut out = Vec::new();
    for (_, a, _, b) in net.shape(road).segments() {
        let length = dist(a, b);
        for (t, at, sine) in rail.crossings(a, b) {
            out.push((net.road_offset(road, lerp(a, b, t)), at, sine.max(0.3)));
        }
        from += length;
    }
    debug_assert!(out.iter().all(|c| c.0 <= from + 1.0));
    out
}

impl World {
    pub(super) fn find_crossings(&self) -> Vec<Crossing> {
        let (net, rail) = (&self.roads, &self.land.rail);
        (net.active_roads())
            .flat_map(|road| on_road(net, rail, road).into_iter().map(move |c| (road, c)))
            .map(|(road, (at, on_line, sine))| Crossing {
                road,
                at,
                on_line,
                line: HALF / sine + LINE,
                closed: false,
                shut: false,
            })
            .collect()
    }

    /// Closes and opens the barriers, and holds the cars before them. A car stops too while the
    /// queue beyond leaves it no room clear of the track.
    pub(in crate::world) fn tick_level_crossings(&mut self) {
        if self.railway.crossings.is_empty() {
            return;
        }
        let now = self.trains(0.0);
        let soon = self.trains(WARNING_S);
        let next = self.trains(WARNING_S - AMBER_S);
        for c in 0..self.railway.crossings.len() {
            let x = &self.railway.crossings[c];
            let on_line = x.on_line;
            // Whether a train that has not gone by yet is there by `later`.
            let comes = |later: &[super::Train]| {
                later.iter().any(|t| {
                    let way = if t.on { 1.0 } else { -1.0 };
                    let reached = way * (t.at - on_line) + TRAIN_HALF + 5.0 > 0.0;
                    let was = now.iter().find(|n| n.number == t.number).unwrap_or(t);
                    reached && way * (was.at - on_line) < TRAIN_HALF + 5.0
                })
            };
            let (closed, shut) = (comes(&soon), comes(&next));
            let (road, at, line) = (x.road, x.at, x.line);
            let x = &mut self.railway.crossings[c];
            (x.closed, x.shut) = (closed, shut);
            for lane in [2 * road, 2 * road + 1] {
                let centre = self.along(lane, at);
                self.hold_cars(lane, centre, line, closed, shut);
            }
        }
    }

    fn hold_cars(&mut self, lane: LaneId, centre: f32, line: f32, closed: bool, shut: bool) {
        for track in Track::of(&self.roads, lane) {
            let mut ahead = f32::INFINITY;
            for j in 0..self.traffic.queue(track).len() {
                let agent = self.traffic.queue(track)[j];
                let a = agent as usize;
                let pos = self.agents.pos[a];
                let left = centre - line - pos;
                let blocked = ahead < centre + line + SPACING;
                let stops = shut || left >= braking(self.agents.speed[a]);
                if left >= 0.0 && (blocked || closed && stops) {
                    self.traffic.stop_at(track, agent, centre - line);
                }
                ahead = pos;
            }
        }
    }

    /// Whether someone on foot or on a bike who goes `step` metres on has to wait at a barrier.
    pub(in crate::world) fn held_by_train(&self, agent: AgentId, step: f32) -> bool {
        let a = agent as usize;
        let (lane, pos) = (self.agents.lane[a], self.agents.pos[a]);
        let last = self.agents.path_idx[a] as usize + 1 == self.agents.path[a].len();
        self.railway.crossings.iter().any(|c| {
            if c.road != lane / 2 || !c.closed {
                return false;
            }
            let line = self.along(lane, c.at) - c.line;
            pos <= line && pos + step > line && !(last && self.agents.walk_end[a] <= line)
        })
    }

    /// Whether a crosswalk, a bus stop or the like `at` metres along `road` would be too near a level crossing.
    pub(in crate::world) fn by_level_crossing(
        &self,
        net: &RoadNetwork,
        road: RoadId,
        at: f32,
        room: f32,
    ) -> bool {
        (on_road(net, &self.land.rail, road).iter())
            .any(|&(c, _, sine)| (c - at).abs() < HALF / sine + LINE + room)
    }

    /// Each level crossing's road, how far along its lane `2k` it is, and the metres of it to keep free.
    pub(in crate::world) fn level_crossings(
        &self,
    ) -> impl Iterator<Item = (RoadId, f32, f32)> + '_ {
        (self.railway.crossings.iter()).map(|c| (c.road, c.at, 2.0 * c.line))
    }

    /// `[x, y, heading, line, half_width, closed]` per level crossing: the middle of the track, the road's
    /// heading there, metres to the stop lines either way, half the road with its sidewalks, and 1 while
    /// the barriers are down.
    pub fn write_level_crossings(&self, out: &mut Vec<f32>) {
        out.clear();
        for c in &self.railway.crossings {
            let (x, y): Point = self.roads.lane_point(2 * c.road, c.at, 0.0);
            let class: RoadClass = self.roads.road_class(c.road);
            out.extend([
                x,
                y,
                self.roads.lane_heading(2 * c.road, c.at),
                c.line,
                crate::frontage::taken(class),
                f32::from(c.closed),
            ]);
        }
    }
}
