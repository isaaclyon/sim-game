//! Gradual closure of buildings whose lot was repainted or unzoned (ADR 0023).
//!
//! A building closes while its original zone differs from its lot's effective zone. Workers
//! lose their jobs when closure starts. Each step relocates one household; the first step that
//! finds none removes the building, and the lot grows for whatever zone it has by then.
//! Restoring the exact original zone cancels the remaining steps. Stores built as towers, before
//! offices had a zone, switch between stores and offices at once instead of closing (ADR 0075).

use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

use super::World;
use crate::building::BuildingId;
use crate::citizen::{Activity, CitizenId, HouseholdId};
use crate::zone::Zone;

/// Sim seconds between closure steps, drawn uniformly per step. Tuning, not configuration.
pub(crate) const STEP_MIN_S: f32 = 3.0;
pub(crate) const STEP_MAX_S: f32 = 12.0;
/// A former worker at or heading to a closing workplace sets off home after this long.
const LEAVE_AFTER_S: f32 = 30.0;

#[derive(Default, Serialize, Deserialize)]
pub(super) struct Closures {
    /// Next closure step per building id; `u64::MAX` when the building is not closing.
    pub due: Vec<u64>,
    /// Index into `due`. Entries whose deadline no longer matches are stale and skipped.
    pub heap: BinaryHeap<Reverse<(u64, BuildingId)>>,
}

impl World {
    /// The building stands but is emptying out because its lot was repainted or unzoned.
    pub fn building_closing(&self, b: BuildingId) -> bool {
        self.closures
            .due
            .get(b as usize)
            .is_some_and(|&due| due != u64::MAX)
    }

    /// Empties a home that something denser will replace (ADR 0109). Its people move at once, before
    /// newcomers take the homes counted on for them; the house stands until the next step.
    pub(super) fn close_for_denser(&mut self, b: BuildingId) {
        // Buildings put up since the last edit have no slot yet.
        self.closures
            .due
            .resize(self.buildings.active.len(), u64::MAX);
        self.schedule_closure_step(b);
        self.list_vacancies(b, false);
        self.count_supply(b);
        while let Some(household) = self.next_household(b) {
            self.relocate_household(household);
        }
        if self.residents.jobs[b as usize] > 0 {
            self.release_closing_jobs();
        }
    }

    fn schedule_closure_step(&mut self, b: BuildingId) {
        let tenths = ((STEP_MAX_S - STEP_MIN_S) * 10.0) as u32 + 1;
        let seconds = STEP_MIN_S + self.residents.rng.below(tenths) as f32 / 10.0;
        let at = self.totals.tick + self.secs_to_ticks(seconds);
        self.closures.due[b as usize] = at;
        self.closures.heap.push(Reverse((at, b)));
    }

    /// Runs with building reconciliation after lot or zone edits, never on the idle tick.
    pub(super) fn reconcile_closures(&mut self) {
        self.closures
            .due
            .resize(self.buildings.active.len(), u64::MAX);
        let mut started = false;
        for b in 0..self.buildings.active.len() {
            let closing = self.closures.due[b] != u64::MAX;
            if !self.buildings.active[b] {
                // Road edits remove buildings without a closure step.
                self.closures.due[b] = u64::MAX;
                self.list_vacancies(b as BuildingId, false);
                continue;
            }
            let lot = self.buildings.lot[b];
            if lot == crate::building::NO_LOT {
                // Service buildings (ADR 0055) ignore zoning and never close.
                continue;
            }
            let zone = self.lots.zone(lot, &self.zones);
            if self.buildings.switch_tower(b as BuildingId, zone) {
                self.count_switched_jobs(b);
            }
            if !self.density.suits(lot, zone) {
                self.density.call_off(b as BuildingId, lot);
            }
            let matches =
                zone.keeps(self.buildings.zone[b]) && !self.density.replacing(b as BuildingId);
            if !matches && !closing {
                self.schedule_closure_step(b as BuildingId);
                self.list_vacancies(b as BuildingId, false);
                started = true;
            } else if matches && closing {
                // Departures already made are not recalled.
                self.closures.due[b] = u64::MAX;
                self.list_vacancies(b as BuildingId, true);
            }
        }
        for b in 0..self.buildings.active.len() {
            self.count_supply(b as BuildingId);
        }
        if started {
            self.release_closing_jobs();
        }
    }

