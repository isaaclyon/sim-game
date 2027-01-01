//! Read-only details about one citizen or building (ADRs 0022, 0029). Nothing here
//! mutates the world or draws from its RNGs, so inspecting cannot change the simulation.
#[cfg(test)]
mod buildings_tests;
mod names;
mod people;
#[cfg(test)]
mod tests;

pub use people::TripProgress;

use super::{BusLeg, Complaint, Way, World};
use crate::agents::{AgentId, AgentState};
use crate::building::BuildingId;
use crate::citizen::{Activity, CitizenId, Education};
use crate::zone::Zone;

/// Stands for a line of buses for whoever goes by train.
pub const BY_TRAIN: u32 = u32::MAX;

/// A building as the inspector names it: its ID and original use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub building: BuildingId,
    pub zone: Zone,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CitizenInfo {
    pub name: String,
    /// False once the citizen has left town; then every place below is `None`.
    pub resident: bool,
    pub home: Option<Place>,
    pub job: Option<Place>,
    /// Current activity, or the one the current trip is for.
    pub activity: Activity,
    /// Where the citizen is, or where the current trip started.
    pub location: Option<Place>,
    /// Where the current trip goes; `None` while staying put.
    pub destination: Option<Place>,
    /// The citizen's own travel slot, once allocated; never another citizen's.
    pub agent: Option<AgentId>,
    /// On a road now, so the car is visible.
    pub driving: bool,
    /// The current trip is on foot (ADR 0026); the walker is drawn once it sets off.
    pub on_foot: bool,
    /// It is by bike (ADR 0070); drawn as `on_foot` is.
    pub cycling: bool,
    /// Age in years; childhood lasts `ADULT_YEARS` (ADR 0054).
    pub age: u32,
    /// A child, who lives at home with their household.
    pub child: bool,
    /// An adult who came of age in town rather than arriving grown up.
    pub grew_up: bool,
    /// A grown child still living with their family, looking for a home of their own.
    pub wants_home: bool,
    /// Mood 0 to 100 now (ADR 0058); 0 once the citizen has left town.
    pub mood: u8,
    /// What makes them unhappy, in `Complaint` code order; empty once they have left.
    pub complaints: Vec<Complaint>,
    /// Clock minutes their last trip to work took; 0 = none yet or no job.
    pub commute: u32,
    /// How far they got in school (ADR 0055).
    pub education: Education,
    /// The school a child holds a seat at.
    pub school: Option<Place>,
    /// A child in a household adult's car, on the way to `destination` (a lift).
    pub riding: bool,
    /// Their trip by bus and its line (ADR 0069), until they get off. `BY_TRAIN` for a line is the railway (ADR 0120).
    pub bus: Option<(BusLeg, u32)>,
    /// Which way they reckoned to be quicker than by going as they do (ADR 0072); `None` for most
    /// trips, once off the bus, and on trips under way when the city was loaded.
    pub quicker_than: Option<Way>,
    /// Whether they would have gone by bus had it been free.
    pub priced_out: bool,
    /// How far the trip under way has come, once it is on the road or the sidewalk.
    pub trip: Option<TripProgress>,
}

/// Counts for one standing building. Occupancy means residents or assigned workers,
/// including those currently elsewhere; capacity is not an offer of new assignments.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BuildingInfo {
    pub building: BuildingId,
    pub zone: Zone,
    pub capacity: u32,
    pub occupied: u32,
    /// Jobs and assigned workers: the same two numbers for a workplace, the shops' under
    /// flats (ADR 0067), 0 for other homes.
    pub jobs: u32,
    pub workers: u32,
    /// People from outside who fill more of the jobs (ADR 0106).
    pub commuters: u32,
    /// How it is supplied, or where its goods go (ADR 0106).
    pub goods: Option<super::Goods>,
    pub closing: bool,
    /// While it is being built: how much is done in percent, and the clock minutes left (ADR 0117).
    pub works: Option<(u32, u32)>,
    /// Taxes it pays now, in cents per clock hour, and the adults or filled jobs paying them.
    pub tax_cents: u32,
    pub payers: u32,
    /// A home's land value, `0..=255`, and its `SITE_*` bits now; None for the rest.
    pub land: Option<(u8, u16)>,
    pub condition: Option<crate::building::Condition>,
}

impl World {
    fn works_left(&self, b: BuildingId) -> Option<(u32, u32)> {
        let w = self.works(b)?;
        let left = w.until.saturating_sub(self.totals.tick);
        let done = 100 - 100 * left / (w.until - w.from);
        let seconds = crate::clock::clock_seconds(left, self.cfg.dt)
            - crate::clock::clock_seconds(0, self.cfg.dt);
        Some((done as u32, seconds.div_ceil(60) as u32))
    }

