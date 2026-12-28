//! A* over the lane graph. Cost is free-flow travel time, raised by a small per-driver
//! amount (ADR 0024), plus what junctions, turns and the cars in the way take (ADR 0071), so
//! routes prefer fast main roads until they back up. Long trips search only main roads in their middle (ADR 0017). Walks search
//! plain distance over every road (ADR 0026), rides how long it feels (ADR 0070).

use std::cmp::Ordering;
use std::collections::BinaryHeap;

use crate::road::{LaneId, MAIN_SPEED, NodeId, RoadNetwork};

mod cost;
mod rejoin;

pub use cost::queue_delay;
pub use rejoin::Blocked;

/// Weighted A*: the search aims at the trip's end this much harder than the fastest limit allows.
/// Trips average little more than half that limit, so it is close to the time really left.
const HEURISTIC_WEIGHT: f32 = 1.75;
/// Straight-line distance from a trip's start or end within which it may use local streets.
/// Farther from both, the search follows main roads only, the way a driver heads for the
/// nearest main road, rides it, and leaves it near the destination (ADR 0017, 0071).
pub const MAIN_ROAD_REACH: f32 = 800.0;
/// Most a driver's taste raises a lane's free-flow time, as a fraction. Each driver sees each
/// lane as up to this much slower, fixed per driver and lane, so drivers split over routes
/// that cost about the same instead of all taking the single cheapest (ADR 0024).
pub const ROUTE_NOISE: f32 = 0.2;

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Drive,
    /// Costs are metres: no speeds, taste or congestion.
    Walk,
    /// Costs are felt metres (`RoadClass::felt`), up to the most a rider takes.
    Ride(f32),
}

/// What one search pays per lane.
struct Costs<'a> {
    net: &'a RoadNetwork,
    delay: &'a [f32],
    driver: Option<u64>,
    mode: Mode,
    turns: &'a cost::Turns,
    /// How much the driver minds turning: 1 is what turns really take.
    turn_taste: f32,
    /// The lane it takes from where the search ends, or `LaneId::MAX`.
    last: LaneId,
}

/// Where a drive starts.
pub struct Start {
    pub node: NodeId,
    /// The lane it comes to `node` by, or `LaneId::MAX`.
    pub came: LaneId,
    /// Lanes it may not take from there.
    pub closed: Vec<LaneId>,
}

impl Start {
    pub fn at(node: NodeId) -> Self {
        Self {
            node,
            came: LaneId::MAX,
            closed: Vec::new(),
        }
    }
}

impl Costs<'_> {
    /// Seconds to drive `lane`, reached `g` seconds into the trip: free-flow time scaled by the
    /// driver's taste, plus congestion. Metres for walks.
    fn lane(&self, lane: LaneId, g: f32) -> f32 {
        let l = lane as usize;
        match self.mode {
            Mode::Drive => {}
            Mode::Walk => return self.net.lane_len[l],
            Mode::Ride(_) => return self.net.lane_len[l] * self.net.felt(lane),
        }
        let mut time = self.net.lane_len[l] / self.net.lane_speed[l];
        time *= cost::dislike(self.net.lane_class(lane));
        if let Some(driver) = self.driver {
            // Top 24 bits as a uniform [0, 1), as `Rng::unit` does.
            let unit = (crate::rng::mix(driver, u64::from(lane)) >> 40) as f32 / (1 << 24) as f32;
            time *= 1.0 + ROUTE_NOISE * unit;
        }
        let tracks = self.net.main_tracks(lane, false).len() as f32;
        time + self.delay.get(l).unwrap_or(&0.0) / tracks * cost::still_there(g)
    }

    /// `lane`, with the turn onto it from `came` (`LaneId::MAX` where a trip starts) and the
    /// junction at its end, unless the trip ends there first.
    fn step(&self, came: LaneId, lane: LaneId, to: NodeId, g: f32) -> f32 {
        let mut cost = self.lane(lane, g);
        if self.mode == Mode::Drive {
            if came != LaneId::MAX {
                cost += self.turns.turn(came, lane) * self.turn_taste;
            }
            if self.net.lane_to[lane as usize] != to {
                cost += self.turns.wait(lane);
            } else if self.last != LaneId::MAX {
                let turn = self.turns.turn(lane, self.last);
                cost += self.turns.wait(lane) + turn * self.turn_taste;
            }
        }
        cost
    }
}