    /// A tower that switched use keeps its staff, and people out shopping there finish their
    /// visit; only the kind of job it offers changes.
    fn count_switched_jobs(&mut self, b: usize) {
        if self.supply.counted.get(b) != Some(&true) {
            return;
        }
        let (jobs, s) = (self.residents.jobs[b], &mut self.supply);
        let (from, to) = if self.buildings.zone[b] == Zone::Office {
            (&mut s.commercial_jobs, &mut s.office_jobs)
        } else {
            (&mut s.office_jobs, &mut s.commercial_jobs)
        };
        *from -= jobs;
        *to += jobs;
    }

    /// Workers of closing buildings become unemployed. Anyone working there or commuting
    /// there heads home instead, so nobody keeps a work activity without a job.
    fn release_closing_jobs(&mut self) {
        for i in 0..self.citizens.active.len() {
            let Some(job) = self.citizens.job[i] else {
                continue;
            };
            if !self.citizens.active[i] || !self.building_closing(job) {
                continue;
            }
            self.dismiss(i as u32, job);
        }
    }

    /// The citizen loses their job at `job` and looks for another. Anyone working there or
    /// commuting there heads home instead.
    pub(super) fn dismiss(&mut self, c: CitizenId, job: BuildingId) {
        let i = c as usize;
        self.release_job(c);
        self.schedule_search(c, 1.0);
        let at = self.citizens.destination[i].unwrap_or(self.citizens.location[i]);
        if self.citizens.activity[i] == Activity::Work && at == job {
            self.cancel_citizen_trip(c);
            let home = self.home_building(c);
            self.citizens.activity[i] = Activity::Home;
            self.citizens.destination[i] = (self.citizens.location[i] != home).then_some(home);
            self.schedule_activity(c, LEAVE_AFTER_S);
        }
    }

    /// Homes are registered in building order, so a building's homes are one contiguous run.
    pub(super) fn homes_of(&self, b: BuildingId) -> std::ops::Range<usize> {
        let start = self.homes.building.partition_point(|&home| home < b);
        let end = self.homes.building.partition_point(|&home| home <= b);
        start..end
    }

    pub(super) fn next_household(&self, b: BuildingId) -> Option<HouseholdId> {
        self.homes_of(b).find_map(|h| self.homes.household[h])
    }

    /// Adds a reopened building's vacant homes to the relocation index, or drops a closing one's.
    fn list_vacancies(&mut self, b: BuildingId, open: bool) {
        let open = open && !self.under_construction(b);
        for h in self.homes_of(b) {
            if !open {
                self.residents.vacant.remove(&(h as u32));
            } else if self.homes.household[h].is_none() {
                self.residents.vacant.insert(h as u32);
            }
        }
    }

    /// Due closure steps. Removals share one resident cleanup per tick.
    pub(super) fn tick_closures(&mut self) {
        let mut emptied = Vec::new();
        while let Some(&Reverse((at, b))) = self.closures.heap.peek() {
            if at > self.totals.tick {
                break;
            }
            self.closures.heap.pop();
            if self.closures.due[b as usize] != at {
                continue;
            }
            self.closures.due[b as usize] = u64::MAX;
            if let Some(household) = self.next_household(b) {
                // Still closing while it relocates, so its other homes stay ineligible.
                self.schedule_closure_step(b);
                self.relocate_household(household);
            } else {
                self.list_vacancies(b, false);
                let lot = self.buildings.lot[b as usize];
                let gone = self.buildings.remove(
                    b,
                    &self.lots,
                    &self.zones,
                    self.totals.tick,
                    self.cfg.dt,
                    self.cfg.seed,
                );
                self.count_supply(b);
                if gone {
                    self.density.emptied(b);
                    emptied.push(lot);
                }
            }
        }
        if !emptied.is_empty() {
            self.reconcile_residents();
            self.heal_lots(&emptied);
        }
    }

    pub(super) fn hash_closures(&self, mix: &mut impl FnMut(u64)) {
        mix(self.closures.due.len() as u64);
        for &due in &self.closures.due {
            mix(due);
        }
        mix(self.closures.heap.len() as u64);
        for entry in self.closures.heap.clone().into_sorted_vec() {
            mix(entry.0.0);
            mix(entry.0.1 as u64);
        }
    }
}
