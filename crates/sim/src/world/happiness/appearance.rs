use super::{World, mood::HomeMood};
use crate::building::{BuildingId, Surroundings};
use crate::pollution::UPDATE_S;

impl World {
    /// Once an hour per home, staggered across happiness samples. Use the very same residents
    /// and pollution cell as mood and the same land as taxes. Empty homes can still lack services.
    pub(super) fn tend_homes(&mut self, residents: &[(u32, u32)], homes: &[Option<HomeMood>]) {
        let every = (UPDATE_S / self.cfg.dt).round().max(1.0) as u64;
        let samples = (self.days_to_ticks(1.0) / 24 / every).max(1);
        let first = (self.totals.tick / every % samples) as usize;
        for i in (first..homes.len()).step_by(samples as usize) {
            if !self.buildings.active[i] || !self.buildings.zone[i].is_home() {
                continue;
            }
            let id = i as BuildingId;
            let home = homes[i].unwrap_or_else(|| self.home_mood(id));
            let (air, noise) = home.cell.map_or((0, 0), |c| self.pollution.air_noise(c));
            let (sum, count) = residents[i];
            let site = Surroundings {
                powered: self.building_powered(id),
                watered: self.building_watered(id),
                land: self.lot_land(self.buildings.lot[i]),
                mood: sum.checked_div(count).map(|v| v as u8),
                air,
                noise,
            };
            if self.buildings.care[i].advance(id, site) {
                self.buildings.care_version = self.buildings.care_version.wrapping_add(1);
            }
        }
    }
}
