//! School runs (ADR 0055, slice 3): an enrolled child walks to school in the morning, stays
//! until school is out and walks home, some of them by way of a shop. The trips themselves are ordinary citizen trips
//! (`residents::schedule`); this module only says where and when.

use crate::building::BuildingId;
use crate::citizen::CitizenId;
use crate::clock::CLOCK_SECONDS_PER_SIM_SECOND;
use crate::rng::mix;
use crate::world::World;

/// Children set out between these clock seconds: 7:30 and 8:00.
const DEPART_FROM: u32 = 7 * 3600 + 1800;
const DEPART_SPREAD: u32 = 1800;
/// They come out between these: 14:15 and 14:50 (ADR 0081).
const OUT_FROM: u32 = 14 * 3600 + 900;
const OUT_SPREAD: u32 = 35 * 60;
/// One who gets there late stays at least this long, clock seconds.
const SHORTEST: u32 = 1800;
const OUT_SALT: u64 = 0x6265_6c6c;

impl World {
    /// The building of the school child `c` holds a seat at.
    pub(in crate::world) fn school_building(&self, c: CitizenId) -> Option<BuildingId> {
        let s = self.schools.school_of(c)?;
        Some(self.schools.building[s as usize])
    }

    /// Clock second child `c` leaves for school: stable per child, spread over half an hour.
    /// Derived from the departure every citizen is given at birth (7:00 to 9:00), so it needs
    /// no draw and no saved field.
    pub(in crate::world) fn school_departure(&self, c: CitizenId) -> u32 {
        let own = self.citizens.departure[c as usize].saturating_sub(7 * 3600);
        DEPART_FROM + own % DEPART_SPREAD
    }

    /// Sim seconds child `c`, just arrived, stays at school: until they come out, however long
    /// the way there took.
    pub(in crate::world) fn school_stay(&self, c: CitizenId) -> f32 {
        let out = OUT_FROM + mix(self.cfg.seed ^ OUT_SALT, u64::from(c)) as u32 % OUT_SPREAD;
        let left = out.saturating_sub(self.second_of_day()).max(SHORTEST);
        left as f32 / CLOCK_SECONDS_PER_SIM_SECOND as f32
    }
}
