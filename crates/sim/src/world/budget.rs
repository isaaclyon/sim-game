//! Service budgets (ADR 0056): how many trucks each fire station runs and how many classes each
//! school teaches. The player sets the units; upkeep and jobs follow at once, and what is in
//! use is let go gradually: pupils keep their seats, and a truck out on a call finishes it.

use super::World;
use super::fire::Task;
use crate::check::{Check, ensure, lens};
use crate::citizen::CitizenId;

/// Fewest and most trucks a station or classes a school can have.
pub const MIN_UNITS: u32 = 1;
pub const MAX_UNITS: u32 = 6;

/// What one service building is given and what that costs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Budget {
    pub units: u32,
    /// Upkeep per clock hour, dollars, and what one more unit adds.
    pub upkeep: i64,
    pub unit_upkeep: i64,
    /// Jobs it offers.
    pub jobs: u32,
}

/// A fire station as its card shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct StationInfo {
    pub budget: Budget,
    /// Trucks at the station, and out on the roads. Together more than the budget while a cut
    /// waits for one to come home.
    pub home: u32,
    pub out: u32,
    /// Buildings whose nearest station this is.
    pub nearest: u32,
    /// The corners of its site.
    pub ground: Vec<crate::geometry::Point>,
}

impl World {
    /// Gives the station, school or bus line at the point `units`, or the railway its trains. Refused when nothing is there, it has
    /// that many already, or the number is out of range.
    pub(super) fn set_units(&mut self, x: f32, y: f32, units: u32) -> bool {
        if let Some(changed) = self.set_trains(x, y, units) {
            return changed;
        }
        if !(MIN_UNITS..=MAX_UNITS).contains(&units) {
            return false;
        }
        let changed = if let Some(s) = self.stop_at(x, y) {
            self.set_buses(self.transit.line_of(s), units)
        } else if let Some(s) = self.station_at(x, y) {
            self.set_trucks(s, units)
        } else if let Some(s) = self.school_at(x, y) {
            self.set_classes(s, units)
        } else {
            false
        };
        if changed {
            self.refresh_upkeep();
        }
        changed
    }

    pub(super) fn set_trucks(&mut self, s: u32, units: u32) -> bool {
        if std::mem::replace(&mut self.fire.station_trucks[s as usize], units) == units {
            return false;
        }
        while self.trucks_of(s) < units {
            self.add_truck(s);
        }
        let idle: Vec<usize> = (0..self.fire.truck_task.len())
            .filter(|&t| self.fire.truck_station[t] == s && self.fire.truck_task[t] == Task::Home)
            .collect();
        for t in idle.into_iter().rev() {
            self.trim_truck(t);
        }
        self.fire.bump();
        true
    }

    /// Trucks station `s` has, those still out after a cut included.
    fn trucks_of(&self, s: u32) -> u32 {
        let f = &self.fire;
        (0..f.truck_task.len())
            .filter(|&t| f.truck_station[t] == s && f.truck_task[t] != Task::Retired)
            .count() as u32
    }

    /// Retires truck `t`, which is home, if its station has more than its budget.
    pub(super) fn trim_truck(&mut self, t: usize) {
        let s = self.fire.truck_station[t];
        if self.trucks_of(s) > self.fire.station_trucks[s as usize] {
            self.fire.truck_task[t] = Task::Retired;
        }
    }

    pub(super) fn set_classes(&mut self, s: u32, units: u32) -> bool {
        let i = s as usize;
        if std::mem::replace(&mut self.schools.blocks[i], units) == units {
            return false;
        }
        let b = self.schools.building[i];
        let (jobs, k) = (self.schools.teachers(s), b as usize);
        if k < self.residents.registered {
            let before = std::mem::replace(&mut self.residents.jobs[k], jobs);
            if self.supply.counted.get(k) == Some(&true) {
                self.supply.commercial_jobs = self.supply.commercial_jobs - before + jobs;
            }
            // The newest arrivals in town go first.
            for c in (0..self.citizens.job.len() as CitizenId).rev() {
                if self.residents.workers[k] <= jobs {
                    break;
                }
                if self.citizens.job[c as usize] == Some(b) {
                    self.dismiss(c, b);
                }
            }
        }
        // Children without a seat look again.
        self.schools.bump();
        true
    }

    /// What service building `b`, a school, is given; `None` for anything else.
    pub fn school_budget(&self, b: crate::building::BuildingId) -> Option<Budget> {
        let s = self.schools.of_building(b)?;
        let units = self.schools.blocks[s as usize];
        let unit_upkeep = self.schools.kind[s as usize].block_upkeep();
        Some(Budget {
            units,
            upkeep: i64::from(units) * unit_upkeep,
            unit_upkeep,
            jobs: self.schools.teachers(s),
        })
    }

    /// The station whose site holds the point.
    pub fn station_info(&self, x: f32, y: f32) -> Option<StationInfo> {
        use super::fire::{TRUCK_JOBS, TRUCK_UPKEEP};
        let s = self.station_at(x, y)?;
        let f = &self.fire;
        let units = f.station_trucks[s as usize];
        let home = (0..f.truck_task.len())
            .filter(|&t| f.truck_station[t] == s && f.truck_task[t] == Task::Home)
            .count() as u32;
        let nearest = self
            .buildings
            .active_buildings()
            .filter(|&b| self.nearest_station(b).is_some_and(|(n, _)| n == s))
            .count() as u32;
        Some(StationInfo {
            budget: Budget {
                units,
                upkeep: i64::from(units) * TRUCK_UPKEEP,
                unit_upkeep: TRUCK_UPKEEP,
                jobs: units * TRUCK_JOBS,
            },
            home,
            out: self.trucks_of(s) - home,
            nearest,
            ground: f.footprint(s).ring().to_vec(),
        })
    }

    /// Puts each station's budget back after a load; saves before version 17 have none, and
    /// every station two trucks.
    pub(super) fn restore_budgets(&mut self, trucks: Option<Vec<u32>>) -> Check {
        let stations = self.fire.station_active.len();
        let standard = super::fire::TRUCKS_PER_STATION;
        self.fire.station_trucks = trucks.unwrap_or_else(|| vec![standard; stations]);
        lens(&[self.fire.station_trucks.len()], stations, "truck budgets")?;
        ensure(
            (self.fire.station_trucks.iter()).all(|n| (MIN_UNITS..=MAX_UNITS).contains(n)),
            "truck budgets in range",
        )
    }

    /// Gives a loaded city's schools the staff today's rules allow. A save made while schools
    /// were smaller has fewer teacher jobs, and children waiting who now have a seat.
    pub(super) fn refit_schools(&mut self) {
        for s in 0..self.schools.active.len() {
            let (k, jobs) = (
                self.schools.building[s] as usize,
                self.schools.teachers(s as u32),
            );
            let known = self.schools.active[s] && k < self.residents.registered;
            if known && self.residents.jobs[k] < jobs {
                let before = std::mem::replace(&mut self.residents.jobs[k], jobs);
                if self.supply.counted.get(k) == Some(&true) {
                    self.supply.commercial_jobs += jobs - before;
                }
                self.schools.look_again();
            }
        }
    }
}
