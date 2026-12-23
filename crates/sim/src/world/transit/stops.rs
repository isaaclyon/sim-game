//! Placing, removing and finding stops (ADR 0069).

use super::route::{self, ON_ROAD};
use super::{LineId, START_BUSES, STOP_COST, StopId, Task, Transit};
use crate::frontage::Frontage;
use crate::geometry::{Point, dist};
use crate::road::{RoadId, RoadNetwork};
use crate::world::World;

/// A stop is set beside a road this close to the cursor, metres.
pub(super) const STOP_REACH: f32 = 20.0;
/// Stops of one line stand at least this far apart, and of different lines this far, metres.
const LINE_GAP: f32 = 40.0;
const STOP_GAP: f32 = 12.0;
/// A click this close to a stop's kerb means it, metres.
const PICK: f32 = 5.5;
/// A stop this near the place its road has for it stays where it is, metres.
const STAYS: f32 = 0.5;
/// How far the kerb is from the middle of a street, metres.
const KERB: f32 = 4.0;
/// The most stops a line can have.
const MAX_STOPS: usize = 32;

impl World {
    /// Where a stop for `line` asked for at the point would stand, if it fits: the point on the
    /// road beside it, facing it. `line` may be the next unused number.
    pub(super) fn stop_spot(&self, line: LineId, x: f32, y: f32) -> Option<Frontage> {
        if !(x.is_finite() && y.is_finite() && x.abs() < 1e6 && y.abs() < 1e6) {
            return None;
        }
        let (mut f, offset) = route::stand(&self.roads, (x, y), STOP_REACH)?;
        (f.on, f.front) = route::place(&self.roads, f.road, offset, f.front);
        self.stop_fits(line, f.on).then_some(f)
    }

    /// Whether `line` can have a new stop at the point: one could stand there, clear of others.
    fn stop_fits(&self, line: LineId, on: Point) -> bool {
        let t = &self.transit;
        self.crosswalks.clear_stop(on)
            && self.stop_stands(&self.roads, line, on, &[])
            && self.active_stops().all(|s| {
                let gap = if t.via[s as usize] {
                    super::via::VIA_GAP
                } else if t.line_of[s as usize] == line {
                    LINE_GAP
                } else {
                    STOP_GAP
                };
                dist(t.point(s), on) >= gap
            })
    }

    /// Whether a stop of `line` can stand at the point on one of the roads `net`, with the line
    /// not full once the stops `going` are removed.
    pub(in crate::world) fn stop_stands(
        &self,
        net: &RoadNetwork,
        line: LineId,
        on: Point,
        going: &[StopId],
    ) -> bool {
        let t = &self.transit;
        let stays = |s: &StopId| !going.contains(s);
        let full = (t.lines.get(line as usize))
            .is_some_and(|l| t.stations(l).filter(stays).count() >= MAX_STOPS);
        !full
            && !self.land.needs_bridge(on)
            && line as usize <= t.lines.len()
            && route::stand(net, on, ON_ROAD).is_some()
    }