    /// Read-only totals for a building, absent after demolition or for an unknown ID.
    pub fn building_info(&self, b: BuildingId) -> Option<BuildingInfo> {
        let i = b as usize;
        if self.buildings.active.get(i) != Some(&true) {
            return None;
        }
        let zone = self.buildings.zone[i];
        let (capacity, occupied) = if zone.is_home() {
            // Homes are appended in building ID order, as in closure processing.
            let start = self.homes.building.partition_point(|&home| home < b);
            let end = self.homes.building.partition_point(|&home| home <= b);
            (start..end).fold((0, 0), |(capacity, occupied), h| {
                let residents = self.homes.household[h]
                    .filter(|&hh| self.households.active[hh as usize])
                    .map_or(0, |hh| self.households.members[hh as usize].len() as u32);
                (
                    capacity + self.homes.capacity[h] as u32,
                    occupied + residents,
                )
            })
        } else {
            (self.residents.jobs[i], self.residents.workers[i])
        };
        let (tax_cents, payers) = self.building_tax(b);
        Some(BuildingInfo {
            building: b,
            zone,
            capacity,
            occupied,
            jobs: self.residents.jobs[i],
            workers: self.residents.workers[i],
            commuters: self.commuters_at(b),
            goods: self.goods_at(b),
            closing: self.building_closing(b),
            works: self.works_left(b),
            tax_cents,
            payers,
            land: self.home_site(b),
            condition: zone.is_home().then_some(self.buildings.care[i].condition),
        })
    }

    /// The resident who owns travel slot `agent`, or `None` for synthetic or unknown slots.
    pub fn citizen_of_agent(&self, agent: AgentId) -> Option<CitizenId> {
        self.agents.citizen.get(agent as usize).copied().flatten()
    }

    /// Details for citizen `c`, or `None` for an unknown ID. Places are reported only while
    /// their building stands, so a removed building never shows as a current place.
    pub fn citizen_info(&self, c: CitizenId) -> Option<CitizenInfo> {
        let i = c as usize;
        let family = *self.citizens.family.get(i)?;
        let resident = self.citizens.active[i];
        let place = |b: BuildingId| {
            (resident && self.buildings.active.get(b as usize) == Some(&true)).then(|| Place {
                building: b,
                zone: self.buildings.zone[b as usize],
            })
        };
        let agent = self.citizens.agent[i].filter(|_| resident);
        let (mood, complaints) = if resident {
            let (m, why) = self.citizen_mood(c);
            (m, why.list())
        } else {
            (0, Vec::new())
        };
        // A child riding in an adult's car has no trip of their own: it is the driver's.
        let riding = resident && self.riding_with(c).is_some();
        let destination = if riding {
            match self.citizens.activity[i] {
                Activity::School => self.school_building(c),
                _ => Some(self.home_building(c)),
            }
        } else {
            self.citizens.destination[i]
        };
        Some(CitizenInfo {
            name: names::display_name(self.cfg.seed, c, family),
            resident,
            home: place(self.home_building(c)),
            job: self.citizens.job[i].and_then(place),
            activity: self.citizens.activity[i],
            location: place(self.citizens.location[i]),
            destination: destination.and_then(place),
            agent,
            driving: agent.is_some_and(|a| self.agents.state[a as usize] == AgentState::Driving),
            on_foot: resident
                && self.citizens.destination[i].is_some()
                && !self.takes_car(c)
                && !self.citizens.bike_out[i],
            cycling: resident
                && self.citizens.destination[i].is_some()
                && self.citizens.bike_out[i],
            age: self.age_years(c),
            child: self.citizens.child[i],
            // Growing up starts the wait for a home; moving out founds a new household.
            grew_up: self.citizens.move_by[i] != u64::MAX
                || self.citizens.family[i] != self.citizens.household[i],
            wants_home: self.citizens.move_by[i] != u64::MAX,
            mood,
            complaints,
            commute: u32::from(self.citizens.commute[i]),
            education: self.citizens.education[i],
            school: self.school_building(c).filter(|_| resident).and_then(place),
            riding,
            bus: (self
                .bus_trip(c)
                .or_else(|| Some((self.train_trip(c)?, BY_TRAIN))))
            .filter(|_| resident),
            priced_out: resident && self.priced_out(c),
            quicker_than: self
                .quicker_than(c)
                .filter(|_| resident && self.citizens.destination[i].is_some()),
            trip: destination.and_then(|_| self.trip_progress(c)),
        })
    }
}
