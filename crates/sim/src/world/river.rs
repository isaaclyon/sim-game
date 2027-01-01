//! Cities beside a river, and what the page draws of the river and its bridges (ADR 0074).

use super::{Config, World};
use crate::geometry::Shape;
use crate::land::{self, Land, MapKind, MapSettings, Refusal, Source};
use crate::pollution::POLLUTION_CELL;
use crate::road::RoadClass;
use crate::snap::{self, Join};

/// Floats per bridge in `write_bridges`.
pub const BRIDGE_STRIDE: usize = 5;

impl World {
    /// A fresh city beside a river the seed makes, on a map like `empty`'s.
    pub fn river(cfg: Config, cols: u32, rows: u32) -> Self {
        Self::on_map(MapKind::River, cfg, cols, rows)
    }

    /// A fresh city on a kind of map (ADR 0080), whose rivers the seed makes. `Flat` is `empty`.
    pub fn on_map(kind: MapKind, cfg: Config, cols: u32, rows: u32) -> Self {
        let mut world = Self::empty(cfg, cols, rows);
        world.land = Land::new(kind, world.cfg.seed, world.bounds());
        world.fit_shore();
        world.value_land();
        world
    }

    /// A fresh city on a dynamic custom map (ADR 0102).
    pub fn on_custom(settings: MapSettings, cfg: Config, cols: u32, rows: u32) -> Self {
        let mut world = Self::empty(cfg, cols, rows);
        world.land = Land::custom(settings, world.cfg.seed, world.bounds());
        world.fit_shore();
        world.value_land();
        world
    }

    /// The land `on_map` or `on_custom` would start on, for choosing one; if `rough`, sooner and
    /// without its smaller valleys.
    pub fn land_for(source: Source, cfg: Config, cols: u32, rows: u32, rough: bool) -> Land {
        Land::made(source, Self::empty(cfg, cols, rows).bounds(), rough)
    }

    /// Works out what the river and the view add to land value; call it when the land is set.
    pub(super) fn fit_shore(&mut self) {
        let p = &self.pollution;
        self.shore = self
            .land
            .shore_boost((p.x0, p.y0), POLLUTION_CELL, [p.cols, p.rows]);
        self.views = self
            .land
            .view_boost((p.x0, p.y0), POLLUTION_CELL, [p.cols, p.rows]);
    }

    /// `[ax, ay, bx, by, class]` per bridge: the straight part of a road that stands over the
    /// river, bank to bank. Changes nothing.
    pub fn write_bridges(&self, out: &mut Vec<f32>) {
        out.clear();
        let mut spans = Vec::new();
        for road in self.roads.active_roads() {
            spans.clear();
            self.land.write_bridges(self.roads.shape(road), &mut spans);
            let class = self.roads.road_class(road).code() as f32;
            for [a, b] in &spans {
                out.extend([a.0, a.1, b.0, b.1, class]);
            }
        }
    }

    /// What the land makes of the road through guided raw points (as `write_road_draft`): why
    /// it refuses it, if it does (`Refusal`, else 0), what its bridges add to the price in
    /// dollars, then `[ax, ay, bx, by, class]` per bridge it would build. For one point, whether a road could start there. Changes nothing.
    pub fn write_draft_bridges(&self, raw: &[f32], class: RoadClass, out: &mut Vec<f32>) {
        out.clear();
        out.extend([0.0, 0.0]);
        let shape = match self.draft(raw).points[..] {
            [p] => {
                out[0] = self.no_start(p).map_or(0.0, |why| f32::from(why as u8));
                return;
            }
            [a, b] => Shape {
                a,
                b,
                control: None,
            },
            [a, c, b] => Shape {
                a,
                b,
                control: Some(c),
            },
            _ => return,
        };
        match self.plan_road(shape, class) {
            Ok(plan) => {
                let mut spans = Vec::new();
                let mut metres = 0.0;
                for (leg, _) in plan.new_legs(&self.roads) {
                    self.land.write_bridges(leg, &mut spans);
                    metres +=
                        self.land.bridge_m(leg) - self.land.past.saving(&self.land, leg).bridge_m;
                }
                out[1] = (metres * land::build_rate(class)).round() as f32;
                for [a, b] in spans {
                    out.extend([a.0, a.1, b.0, b.1, class.code() as f32]);
                }
            }
            Err(why) => out[0] = why.map_or(0.0, |why| f32::from(why as u8)),
        }
    }

    /// Why no road can start here, if the land has a say in it.
    fn no_start(&self, p: (f32, f32)) -> Option<Refusal> {
        let stop = snap::snap_end(&self.roads, p.0, p.1);
        let at = (stop.x, stop.y);
        match stop.join {
            _ if self.land.off_map(at) => Some(Refusal::OffMap),
            Join::New if self.land.needs_bridge(at) => Some(Refusal::End),
            Join::Split(_) if self.land.needs_bridge(at) => Some(Refusal::Junction),
            _ if self.land.on_cliff(at) => Some(Refusal::Cliff),
            _ => None,
        }
    }
}
