//! The river and its bridges (ADR 0074). Converts types only.

use crate::Sim;
use sim::CommandLog;
use sim::land::{Land, MapKind, MapSettings, Source};
use sim::world::Connections;
use sim::{Config, World};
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

/// `Connections`; both for an unknown one.
fn connections(v: Option<u8>) -> Connections {
    v.and_then(Connections::from_u8).unwrap_or_default()
}

/// A map to choose from on the New Town screen, without a town on it.
#[wasm_bindgen]
pub struct MapSketch {
    land: Land,
    bounds: [f32; 4],
    seed: u64,
    road: Vec<f32>,
    lines: Vec<f32>,
    rail: Vec<f32>,
    agriculture: Option<u8>,
}

impl MapSketch {
    fn new(source: Source, seed: u64, cols: u32, rows: u32, rough: bool) -> Self {
        let cfg = Config::default();
        let bounds = World::empty(cfg.clone(), cols, rows).bounds();
        let land = World::land_for(source, cfg, cols, rows, rough);
        Self {
            land,
            bounds,
            seed,
            road: Vec::new(),
            lines: Vec::new(),
            rail: Vec::new(),
            agriculture: None,
        }
    }
}

#[wasm_bindgen]
impl MapSketch {
    /// The map `Sim::on_map` would start on. `rough` ones are ready several times as soon and miss
    /// the smaller valleys.
    pub fn of_map(kind: u8, seed: u32, cols: u32, rows: u32, rough: bool) -> MapSketch {
        let kind = MapKind::from_u8(kind).unwrap_or(MapKind::Flat);
        let seed = seed.into();
        Self::new(Source::Kind { kind, seed }, seed, cols, rows, rough)
    }

    /// The map `Sim::on_custom` would start on.
    pub fn of_custom(settings: &[u8], seed: u32, cols: u32, rows: u32, rough: bool) -> MapSketch {
        let agriculture = settings.get(8).copied();
        let settings = decode_settings(settings);
        let seed = seed.into();
        Self {
            agriculture,
            ..Self::new(Source::Custom { settings, seed }, seed, cols, rows, rough)
        }
    }

    /// `[min_x, min_y, max_x, max_y]` of the map.
    pub fn bounds(&self) -> Vec<f32> {
        self.bounds.to_vec()
    }

    /// Works out what a town here would start with (ADR 0104, 0113), for `outside_road`, `old_lines` and
    /// `rail_line`.
    /// It takes a while, and on a rough map it would lie elsewhere.
    pub fn plan_start(&mut self) {
        self.plan_fields(self.agriculture, None);
    }
    /// The same for a town with this much farmland and these `Connections`, both if absent.
    pub fn plan_fields(&mut self, agriculture: Option<u8>, ways: Option<u8>) {
        self.agriculture = agriculture;
        let (road, past, rail) = World::start_with_fields(
            &self.land,
            self.bounds,
            self.seed,
            self.agriculture,
            connections(ways),
        );
        self.road = road;
        past.write_lines(&mut self.lines);
        rail.write_line(&mut self.rail);
    }

    /// As `Sim::rail_line`; empty before `plan_start`.
    pub fn rail_line(&self) -> Vec<f32> {
        self.rail.clone()
    }

    /// `[x, y]` along the road from outside; empty before `plan_start`.
    pub fn outside_road(&self) -> Vec<f32> {
        self.road.clone()
    }

    /// As `Sim::old_lines`; empty before `plan_start`.
    pub fn old_lines(&self) -> Vec<f32> {
        self.lines.clone()
    }

    /// As `Sim::river_outline`.
    pub fn river_outline(&self) -> Vec<f32> {
        let mut out = Vec::new();
        self.land.write_river(&mut out);
        out
    }

    /// As `Sim::land_heights`.
    pub fn heights(&self) -> Vec<i16> {
        self.land.heights().to_vec()
    }

    /// As `Sim::streams`.
    pub fn streams(&self) -> Vec<f32> {
        let mut out = Vec::new();
        self.land.write_streams(&mut out);
        out
    }