    pub(in crate::world) fn active_stops(&self) -> impl Iterator<Item = StopId> + '_ {
        let on = &self.transit.active;
        (0..on.len()).filter(|&s| on[s]).map(|s| s as StopId)
    }

    /// The current tool starts loops. Picking up a line never changes its saved mode.
    pub fn stop_command(&self, line: LineId, x: f32, y: f32) -> crate::Command {
        if self
            .transit
            .lines
            .get(line as usize)
            .is_none_or(Vec::is_empty)
        {
            crate::Command::StartLoop { line, x, y }
        } else {
            crate::Command::PlaceStop { line, x, y }
        }
    }

    /// Adds a stop to the end of `line`, or starts it with this one. Refused where it does not
    /// fit or when the city cannot pay.
    pub(in crate::world) fn place_stop(
        &mut self,
        line: LineId,
        x: f32,
        y: f32,
        start_loop: bool,
    ) -> bool {
        let l = line as usize;
        let end = self.transit.lines.get(l).map_or(0, Vec::len);
        if start_loop && end != 0 {
            return false;
        }
        let Some(f) = self.stop_spot(line, x, y) else {
            return false;
        };
        if !self.can_afford(STOP_COST) || !self.can_extend(line, f.on, false) {
            return false;
        }
        self.treasury.balance -= STOP_COST;

        if end == 0 && l < self.transit.units.len() {
            // A line given up and begun again.
            self.transit.units[l] = START_BUSES;
            self.transit.boarded[l] = [0; 2];
            if let Some(timed) = self.transit.timed.get_mut(l) {
                *timed = [0.0; 2];
            }
        }
        self.add_stop(line, end, f.on, f.front, false);
        if end == 0 {
            self.transit.looping[l] = start_loop;
        }
        true
    }

    /// Puts a stop at `index` of `line`, free of charge.
    pub(in crate::world) fn add_stop(
        &mut self,
        line: LineId,
        index: usize,
        on: Point,
        front: Point,
        via: bool,
    ) {
        let t = &mut self.transit;
        if line as usize == t.lines.len() {
            t.lines.push(Vec::new());
            t.looping.push(false);
            t.units.push(START_BUSES);
            t.boarded.push([0; 2]);
        }
        let s = t.active.len() as StopId;
        t.x.push(on.0);
        t.y.push(on.1);
        t.fx.push(front.0);
        t.fy.push(front.1);
        t.line_of.push(line);
        t.active.push(true);
        t.via.push(via);
        t.waiting.push(Vec::new());
        t.headed.push(0);
        let stops = &mut t.lines[line as usize];
        stops.insert(index.min(stops.len()), s);
        t.bump();
        self.refresh_upkeep();
    }

    /// Removes stop `s`. Its line runs on without it while it has two others.
    pub(in crate::world) fn remove_stop(&mut self, s: StopId) {
        let t = &mut self.transit;
        t.active[s as usize] = false;
        t.lines[t.line_of[s as usize] as usize].retain(|&o| o != s);
        t.bump();
        self.refresh_upkeep();
    }

    /// Removes stops whose road is gone, closed to cars or too short now, and moves those too
    /// near a new junction along their road.
    pub(in crate::world) fn drop_lost_stops(&mut self) {
        let stops: Vec<StopId> = self.active_stops().collect();
        for s in stops {
            let t = &self.transit;
            let (was, line) = (t.point(s), t.line_of(s));
            if t.via[s as usize] {
                if super::via_at(&self.roads, was).is_none() {
                    self.remove_stop(s);
                }
                continue;
            }
            let to = route::stand(&self.roads, was, ON_ROAD).map(|(f, offset)| {
                let front = (t.fx[s as usize], t.fy[s as usize]);
                route::place(&self.roads, f.road, offset, front)
            });
            if to.is_some_and(|(on, _)| dist(on, was) < STAYS) {
                continue;
            }
            let index = (t.lines[line as usize].iter().position(|&o| o == s)).unwrap_or(0);
            self.remove_stop(s);
            if let Some((on, front)) = to {
                self.add_stop(line, index, on, front, false);
            }
        }
    }

    /// The stop of `line` at the point on the road, as an edit left it.
    pub(in crate::world) fn stop_like(&self, line: LineId, on: Point) -> Option<StopId> {
        (self.active_stops()).find(|&s| {
            !self.transit.via[s as usize]
                && self.transit.line_of(s) == line
                && dist(self.transit.point(s), on) < crate::snap::EXACT_EPS
        })
    }

    pub(in crate::world) fn bulldoze_stop(&mut self, x: f32, y: f32) -> bool {
        let Some(s) = self.point_at(x, y) else {
            return false;
        };
        self.remove_stop(s);
        true
    }

    /// The stop nearest the point, if the point is on it.
    pub(in crate::world) fn stop_at(&self, x: f32, y: f32) -> Option<StopId> {
        self.active_stops()
            .filter(|&s| !self.transit.via[s as usize])
            .map(|s| (dist(self.transit.kerb(&self.roads, s), (x, y)), s))
            .filter(|&(d, _)| d <= PICK)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, s)| s)
    }

    /// Gives `line` this many buses. More start at once; fewer leave as they reach a stop.
    pub(in crate::world) fn set_buses(&mut self, line: LineId, units: u32) -> bool {
        if std::mem::replace(&mut self.transit.units[line as usize], units) == units {
            return false;
        }
        self.transit.bump();
        true
    }

    /// Upkeep per clock hour of the buses on every line with two stops or more.
    pub(in crate::world) fn bus_upkeep(&self) -> i64 {
        let t = &self.transit;
        let paid: u32 = (t.lines.iter().zip(&t.units))
            .filter(|(stops, _)| t.stations(stops).nth(1).is_some())
            .map(|(_, &units)| units)
            .sum();
        i64::from(paid) * super::BUS_UPKEEP
    }

    /// Brings routes up to date when roads, stops or budgets changed, then buses and riders
    /// with them.
    pub(in crate::world) fn ensure_transit(&mut self) {
        let key = (self.roads.version, self.transit.version);
        if self.transit.key == Some(key) {
            return;
        }
        let loaded = self.transit.key.is_none();
        self.transit.key = Some(key);
        if self.transit.lines.is_empty() {
            return;
        }
        self.roads.rebuild_adjacency();
        self.drop_lost_stops();
        self.drop_orphan_vias();
        self.transit.key = Some((self.roads.version, self.transit.version));
        self.transit.derive(&self.roads);
        for b in 0..self.transit.buses.len() {
            let agent = self.transit.buses[b].agent;
            self.transit.mark_bus(agent);
            self.agents.kerb[agent as usize] = true;
            if self.transit.buses[b].task != Task::Retired {
                self.agents.halt[agent as usize] = self.agents.walk_end[agent as usize];
            }
        }
        // A saved city was already up to date.
        if loaded {
            self.transit.count_headed();
        } else {
            self.check_buses();
            self.check_riders();
            self.staff_lines();
        }
    }
}

impl Transit {
    /// The point on the kerb where stop `s` stands.
    pub(in crate::world) fn kerb(&self, roads: &RoadNetwork, s: StopId) -> Point {
        let i = s as usize;
        let back = kerb_m(
            roads,
            self.at.get(i).copied().flatten().map(|(road, _)| road),
        );
        (self.x[i] - self.fx[i] * back, self.y[i] - self.fy[i] * back)
    }
}

/// How far the kerb of `road` is from its middle.
pub(super) fn kerb_m(roads: &RoadNetwork, road: Option<RoadId>) -> f32 {
    match road {
        Some(r) => roads.road_class(r).half_m(),
        None => KERB,
    }
}

/// The pavement a stop takes up beside the road, `kerb` metres from its middle, for previews:
/// `on` is its point on the road and `front` points from it to the road.
pub(super) fn stop_ring(on: Point, front: Point, kerb: f32) -> [Point; 4] {
    let along = (-front.1, front.0);
    [(-5.0, 0.0), (5.0, 0.0), (5.0, 4.0), (-5.0, 4.0)].map(|(u, v)| {
        (
            on.0 + along.0 * u - front.0 * (kerb + v),
            on.1 + along.1 * u - front.1 * (kerb + v),
        )
    })
}
