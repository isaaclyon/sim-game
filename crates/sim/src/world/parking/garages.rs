//! Placeable public parking lots and garages (ADR 0097).
use super::{GarageKind, ParkingSpot};
use crate::era::Era;
use crate::frontage::frontage;
use crate::power::{COAL_SETBACK, COAL_SNAP, Footprint};
use crate::world::World;
use crate::world::walking::Door;

impl World {
    fn garage_site(&self, kind: GarageKind, x: f32, y: f32) -> Option<Footprint> {
        let f = frontage(&self.roads, (x, y), COAL_SNAP)?;
        let half = kind.half();
        Some(Footprint {
            centre: f.out(f.kerb + COAL_SETBACK + half),
            front: f.front,
            half,
        })
    }

    fn garage_fits(&self, kind: GarageKind, at: Footprint) -> bool {
        !(kind.town_only() && self.era == Era::Village) && self.spot_fits(at, true)
    }

    /// Writes `[ok, affordable, x0, y0, ...]` (closed footprint) for placing a lot or garage.
    pub fn write_garage_preview(&self, kind: GarageKind, x: f32, y: f32, out: &mut Vec<f32>) {
        out.clear();
        let Some(at) = self.garage_site(kind, x, y) else {
            return;
        };
        let fits = self.garage_fits(kind, at);
        self.push_placement(fits, kind.price().0, out);
        let ring = at.ring();
        for p in ring.iter().chain(ring.first()) {
            out.push(p.0);
            out.push(p.1);
        }
    }

    pub(in crate::world) fn place_garage(
        &mut self,
        kind: GarageKind,
        x: f32,
        y: f32,
    ) -> Option<usize> {
        let at = self.garage_site(kind, x, y)?;
        if !self.garage_fits(kind, at) {
            return None;
        }
        let price = kind.price().0;
        if !self.can_afford(price) {
            return None;
        }
        self.treasury.balance -= price;
        Some(self.add_garage(kind, at))
    }

    pub(in crate::world) fn add_garage(&mut self, kind: GarageKind, at: Footprint) -> usize {
        self.claim_land(at);
        let id = self.parking.garage_active.len();
        self.parking.garage_active.push(true);
        self.parking.garage_kind.push(kind);
        self.parking.garage_centre.push(at.centre);
        self.parking.garage_front.push(at.front);
        self.parking.garage_used.push(0);
        let door = self.garage_door(id);
        self.parking.garage_doors.push(door);
        self.parking.version = self.parking.version.wrapping_add(1);
        self.refresh_upkeep();
        id
    }

    pub(in crate::world) fn remove_garage(&mut self, id: usize) -> bool {
        if self.parking.garage_active.get(id) != Some(&true) {
            return false;
        }
        self.parking.garage_active[id] = false;
        self.parking.garage_doors[id] = None;
        self.evict_spot(ParkingSpot::Garage(id as u32));
        self.parking.version = self.parking.version.wrapping_add(1);
        self.refresh_upkeep();
        true
    }

    pub(in crate::world) fn bulldoze_garage(&mut self, x: f32, y: f32) -> bool {
        let Some(i) = self.parking.garage_at(x, y) else {
            return false;
        };
        self.remove_garage(i)
    }

    pub(in crate::world) fn write_garage_bulldoze(
        &self,
        x: f32,
        y: f32,
        out: &mut Vec<f32>,
    ) -> bool {
        let Some(i) = self.parking.garage_at(x, y) else {
            return false;
        };
        let ring = self.parking.garage_footprint(i).ring();
        for p in ring.iter().chain(ring.first()) {
            out.push(p.0);
            out.push(p.1);
        }
        true
    }

    pub(super) fn refit_garages(&mut self) {
        self.parking.garage_doors = (0..self.parking.garage_active.len())
            .map(|g| self.garage_door(g))
            .collect();
    }

    /// A garage needs a road open to cars at its front.
    fn garage_door(&self, g: usize) -> Option<Door> {
        if !self.parking.garage_active[g] {
            return None;
        }
        let fp = self.parking.garage_footprint(g);
        let edge = (
            fp.centre.0 + fp.front.0 * fp.half,
            fp.centre.1 + fp.front.1 * fp.half,
        );
        let road = frontage(&self.roads, edge, fp.half + COAL_SNAP)?.road;
        let net = &self.roads;
        if !net.drives(road * 2) && !net.drives(road * 2 + 1) {
            return None;
        }
        let at = net.off_wide_junctions(road, net.road_offset(road, edge));
        Some(self.road_door(road, at))
    }
}
