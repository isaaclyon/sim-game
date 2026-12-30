//! Who a building holds, how far a trip has come, and the ground a building stands on, for the
//! inspector cards (ADR 0061). Read-only, like the rest of the inspector.

use crate::agents::{AgentId, AgentState};
use crate::building::{BuildingId, NO_LOT};
use crate::citizen::{Activity, CitizenId};
use crate::clock::CLOCK_SECONDS_PER_SIM_SECOND;
use crate::geometry::Point;
use crate::world::World;

/// How far a trip under way has come.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TripProgress {
    /// Share of the route behind them, `0..=1`.
    pub done: f32,
    /// Clock minutes left with nothing in the way.
    pub minutes_left: u32,
}

impl World {
    /// Up to `max` of the people building `b` holds, in ID order within a household: residents,
    /// adults first, for a home; assigned workers for anything else.
    pub fn building_people(&self, b: BuildingId, max: usize) -> Vec<CitizenId> {
        if self.buildings.active.get(b as usize) != Some(&true) {
            return Vec::new();
        }
        if !self.buildings.zone[b as usize].is_home() {
            return (self.citizens.job.iter().enumerate())
                .filter(|&(i, &job)| job == Some(b) && self.citizens.active[i])
                .map(|(i, _)| i as CitizenId)
                .take(max)
                .collect();
        }
        // Homes are appended in building ID order, as in `building_info`.
        let start = self.homes.building.partition_point(|&home| home < b);
        let end = self.homes.building.partition_point(|&home| home <= b);
        let households = (start..end)
            .filter_map(|h| self.homes.household[h])
            .filter(|&hh| self.households.active[hh as usize]);
        let mut people = Vec::new();
        for hh in households {
            let mut members = self.households.members[hh as usize].clone();
            members.sort_by_key(|&c| self.citizens.child[c as usize]);
            people.extend(members);
            if people.len() >= max {
                break;
            }
        }
        people.truncate(max);
        people
    }

    /// The outline of the ground `b` stands on: its lot, or a school's site.
    pub fn building_ground(&self, b: BuildingId) -> Vec<Point> {
        let i = b as usize;
        if self.buildings.active.get(i) != Some(&true) {
            return Vec::new();
        }
        if self.buildings.lot[i] != NO_LOT {
            return self.lots.outline(self.buildings.lot[i]).to_vec();
        }
        if self.buildings.zone[i] == crate::Zone::PublicSpace {
            return self.buildings.footprint(b).to_vec();
        }
        self.schools
            .of_building(b)
            .map_or_else(Vec::new, |s| self.schools.footprint(s).ring().to_vec())
    }

    /// How far citizen `c` has come on the trip under way, in the car they ride in if any
    /// that is on its way to where they are going.
    pub fn trip_progress(&self, c: CitizenId) -> Option<TripProgress> {
        if self.transit.ride(c).is_some()
            || self.parking.walk_to_car.get(c as usize) == Some(&true)
            || self.parking.walk_from_car.get(c as usize) == Some(&true)
        {
            return None; // The walk to/from a stop or parked car says nothing about the rest.
        }
        let driver = self.riding_with(c).unwrap_or(c);
        if driver != c {
            // A school run can stop elsewhere first; that leg says nothing about this child's.
            let bound = match self.citizens.activity[c as usize] {
                Activity::School => self.school_building(c),
                _ => Some(self.home_building(c)),
            };
            if self.citizens.destination[driver as usize] != bound {
                return None;
            }
        }
        self.route_progress((*self.citizens.agent.get(driver as usize)?)?)
    }

    pub(in crate::world) fn route_progress(&self, agent: AgentId) -> Option<TripProgress> {
        let a = agent as usize;
        let on_foot = match self.agents.state[a] {
            AgentState::Driving => false,
            AgentState::Walking => true,
            _ => return None,
        };
        let path = &self.agents.path[a];
        let at = self.agents.path_idx[a] as usize;
        // A walk starts at a front door partway along its first lane, and so does a drive from a
        // side lane.
        let door = (self.agents.citizen[a].filter(|_| !on_foot))
            .and_then(|c| self.side_door(self.citizens.location[c as usize]))
            .filter(|&(lane, _)| path.first() == Some(&lane));
        let start = (self.agents.citizen[a].filter(|_| on_foot))
            .and_then(|c| self.frontage(self.citizens.location[c as usize]))
            .filter(|&(road, _)| path.first().is_some_and(|&lane| lane / 2 == road))
            .map(|(_, offset)| self.along(path[0], offset))
            .or(door.map(|(_, at)| at))
            .unwrap_or(0.0);
        let (mut behind, mut ahead, mut seconds) = (0.0f32, 0.0f32, 0.0f32);
        for (k, &lane) in path.iter().enumerate() {
            let mut len = self.roads.lane_len[lane as usize];
            if k + 1 == path.len() {
                let end = match on_foot {
                    true => self.agents.walk_end[a],
                    false => self.agents.halt[a],
                };
                len = end.min(len);
            }
            let passed = match k.cmp(&at) {
                std::cmp::Ordering::Less => len,
                std::cmp::Ordering::Equal => self.agents.pos[a].min(len),
                std::cmp::Ordering::Greater => 0.0,
            };
            let speed = if on_foot {
                self.agents.citizen[a].map_or(1.4, |c| self.own_speed(c, lane))
            } else {
                self.roads.lane_speed[lane as usize]
            };
            let skipped = if k == 0 { start.min(passed) } else { 0.0 };
            behind += passed - skipped;
            ahead += len - passed;
            seconds += (len - passed) / speed.max(0.1);
        }
        let minutes = seconds * CLOCK_SECONDS_PER_SIM_SECOND as f32 / 60.0;
        Some(TripProgress {
            done: behind / (behind + ahead).max(1.0),
            minutes_left: minutes.ceil() as u32,
        })
    }
}
