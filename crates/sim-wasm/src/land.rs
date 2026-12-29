//! The river and its bridges (ADR 0074). Converts types only.

use crate::Sim;
use sim::CommandLog;
use sim::land::{MapKind, MapSettings};
use wasm_bindgen::prelude::*;

fn decode_settings(s: &[u8]) -> MapSettings {
    let at = |i: usize| s.get(i).copied().unwrap_or(0);
    MapSettings {
        water: at(0),
        shoreline: at(1),
        lakes: at(2),
        relief: at(3),
        cliffs: at(4),
        forest: at(5),
        warmth: at(6),
        lushness: at(7),
    }
    .clamped()
}

#[wasm_bindgen]
impl Sim {
    /// A fresh city as `empty` starts one, on a `MapKind` with the rivers `seed` makes. Unknown
    /// kinds are flat.
    pub fn on_map(kind: u8, seed: u32, cols: u32, rows: u32) -> Sim {
        let kind = MapKind::from_u8(kind).unwrap_or(MapKind::Flat);
        Self::start(CommandLog::on_map(kind, seed as u64, cols, rows))
    }

    /// A fresh city on a dynamic custom map (ADR 0102). `settings` is
    /// `[water, shoreline, lakes, relief, cliffs, forest, warmth, lushness]`.
    pub fn on_custom(settings: &[u8], seed: u32, cols: u32, rows: u32) -> Sim {
        Self::start(CommandLog::on_custom(
            decode_settings(settings),
            seed as u64,
            cols,
            rows,
        ))
    }

    /// `[min_x, min_y, max_x, max_y]` of the map `on_map` would make, then its rivers as in
    /// `river_outline`, for choosing one.
    pub fn map_preview(kind: u8, seed: u32, cols: u32, rows: u32) -> Vec<f32> {
        let sim = Self::on_map(kind, seed, cols, rows);
        let mut out = sim.world.bounds().to_vec();
        out.extend(sim.river_outline());
        out
    }

    /// Preview bounds and river outline for a custom map (ADR 0102).
    pub fn custom_preview(settings: &[u8], seed: u32, cols: u32, rows: u32) -> Vec<f32> {
        let sim = Self::on_custom(settings, seed, cols, rows);
        let mut out = sim.world.bounds().to_vec();
        out.extend(sim.river_outline());
        out
    }

    /// The height of each grid point over `land_edges` in centimetres, row by row, 0 on the plain
    /// and below it in the river; empty on a map without hills (ADR 0100).
    pub fn land_heights(&self) -> Vec<i16> {
        self.world.land.heights().to_vec()
    }

    /// `[warmth, lushness, forest]` of the map's climate, each `0..=100` (ADR 0102).
    pub fn land_climate(&self) -> Vec<u8> {
        self.world.land.climate().as_bytes().to_vec()
    }

    /// `land_heights` of the map `map_preview` answers for.
    pub fn map_heights(kind: u8, seed: u32, cols: u32, rows: u32) -> Vec<i16> {
        Self::on_map(kind, seed, cols, rows).land_heights()
    }

    /// `land_heights` of the map `custom_preview` answers for.
    pub fn custom_heights(settings: &[u8], seed: u32, cols: u32, rows: u32) -> Vec<i16> {
        Self::on_custom(settings, seed, cols, rows).land_heights()
    }

    /// `[min_x, min_y, max_x, max_y]` where the rivers leave the map; empty on a flat map.
    pub fn land_edges(&self) -> Vec<f32> {
        self.world.land.edges()
    }

    /// `[n, x0, y0, …]` per ring of the river's edge, the river on its left; see
    /// `Land::write_river`. Empty on a flat map.
    pub fn river_outline(&self) -> Vec<f32> {
        let mut out = Vec::new();
        self.world.land.write_river(&mut out);
        out
    }

    /// `[ax, ay, bx, by, class]` per bridge, bank to bank; see `World::write_bridges`.
    pub fn bridges(&mut self) -> Vec<f32> {
        self.world.write_bridges(&mut self.buf);
        self.buf.clone()
    }

    /// `[refusal, dollars]`, then as `bridges` for those the road through these points would
    /// build; see `World::write_draft_bridges`. Unknown classes build nothing.
    pub fn draft_bridges(&mut self, points: &[f32], class: u32) -> Vec<f32> {
        match self.world.class_of(class) {
            Some(class) => self.world.write_draft_bridges(points, class, &mut self.buf),
            None => self.buf.clear(),
        }
        self.buf.clone()
    }
}
