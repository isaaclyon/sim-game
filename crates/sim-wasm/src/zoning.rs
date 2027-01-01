//! Zoning by block, street side, lot or area (ADR 0083).

use sim::{Command, Pick, Zone};
use wasm_bindgen::prelude::*;

use crate::Sim;

fn points(path: &[f32]) -> Vec<(f32, f32)> {
    path.chunks_exact(2).map(|p| (p[0], p[1])).collect()
}

#[wasm_bindgen]
impl Sim {
    pub fn fields(&self) -> Vec<f32> {
        self.world.fields()
    }
    pub fn farm(&mut self, action: u8, path: &[f32]) -> bool {
        self.apply(Command::Farm {
            action,
            path: points(path),
        })
    }
    pub fn farm_preview(&self, action: u8, path: &[f32]) -> Vec<f32> {
        self.world.farm_preview(action, &points(path))
    }
    /// Zones what a drag along `path`, `[x, y]` per point, picks; see `Command::ZoneSweep`.
    /// Unknown picks and zones change nothing.
    pub fn sweep_zone(&mut self, pick: u8, path: &[f32], zone: u8) -> bool {
        let (Some(pick), Some(zone)) = (Pick::from_u8(pick), Zone::from_u8(zone)) else {
            return false;
        };
        let path = points(path);
        self.apply(Command::ZoneSweep { pick, path, zone })
    }

    /// The zone byte of each lot, in the order of `lot_outlines`.
    pub fn lot_zones(&self) -> Vec<u8> {
        self.world.lot_zones()
    }

    /// `zone_cells` without those of zoned lots that border unzoned ground.
    pub fn loose_zones(&self) -> Vec<u8> {
        self.world.loose_zones()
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