/// Reusable search state. Buffers persist between searches and a generation stamp marks
/// which entries are current, so a search never pays to clear per-node arrays.
#[derive(Default)]
pub struct Pathfinder {
    g: Vec<f32>,
    via: Vec<LaneId>,
    stamp: Vec<u32>,
    generation: u32,
    open: BinaryHeap<Open>,
    /// Shared scratch for tracing a route backwards before sizing the driver's copy.
    reverse: Vec<LaneId>,
    /// Nodes expanded by the most recent search.
    pub last_expanded: u32,
    // `rejoin` only: the route position of each node on the old route, and suffix costs.
    on_route: Vec<u32>,
    route_stamp: Vec<u32>,
    rest: Vec<f32>,
    /// What turns and junctions cost, kept until the roads change.
    turns: cost::Turns,
}

#[derive(PartialEq)]
struct Open {
    f: f32,
    g: f32,
    node: NodeId,
}

impl Eq for Open {}

impl Ord for Open {
    fn cmp(&self, other: &Self) -> Ordering {
        // BinaryHeap is a max-heap, so compare reversed to pop the lowest f first.
        // Node id breaks ties so results never depend on heap internals.
        other
            .f
            .total_cmp(&self.f)
            .then_with(|| other.node.cmp(&self.node))
    }
}

impl PartialOrd for Open {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Pathfinder {
    /// Writes the lanes from `from` to `to` into `out`. Returns false if `to` is unreachable.
    /// `delay` is extra seconds per lane (congestion), shared between its tracks; lanes past its end
    /// cost nothing extra.
    /// `driver` seeds the driver's route taste (`ROUTE_NOISE`); `None` uses plain travel times.
    ///
    /// Farther than `MAIN_ROAD_REACH` from both ends, only main roads are searched. If that
    /// finds no route (no main road near an end, or none linking them), the search runs again
    /// over every road, so a reachable destination is always found.
    pub fn find(
        &mut self,
        net: &RoadNetwork,
        delay: &[f32],
        driver: Option<u64>,
        from: NodeId,
        to: NodeId,
        out: &mut Vec<LaneId>,
    ) -> bool {
        self.find_from(net, delay, driver, &Start::at(from), to, None, out)
    }

    /// `find` for a drive that comes to its first junction, or leaves its final one for `last`, by a
    /// lane that is not part of the search.
    #[allow(clippy::too_many_arguments)] // Those of `find`.
    pub fn find_from(
        &mut self,
        net: &RoadNetwork,
        delay: &[f32],
        driver: Option<u64>,
        start: &Start,
        to: NodeId,
        last: Option<LaneId>,
        out: &mut Vec<LaneId>,
    ) -> bool {
        self.last_expanded = 0;
        let mut turns = std::mem::take(&mut self.turns);
        turns.sync(net);
        let costs = Costs {
            net,
            delay,
            driver,
            mode: Mode::Drive,
            turns: &turns,
            turn_taste: driver.map_or(1.0, cost::turn_taste),
            last: last.unwrap_or(LaneId::MAX),
        };
        let found = (net.has_main_roads() && self.search(&costs, start, to, MAIN_ROAD_REACH, out))
            || self.search(&costs, start, to, f32::INFINITY, out);
        self.turns = turns;
        found
    }

    /// Seconds a car takes along `path`, from `start` metres along its first lane to `end` along
    /// its last, as the queues are now: what `find` adds up, without a driver's tastes.
    pub fn drive_s(
        &mut self,
        net: &RoadNetwork,
        crawl: impl Fn(LaneId) -> f32,
        path: &[LaneId],
        start: f32,
        end: f32,
    ) -> f32 {
        self.turns.sync(net);
        let mut time = 0.0;
        for (i, &lane) in path.iter().enumerate() {
            let l = lane as usize;
            let from = if i == 0 { start } else { 0.0 };
            let last = i + 1 == path.len();
            let to = if last { end } else { net.lane_len[l] };
            time += (to - from).max(0.0) / net.lane_speed[l] * crawl(lane);
            if !last {
                time += self.turns.wait(lane) + self.turns.turn(lane, path[i + 1]);
            }
        }
        time
    }

    /// Writes the shortest walk by distance from `from` to `to` into `out`, over every road in
    /// either direction (sidewalks run both ways). Returns false if `to` is unreachable.
    pub fn find_walk(
        &mut self,
        net: &RoadNetwork,
        from: NodeId,
        to: NodeId,
        out: &mut Vec<LaneId>,
    ) -> bool {
        self.last_expanded = 0;
        let costs = Costs {
            net,
            delay: &[],
            driver: None,
            mode: Mode::Walk,
            turns: &cost::Turns::default(),
            turn_taste: 1.0,
            last: LaneId::MAX,
        };
        self.search(&costs, &Start::at(from), to, f32::INFINITY, out)
    }

