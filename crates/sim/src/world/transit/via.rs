//! Pass-through points (ADR 0078). Route through them as through stops, then splice the
//! neighbouring legs together. Only actual stops become calls, with dwell time and passengers.
use super::route::{Loop, ON_ROAD, STOP_S, round_trip, stand};
use super::{Berth, LineId, StopId, Transit};
use crate::frontage::frontage;
use crate::geometry::{Point, dist};
use crate::road::{LaneId, RoadId, RoadNetwork};
use crate::world::World;

/// Keep a pass-through mark clear of other marks so each can be bulldozed.
pub(super) const VIA_GAP: f32 = 6.0;
const MAX_VIAS: usize = 64;

pub(in crate::world) fn via_at(net: &RoadNetwork, on: Point) -> Option<(RoadId, f32)> {
    let road = frontage(net, on, ON_ROAD)?.road;
    (net.drives(2 * road) || net.drives(2 * road + 1)).then(|| (road, net.road_offset(road, on)))
}

impl Transit {
    pub(super) fn stations<'a>(&'a self, line: &'a [StopId]) -> impl Iterator<Item = StopId> + 'a {
        line.iter().copied().filter(|&s| !self.via[s as usize])
    }

    pub(super) fn is_loop(&self, line: LineId) -> bool {
        let l = line as usize;
        self.looping[l] || self.lines[l].iter().any(|&s| self.via[s as usize])
    }

    /// Rotate past any leading vias left after removing the original first stop.
    pub(super) fn plan(
        &self,
        net: &RoadNetwork,
        line: &[StopId],
        extra: Option<((RoadId, f32), Option<LaneId>, bool)>,
    ) -> Option<Loop> {
        let first = self.stations(line).next()?;
        let mut points = self.standing(net, line);
        let mut direct = self.is_loop(self.line_of(first));
        if let Some((at, berth, via)) = extra {
            direct |= via;
            points.push((StopId::MAX, at, berth));
        }
        let start = points.iter().position(|p| p.0 == first)?;
        points.rotate_left(start);
        round_trip(net, &points, direct)
    }

    pub(super) fn service(&self, net: &RoadNetwork, line: &[StopId]) -> Option<Loop> {
        self.stations(line).nth(1)?;
        let Some(raw) = self.plan(net, line, None) else {
            // A road change elsewhere can isolate a via. Keep serving the stops if possible.
            let stops: Vec<_> = self.stations(line).collect();
            if stops.len() == line.len() {
                return None;
            }
            return round_trip(net, &self.standing(net, &stops), true);
        };
        if raw.visits.iter().all(|v| !self.via[v.stop as usize]) {
            return Some(raw);
        }
        let mut trip = Loop::default();
        let mut dwell = 0.;
        for (mut v, leg) in raw.visits.into_iter().zip(raw.legs) {
            if self.via[v.stop as usize] {
                dwell += STOP_S;
                trip.legs.last_mut()?.extend_from_slice(&leg[1..]);
            } else {
                v.at -= dwell;
                trip.visits.push(v);
                trip.legs.push(leg);
            }
        }
        trip.seconds = raw.seconds - dwell;
        Some(trip)
    }
}

impl World {
    pub(super) fn via_spot(&self, line: LineId, x: f32, y: f32) -> Option<Point> {
        let t = &self.transit;
        let points = t.lines.get(line as usize)?;
        if points.is_empty() || points.iter().filter(|&&s| t.via[s as usize]).count() >= MAX_VIAS {
            return None;
        }
        let on = frontage(&self.roads, (x, y), super::stops::STOP_REACH)?.on;
        via_at(&self.roads, on)?;
        if self.land.off_map(on) {
            return None;
        }
        self.active_stops()
            .all(|s| dist(t.point(s), on) >= VIA_GAP)
            .then_some(on)
    }

    pub(super) fn extension(
        &self,
        line: LineId,
        on: Point,
        berth: Option<LaneId>,
        via: bool,
    ) -> Option<Loop> {
        let net = &self.roads;
        let at = if via {
            via_at(net, on)?
        } else {
            let (f, d) = stand(net, on, ON_ROAD)?;
            (f.road, d)
        };
        self.transit.plan(
            net,
            self.transit.lines.get(line as usize)?,
            Some((at, berth, via)),
        )
    }

    pub(super) fn can_extend(
        &self,
        line: LineId,
        on: Point,
        berth: Option<LaneId>,
        via: bool,
    ) -> bool {
        self.transit
            .lines
            .get(line as usize)
            .is_none_or(Vec::is_empty)
            || self.extension(line, on, berth, via).is_some()
    }

    pub(in crate::world) fn place_via(&mut self, line: LineId, x: f32, y: f32) -> bool {
        let Some(on) = self.via_spot(line, x, y) else {
            return false;
        };
        if !self.can_extend(line, on, None, true) {
            return false;
        }
        self.add_stop(line, usize::MAX, on, (0., 0.), Berth::Via);
        true
    }

    pub(super) fn drop_orphan_vias(&mut self) {
        let t = &self.transit;
        let lost: Vec<_> = t
            .lines
            .iter()
            .filter(|line| t.stations(line).next().is_none())
            .flatten()
            .copied()
            .collect();
        for s in lost {
            self.remove_stop(s);
        }
    }

    pub(in crate::world) fn via_like(&self, line: u32, index: u32, on: Point) -> Option<StopId> {
        let t = &self.transit;
        let &s = t.lines.get(line as usize)?.get(index as usize)?;
        (t.via[s as usize] && t.point(s) == on).then_some(s)
    }

    pub(super) fn point_at(&self, x: f32, y: f32) -> Option<StopId> {
        let t = &self.transit;
        self.stop_at(x, y).or_else(|| {
            self.active_stops()
                .find(|&s| t.via[s as usize] && dist(t.point(s), (x, y)) <= 4.)
        })
    }
}

impl Transit {
    /// Jam detours may rejoin before the next required road, never beyond it. As for a
    /// stop or a car's door, protect the lane itself: rejoining at its far junction would skip the point.
    pub(in crate::world) fn detour_prefix<'a>(
        &self,
        agent: crate::agents::AgentId,
        halts: bool,
        route: &'a [LaneId],
    ) -> &'a [LaneId] {
        let Some(b) = self.bus_of(agent) else {
            return if halts {
                &route[..route.len() - 1]
            } else {
                route
            };
        };
        let points = &self.lines[self.buses[b].line as usize];
        let mut end = route.len() - 1;
        for &s in points {
            if self.via[s as usize]
                && let Some((road, _)) = self.at[s as usize]
                && let Some(i) = route[..end].iter().position(|&lane| lane / 2 == road)
            {
                end = i;
            }
        }
        &route[..end]
    }
}
