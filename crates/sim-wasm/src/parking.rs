//! Thin wasm-bindgen bridge for parking supply, requirements, garages and previews (ADR 0097).
use crate::Sim;
use sim::Command;
use sim::world::{GarageKind, ParkingPolicy};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
impl Sim {
    pub fn place_garage(&mut self, kind: u8, x: f32, y: f32) -> bool {
        GarageKind::from_u8(kind)
            .is_some_and(|kind| self.apply(Command::PlaceGarage { kind, x, y }))
    }

    pub fn garage_preview(&mut self, kind: u8, x: f32, y: f32) -> Vec<f32> {
        let mut v = Vec::new();
        if let Some(kind) = GarageKind::from_u8(kind) {
            self.world.write_garage_preview(kind, x, y, &mut v);
        }
        v
    }

    pub fn set_parking_policy(
        &mut self,
        res: u8,
        com: u8,
        off: u8,
        ind: u8,
        curb_fee: u8,
        garage_fee: u8,
    ) -> bool {
        self.apply(Command::SetParkingPolicy(ParkingPolicy {
            res,
            com,
            off,
            ind,
            curb_fee,
            garage_fee,
        }))
    }

    /// `[res, com, off, ind, curb_fee, garage_fee]`.
    pub fn parking_policy(&self) -> Vec<u8> {
        let p = self.world.parking.policy;
        vec![p.res, p.com, p.off, p.ind, p.curb_fee, p.garage_fee]
    }

    /// `[curb_stalls, curb_used, off_stalls, off_used, garage_stalls, garage_used, cruising, fee_income]`.
    pub fn parking_stats(&self) -> Vec<i32> {
        let s = self.world.parking_stats();
        vec![
            s.curb_stalls as i32,
            s.curb_used as i32,
            s.off_street_stalls as i32,
            s.off_street_used as i32,
            s.garage_stalls as i32,
            s.garage_used as i32,
            s.cruising as i32,
            s.fee_income,
        ]
    }

    pub fn parking_version(&self) -> u32 {
        self.world.parking.version
    }

    pub fn parking_activity_version(&self) -> u32 {
        self.world.parking.activity_version
    }

    // The layout buffers leave with the message. No second copy in the frame scratch space.
    pub fn parking_garages(&self) -> Vec<f32> {
        let mut out = Vec::new();
        self.world.write_garage_snapshot(&mut out);
        out
    }

    pub fn parking_curbs(&self) -> Vec<f32> {
        let mut out = Vec::new();
        self.world.write_curb_parking_snapshot(&mut out);
        out
    }

    pub fn parking_lots(&self) -> Vec<f32> {
        let mut out = Vec::new();
        self.world.write_lot_parking_snapshot(&mut out);
        out
    }

    pub fn parking_lot_use(&self) -> Vec<u16> {
        self.world.parking.building_used.clone()
    }

    pub fn parking_garage_use(&self) -> Vec<u16> {
        self.world.parking.garage_used.clone()
    }

    pub fn parking_curb_use(&self) -> Vec<u16> {
        self.world.parking.curb_used.as_flattened().to_vec()
    }

    pub fn parking_pressure(&self) -> Vec<f32> {
        self.world.parking.curb_cruise.clone()
    }

    /// Per packed building, in building_ids order. This stays fixed for its lifetime.
    pub fn building_stalls(&self) -> Vec<u8> {
        let stalls = &self.world.parking.building_stalls;
        self.world
            .buildings
            .active_buildings()
            .map(|b| stalls.get(b as usize).map_or(0, |&n| n.min(255) as u8))
            .collect()
    }

    pub fn parking_curb_cars(&self) -> Vec<f32> {
        let mut out = Vec::new();
        self.world.write_curb_cars(&mut out);
        out
    }

    /// `[cost, upkeep, stalls]` per `GarageKind`.
    pub fn garage_facts() -> Vec<u32> {
        GarageKind::ALL
            .into_iter()
            .flat_map(|k| {
                let (cost, upkeep) = k.price();
                [cost as u32, upkeep as u32, u32::from(k.stalls())]
            })
            .collect()
    }
}
