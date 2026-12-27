//! Persistent residents and occupancy, separate from temporary vehicle trips (ADR 0021).
pub(crate) mod traits;

use crate::agents::AgentId;
use crate::building::BuildingId;
use crate::clock::CLOCK_SECONDS_PER_SIM_SECOND;
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
pub use traits::Traits;

/// What `Citizens::departure` is drawn from. When people really leave follows from their shift
/// (ADR 0081).
pub(crate) const LEAVES: std::ops::Range<u32> = 7 * 3600..9 * 3600;

pub type CitizenId = u32;
pub type HouseholdId = u32;
pub type HomeId = u32;

/// Chance, in percent, that an adult brings a car of their own when moving in (ADR 0026).
pub const CAR_OWNERSHIP_PERCENT: u32 = 85;
/// Straight-line walking limits, metres: car owners walk below theirs, and adults without a
/// car (and children) reach no further than theirs. Drawn per person.
const OWNER_WALK_M: (f32, f32) = (100.0, 400.0);
const CARLESS_WALK_M: (f32, f32) = (1000.0, 2000.0);
/// Walking speeds, m/s, drawn per person.
const WALK_SPEED: (f32, f32) = (1.2, 1.6);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Activity {
    Home,
    Work,
    /// Out to a shop, or wherever else people go (ADR 0081).
    Shop,
    /// A child's day at school (ADR 0055).
    School,
    /// An adult driving household children to or from school (ADR 0055).
    SchoolRun,
    /// Out of work for a break, and back to it afterwards (ADR 0081).
    Break,
}

/// How far a citizen got in school (ADR 0055). Ordered: a higher level meets every lower
/// requirement.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[repr(u8)]
pub enum Education {
    #[default]
    None,
    Primary,
    HighSchool,
    University,
}

#[derive(Default, Serialize, Deserialize)]
pub struct Citizens {
    pub active: Vec<bool>,
    pub household: Vec<HouseholdId>,
    pub job: Vec<Option<BuildingId>>,
    /// Last successfully reached activity location; never advanced on route failure.
    pub location: Vec<BuildingId>,
    pub destination: Vec<Option<BuildingId>>,
    /// Current activity, or intended activity while a destination is set.
    pub activity: Vec<Activity>,
    pub agent: Vec<Option<AgentId>>,
    pub(crate) due: Vec<u64>,
    pub(crate) job_due: Vec<u64>,
    /// How early a person is, as clock seconds within `LEAVES`: places their shift's start
    /// among those who share it (ADR 0081), and a child's way to school.
    pub departure: Vec<u32>,
    /// Sim seconds of a full shift, `World::shift` (ADR 0081).
    pub work_duration: Vec<u32>,
    /// Owns one car, used by nobody else (ADR 0026).
    pub owns_car: Vec<bool>,
    /// The car is out with its owner on this round trip; otherwise it is parked at home.
    /// Trips drive while it is out and walk otherwise.
    pub car_out: Vec<bool>,
    /// Out by bike on this round trip (ADR 0070), like `car_out`. Saved after the world.
    #[serde(skip)]
    pub bike_out: Vec<bool>,
    /// Straight-line walking limit, metres.
    pub walk_limit: Vec<f32>,
    /// Metres per second on foot.
    pub walk_speed: Vec<f32>,
    /// Tick of birth; negative for people older than the city (ADR 0054).
    pub born: Vec<i64>,
    /// Under age: never works, shops or owns a car, and leaves home only for school
    /// (ADR 0054, 0055).
    pub child: Vec<bool>,
    /// The household the citizen first belonged to; names its surname, so a grown child who
    /// moves out keeps their family name.
    pub family: Vec<HouseholdId>,
    /// Tick by which a grown child who has not found a home of their own leaves the city;
    /// `u64::MAX` for everyone else.
    pub move_by: Vec<u64>,
    /// Highest school level finished (ADR 0055).
    pub education: Vec<Education>,
    /// Tick from which this job seeker may take a job that asks for more education than they
    /// have; `u64::MAX` while not looking for work.
    pub any_job_at: Vec<u64>,
    /// Tick the current or latest trip to work set out (ADR 0058); `u64::MAX` before the first.
    pub trip_start: Vec<u64>,
    /// Clock minutes the last trip to work took, waiting for a route included; 0 = none yet
    /// or no job (ADR 0058).
    pub commute: Vec<u16>,
}
impl Citizens {
    /// A new resident of `household`, born at tick `born`. Children own no car.
    pub(crate) fn push(
        &mut self,
        household: HouseholdId,
        home: BuildingId,
        born: i64,
        child: bool,
        rng: &mut Rng,
    ) -> CitizenId {
        let id = self.active.len() as CitizenId;
        self.active.push(true);
        self.household.push(household);
        self.job.push(None);
        self.location.push(home);
        self.destination.push(None);
        self.activity.push(Activity::Home);
        self.agent.push(None);
        self.due.push(u64::MAX);
        self.job_due.push(u64::MAX);
        self.departure
            .push(LEAVES.start + rng.below(LEAVES.end - LEAVES.start));
        self.work_duration
            .push((6 * 3600 + rng.below(3 * 3600)) / CLOCK_SECONDS_PER_SIM_SECOND as u32);
        self.owns_car.push(false);
        self.car_out.push(false);
        self.bike_out.push(false);
        self.walk_limit.push(0.0);
        self.walk_speed.push(rng.range(WALK_SPEED.0, WALK_SPEED.1));
        self.born.push(born);
        self.child.push(child);
        self.family.push(household);
        self.move_by.push(u64::MAX);
        self.education.push(Education::None);
        self.any_job_at.push(u64::MAX);
        self.trip_start.push(u64::MAX);
        self.commute.push(0);
        self.draw_car(id, !child, rng);
        id
    }

    /// Whether `c` brings a car on moving in (never without `may_own`), and the walking limit
    /// that goes with it (ADR 0026).
    pub(crate) fn draw_car(&mut self, c: CitizenId, may_own: bool, rng: &mut Rng) {
        self.draw_car_chance(c, if may_own { CAR_OWNERSHIP_PERCENT } else { 0 }, rng);
    }

    /// As `draw_car`, with a custom car-ownership percentage `chance` (ADR 0097).
    pub(crate) fn draw_car_chance(&mut self, c: CitizenId, chance: u32, rng: &mut Rng) {
        let i = c as usize;
        let owns_car = chance > 0 && rng.below(100) < chance;
        let (lo, hi) = if owns_car {
            OWNER_WALK_M
        } else {
            CARLESS_WALK_M
        };
        self.owns_car[i] = owns_car;
        self.walk_limit[i] = rng.range(lo, hi);
    }
}

#[derive(Default, Serialize, Deserialize)]
pub struct Households {
    pub active: Vec<bool>,
    pub home: Vec<HomeId>,
    pub members: Vec<Vec<CitizenId>>,
}
#[derive(Default, Serialize, Deserialize)]
pub struct Homes {
    pub building: Vec<BuildingId>,
    pub capacity: Vec<u8>,
    pub household: Vec<Option<HouseholdId>>,
}

/// Truncate the distribution, not the sampled size: small households stay common.
pub fn household_size(capacity: u8, rng: &mut Rng) -> u8 {
    let weights = [25, 35, 18, 12, 6, 3, 1];
    let count = capacity.clamp(1, 7) as usize;
    let mut draw = rng.below(weights[..count].iter().sum());
    for (i, &weight) in weights[..count].iter().enumerate() {
        if draw < weight {
            return i as u8 + 1;
        }
        draw -= weight;
    }
    unreachable!()
}
