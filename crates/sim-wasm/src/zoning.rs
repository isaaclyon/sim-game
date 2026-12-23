//! Zoning by block, street side, lot or area (ADR 0083).

use sim::{Command, Pick, Zone};
use wasm_bindgen::prelude::*;

use crate::Sim;

fn points(path: &[f32]) -> Vec<(f32, f32)> {
    path.chunks_exact(2).map(|p| (p[0], p[1])).collect()
}

#[wasm_bindgen]
impl Sim {
    /// Zones what a drag along `path`, `[x, y]` per point, picks; see `Command::ZoneSweep`.
    /// Unknown picks and zones change nothing.
    pub fn sweep_zone(&mut self, pick: u8, path: &[f32], zone: u8) -> bool {
        let (Some(pick), Some(zone)) = (Pick::from_u8(pick), Zone::from_u8(zone)) else {
            return false;
        };
        let path = points(path);
        self.apply(Command::ZoneSweep { pick, path, zone })
    }

    /// What `sweep_zone` would change; see `World::write_zone_preview`.
    pub fn zone_preview(&mut self, pick: u8, path: &[f32], zone: u8) -> Vec<f32> {
        let mut out = vec![0.0; 5];
        if let (Some(pick), Some(zone)) = (Pick::from_u8(pick), Zone::from_u8(zone)) {
            (self.world).write_zone_preview(pick, &points(path), zone, &mut out);
        }
        out
    }
}