    /// As `Sim::land_climate`.
    pub fn climate(&self) -> Vec<u8> {
        self.land.climate().as_bytes().to_vec()
    }
}

#[wasm_bindgen]
impl Sim {
    /// A fresh city as the game starts one, with its road from outside (ADR 0104), on a `MapKind` with the rivers `seed` makes. Unknown
    /// kinds are flat.
    pub fn on_map(kind: u8, seed: u32, cols: u32, rows: u32) -> Sim {
        let kind = MapKind::from_u8(kind).unwrap_or(MapKind::Flat);
        Self::start(CommandLog::on_map(kind, seed as u64, cols, rows).with_outside_road())
    }

    /// The same with a share of farmland and its `Connections`, both if absent.
    pub fn farming_map(
        kind: u8,
        seed: u32,
        cols: u32,
        rows: u32,
        agriculture: u8,
        ways: Option<u8>,
    ) -> Sim {
        let kind = MapKind::from_u8(kind).unwrap_or(MapKind::Flat);
        let mut log = CommandLog::on_map(kind, seed.into(), cols, rows).with_outside_road();
        log.agriculture = Some(agriculture.min(100));
        log.connections = connections(ways);
        Self::start(log)
    }
    /// A fresh city on a dynamic custom map (ADR 0102). `settings` is
    /// `[water, shoreline, lakes, relief, cliffs, forest, warmth, lushness, agriculture]`, `ways` as in `farming_map`.
    pub fn on_custom(settings: &[u8], seed: u32, cols: u32, rows: u32, ways: Option<u8>) -> Sim {
        let mut log = CommandLog::on_custom(decode_settings(settings), seed as u64, cols, rows)
            .with_outside_road();
        log.agriculture = settings.get(8).copied();
        log.connections = connections(ways);
        Self::start(log)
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

    /// The land past the map (ADR 0103): `[x0, y0, cell, cols, rows]` per grid, the widest first.
    /// The finest that holds a point has its height. Empty if no map made it.
    pub fn beyond_frames(&self) -> Vec<f32> {
        let mut out = Vec::new();
        self.world.land.write_beyond_frames(&mut out);
        out
    }

    /// The heights on the grids of `beyond_frames`, one after the other, in decimetres.
    pub fn beyond_heights(&self) -> Vec<i16> {
        let mut out = Vec::new();
        self.world.land.write_beyond_heights(&mut out);
        out
    }

    /// The rivers and seas past the map: see `Beyond::write_water`.
    pub fn beyond_water(&self) -> Vec<f32> {
        let mut out = Vec::new();
        self.world.land.write_beyond_water(&mut out);
        out
    }

    /// The streams on the map and past it, for looks only (ADR 0105): see `Beyond::write_streams`.
    pub fn streams(&self) -> Vec<f32> {
        let mut out = Vec::new();
        self.world.land.write_streams(&mut out);
        out
    }

    /// `[n, x0, y0, …]` per end of the road from outside; see `World::write_outside_tails`.
    pub fn outside_tails(&mut self) -> Vec<f32> {
        self.world.write_outside_tails(&mut self.buf);
        self.buf.clone()
    }

    /// `[ax, ay, bx, by]` of a first street to suggest; see `World::write_first_street`.
    pub fn first_street(&mut self) -> Vec<f32> {
        self.world.write_first_street(&mut self.buf);
        self.buf.clone()
    }

    /// `[kind, n, x0, y0, …]` per old farm lane (0), field edge (1) and river crossing (2) there was
    /// before the town (ADR 0113).
    pub fn old_lines(&mut self) -> Vec<f32> {
        self.world.land.past().write_lines(&mut self.buf);
        self.buf.clone()
    }

    /// `[x, y]` per corner of each old field, four to a field.
    pub fn old_fields(&mut self) -> Vec<f32> {
        self.world.land.past().write_fields(&mut self.buf);
        self.buf.clone()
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

    /// How much of the shore at each point of `river_outline` is rock, 0 to 255 (ADR 0107).
    pub fn rocky_shore(&self) -> Vec<u8> {
        let mut out = Vec::new();
        self.world.land.write_rocky(&mut out);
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
