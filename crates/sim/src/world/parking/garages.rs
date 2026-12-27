//! Placeable public parking lots and garages (ADR 0097).
use super::{GarageKind, ParkingSpot};
use crate::era::Era;
use crate::frontage::frontage;
use crate::geometry::Point;
use crate::power::{COAL_SETBACK, COAL_SNAP, Footprint};
use crate::road::RoadId;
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
        self.parking.version = self.parking.version.wrapping_add(1);
        self.refresh_upkeep();
        id
    }

    pub(in crate::world) fn remove_garage(&mut self, id: usize) -> bool {
        if self.parking.garage_active.get(id) != Some(&true) {
            return false;
        }
        self.parking.garage_active[id] = false;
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

    /// Nearest road and front point for public garage `g`.
    pub(super) fn garage_access(&self, g: usize) -> Option<(RoadId, Point)> {
        if self.parking.garage_active.get(g) != Some(&true) {
            return None;
        }
        let fp = self.parking.garage_footprint(g);
        let edge = (
            fp.centre.0 + fp.front.0 * fp.half,
            fp.centre.1 + fp.front.1 * fp.half,
        );
        let f = frontage(&self.roads, edge, fp.half + COAL_SNAP)?;
        Some((f.road, edge))
    }

    /// Door for walking to/from public garage `g`.
    pub(super) fn garage_door(&self, g: usize) -> Option<Door> {
        let (road, edge) = self.garage_access(g)?;
        let at = self
            .roads
            .off_wide_junctions(road, self.roads.road_offset(road, edge));
        let lane = road as usize * 2;
        let near_start = at * 2.0 <= self.roads.lane_len[lane];
        let node = if near_start {
            self.roads.lane_from[lane]
        } else {
            self.roads.lane_to[lane]
        };
        Some((node, road, at))
    }
}
