use crate::Sim;
use sim::{Command, world::ParkKind};
use wasm_bindgen::prelude::*;
#[wasm_bindgen]
impl Sim {
    pub fn place_park(&mut self, kind: u8, x: f32, y: f32) -> bool {
        ParkKind::from_u8(kind).is_some_and(|kind| self.apply(Command::PlacePark { kind, x, y }))
    }
    pub fn park_preview(&mut self, kind: u8, x: f32, y: f32) -> Vec<f32> {
        let mut v = vec![];
        if let Some(kind) = ParkKind::from_u8(kind) {
            self.world.write_park_preview(kind, x, y, &mut v);
        }
        v
    }
    pub fn parks_version(&self) -> u32 {
        self.world.parks.version
    }
    pub fn park_ids(&self) -> Vec<u32> {
        let p = &self.world.parks;
        p.ids().map(|i| p.building[i]).collect()
    }
    pub fn parks(&mut self) -> Vec<f32> {
        self.world.write_parks(&mut self.buf);
        self.buf.clone()
    }
    /// See `World::write_visitors`.
    pub fn park_visitors(&self) -> Vec<u32> {
        let mut v = vec![];
        self.world.write_visitors(&mut v);
        v
    }
    pub fn park_facts() -> Vec<u32> {
        ParkKind::ALL
            .into_iter()
            .flat_map(|k| {
                let (cost, upkeep) = k.price();
                let (open, close) = k.hours();
                [
                    cost as u32,
                    upkeep as u32,
                    open as u32,
                    close as u32,
                    k.capacity(),
                ]
            })
            .collect()
    }
}