    /// Writes the calmest ride from `from` to `to` into `out`, over every road in either
    /// direction, if one feels no longer than `limit` metres.
    pub fn find_ride(
        &mut self,
        net: &RoadNetwork,
        from: NodeId,
        to: NodeId,
        limit: f32,
        out: &mut Vec<LaneId>,
    ) -> bool {
        self.last_expanded = 0;
        let costs = Costs {
            net,
            delay: &[],
            driver: None,
            mode: Mode::Ride(limit),
            turns: &cost::Turns::default(),
            turn_taste: 1.0,
            last: LaneId::MAX,
        };
        self.search(&costs, &Start::at(from), to, f32::INFINITY, out)
    }

    /// Trace the winning chain once. Let one search buffer grow geometrically, not a
    /// quarter of a million agents' routes. A shorter trip reuses the space already there.
    fn trace(&mut self, net: &RoadNetwork, from: NodeId, mut node: NodeId, out: &mut Vec<LaneId>) {
        debug_assert!(out.is_empty());
        self.reverse.clear();
        while node != from {
            let lane = self.via[node as usize];
            self.reverse.push(lane);
            node = net.lane_from[lane as usize];
        }
        out.reserve_exact(self.reverse.len());
        out.extend(self.reverse.iter().rev().copied());
    }

    /// A* from `from` to `to` that leaves nodes farther than `reach` from both ends only by
    /// main roads. Adds its expanded nodes to `last_expanded`.
    fn search(
        &mut self,
        costs: &Costs,
        start: &Start,
        to: NodeId,
        reach: f32,
        out: &mut Vec<LaneId>,
    ) -> bool {
        out.clear();
        let from = start.node;
        let net = costs.net;
        self.begin(net.node_count());

        let (fx, fy) = (net.node_x[from as usize], net.node_y[from as usize]);
        let (tx, ty) = (net.node_x[to as usize], net.node_y[to as usize]);
        // Straight-line distance at the fastest speed limit never overestimates (delays and
        // route noise never lower a cost). Inflating it trades up to HEURISTIC_WEIGHT× route
        // cost for far fewer expansions, which matters once congestion delays make the plain
        // bound loose.
        // Walks are short and must look direct, so their search is exact.
        let drive = costs.mode == Mode::Drive;
        let most = match costs.mode {
            Mode::Ride(limit) => limit,
            _ => f32::INFINITY,
        };
        let scale = if !drive {
            1.0
        } else {
            HEURISTIC_WEIGHT / MAIN_SPEED
        };
        let h = |node: NodeId| {
            let i = node as usize;
            (net.node_x[i] - tx).hypot(net.node_y[i] - ty) * scale
        };
        let reach2 = reach * reach;
        let local = |node: NodeId| {
            let (x, y) = (net.node_x[node as usize], net.node_y[node as usize]);
            let d2 = |px: f32, py: f32| (x - px) * (x - px) + (y - py) * (y - py);
            d2(fx, fy) <= reach2 || d2(tx, ty) <= reach2
        };

        self.open.clear();
        self.visit(from, 0.0, start.came);
        self.open.push(Open {
            f: h(from),
            g: 0.0,
            node: from,
        });

        while let Some(Open { f, g, node }) = self.open.pop() {
            if f > most {
                break; // Every way there feels too long.
            }
            if node == to {
                self.trace(net, from, to, out);
                return true;
            }
            if g > self.g[node as usize] {
                continue; // stale heap entry; a cheaper route to this node was found later
            }
            self.last_expanded += 1;
            let main_only = !local(node);
            let came = self.via[node as usize];
            for &lane in net.out_lanes(node) {
                if drive && !net.drives(lane) {
                    continue;
                }
                if main_only && !net.lane_class(lane).is_main() {
                    continue;
                }
                if node == from && start.closed.contains(&lane) {
                    continue;
                }
                let l = lane as usize;
                let next = net.lane_to[l];
                let ng = g + costs.step(came, lane, to, g);
                let ni = next as usize;
                if self.stamp[ni] != self.generation || ng < self.g[ni] {
                    self.visit(next, ng, lane);
                    self.open.push(Open {
                        f: ng + h(next),
                        g: ng,
                        node: next,
                    });
                }
            }
        }
        false
    }

    /// Starts a new search: sizes the scratch buffers and bumps the generation stamp.
    fn begin(&mut self, n: usize) {
        if self.stamp.len() < n {
            self.g.resize(n, 0.0);
            self.via.resize(n, 0);
            self.stamp.resize(n, 0);
        }
        self.generation = self.generation.wrapping_add(1);
        if self.generation == 0 {
            self.stamp.fill(0);
            self.route_stamp.fill(0);
            self.generation = 1;
        }
    }

    fn visit(&mut self, node: NodeId, g: f32, via: LaneId) {
        let i = node as usize;
        self.stamp[i] = self.generation;
        self.g[i] = g;
        self.via[i] = via;
    }
}

#[cfg(test)]
mod tests;
