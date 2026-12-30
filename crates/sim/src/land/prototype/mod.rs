//! PROTOTYPE, not used by the game (docs/explorations/realistic-terrain.md). Land whose ridges and
//! valleys rivers have cut: it rises where the recipe says, rivers wear it down to the water the
//! map already has, and soil creeps. `examples/terrain_gallery.rs` draws and measures it.
//!
//! The whole landscape round the map is worked out coarsely first, then the map and a margin again
//! on ever finer grids, so what crosses the map's edge was made in one piece. Only adds, multiplies,
//! divides and takes square roots.

mod around;
mod creep;
mod floors;
mod flow;
mod frame;
mod rain;
mod shape;

pub use frame::Frame;
pub use shape::{Recipe, Rock};

use super::slopes::SUMMIT;
use super::{BED, EDGE, FALL, LAND_CELL, Land, SEABED};
use crate::rng::mix;
use around::{Around, FAR};
use flow::{Flow, Hold};
use frame::Bent;

/// Heights in metres over part of the world, water as the level of the plain.
#[derive(Clone)]
pub struct Layer {
    pub frame: Frame,
    pub heights: Vec<f32>,
}

/// A map and what is round it.
pub struct Made {
    /// The playable map.
    pub land: Land,
    /// The world out to where fog hides it, coarsely; then the map and some way round it; then
    /// the map and a narrow margin as finely as the map itself. Each lies inside the one before.
    pub layers: Vec<Layer>,
    /// Square metres that drain through each point of the last layer, for drawing streams.
    pub drained: Vec<f32>,
    water: Around,
}

/// One pass over a grid.
struct Pass {
    /// How far past the map, and how far apart its points are, metres.
    past: f32,
    cell: f32,
    rounds: u32,
    time: f32,
    luck: f32,
    /// As in `Bent`.
    push: f32,
}

const PASSES: [Pass; 5] = [
    Pass {
        past: 22_000.0,
        cell: 256.0,
        rounds: 60,
        time: 1.0,
        luck: 0.9,
        push: 2.4,
    },
    Pass {
        past: 11_000.0,
        cell: 128.0,
        rounds: 20,
        time: 1.0,
        luck: 0.9,
        push: 2.4,
    },
    Pass {
        past: 6_500.0,
        cell: 64.0,
        rounds: 20,
        time: 1.0,
        luck: 0.9,
        push: 2.4,
    },
    Pass {
        past: 2_800.0,
        cell: 32.0,
        rounds: 12,
        time: 1.0,
        luck: 0.6,
        push: 2.4,
    },
    // Its points are the map's.
    Pass {
        past: 640.0,
        cell: LAND_CELL,
        rounds: 7,
        time: 0.7,
        luck: 0.4,
        push: 0.0,
    },
];

/// Raises the land round the water of `water`, whose own hills are ignored. `passes` under five
/// stops early, for a preview: the same valleys, less finely.
pub fn raise(water: &Land, seed: u64, recipe: &Recipe, passes: usize) -> Made {
    let map = Frame {
        x0: water.x0,
        y0: water.y0,
        cell: LAND_CELL,
        cols: water.cols as usize,
        rows: water.rows as usize,
    };
    let seed = mix(seed, 0x7570_6c69_6674);
    let low: Vec<i16> = water.heights.iter().map(|&h| h.min(0)).collect();
    let world = map.wider(PASSES[0].past, PASSES[0].cell);
    let around = Around::new(map, &low, world, mix(seed, 1));
    let mut layers: Vec<Layer> = Vec::new();
    let mut outer: Option<(Bent, Flow)> = None;
    let mut scale = recipe.peak / 12.0;
    for (n, pass) in PASSES.iter().take(passes.max(1)).enumerate() {
        let grid = Bent::new(
            map.wider(pass.past, pass.cell),
            mix(seed, 20 + n as u64),
            pass.push,
        );
        let before = layers.last().zip(outer.as_ref());
        let (mut heights, flow) = wear(
            &grid, &map, &around, before, pass, seed, recipe, &mut scale, n,
        );
        let frame = grid.frame;
        if pass.push > 0.0 {
            heights = (0..frame.len())
                .map(|k| frame.sample(&heights, grid.back(frame.at(k))))
                .collect();
        }
        layers.push(Layer { frame, heights });
        outer = Some((grid, flow));
    }
    for layer in &mut layers {
        for k in 0..layer.frame.len() {
            layer.heights[k] = squash(
                recipe.rock.beds(layer.heights[k]),
                map.past(layer.frame.at(k)),
            );
        }
    }
    let last = &layers[layers.len() - 1];
    let middle = map.middle();
    let heights = (0..map.len())
        .map(|k| {
            if low[k] < 0 {
                return low[k];
            }
            let p = map.at(k);
            let site = super::river::ease(frame::dist(p, middle), 240.0, 420.0);
            let h = last.frame.sample(&last.heights, p) * site;
            (h * 100.0).round().clamp(0.0, f32::from(SUMMIT)) as i16
        })
        .collect();
    let bounds = [map.x0, map.y0, map.far().0, map.far().1];
    let land = Land::of(bounds, water.cols, water.rows, heights, water.climate);
    let drained = outer.map(|(_, f)| f.area).unwrap_or_default();
    Made {
        land,
        layers,
        drained,
        water: around,
    }
}

/// Lowers high land smoothly to below the summit a save allows, so tops keep their shape and water
/// still runs where it did. `past` the map mountains may stand higher.
fn squash(h: f32, past: f32) -> f32 {
    let free = 120.0;
    let room = f32::from(SUMMIT) / 100.0 - free + past * 0.012;
    let over = (h - free).max(0.0);
    h.min(free) + room * over / (room + over)
}

#[allow(clippy::too_many_arguments)]
fn wear(
    grid: &Bent,
    map: &Frame,
    around: &Around,
    outer: Option<(&Layer, &(Bent, Flow))>,
    pass: &Pass,
    seed: u64,
    recipe: &Recipe,
    scale: &mut f32,
    n: usize,
) -> (Vec<f32>, Flow) {
    let f = grid.frame;
    let mut dry = around.dry(&f);
    if pass.push > 0.0 {
        dry = (0..f.len()).map(|k| f.sample(&dry, grid.at(k))).collect();
    }
    // On a coarse grid a river narrower than a cell still has to be there.
    let bank = f32::from(-EDGE) / FALL;
    let wet: Vec<bool> = dry.iter().map(|&d| d < bank.max(f.cell * 0.55)).collect();
    let away = shape::away(&f, &wet);
    let mut uplift = recipe.uplift(seed, map, grid, &away);
    let mut hold: Vec<Hold> = wet
        .iter()
        .map(|&w| if w { Hold::Base } else { Hold::Free })
        .collect();
    let mut inflow = vec![0.0; f.len()];
    let mut held = wet.clone();
    let mut before = vec![0.0; f.len()];
    let mut flow = Flow::new(f.len());
    let mut h: Vec<f32> = match outer {
        None => {
            // Land with no water at all drains off the edge of the world.
            if !wet.contains(&true) {
                edge(&f).for_each(|k| hold[k] = Hold::Base);
            }
            (0..f.len())
                .map(|k| 4.0 * frame::noise(mix(seed, 7), f.at(k), f.cell * 2.0))
                .collect()
        }
        Some((layer, (wide, drains))) => {
            let holds = |k: usize| f.holds(grid.back(wide.at(k)));
            for k in edge(&f) {
                // Rivers leave this grid where they left the one round it.
                let at = wide.frame.nearest(wide.back(grid.at(k)));
                if !holds(drains.to[at] as usize) {
                    hold[k] = Hold::Base;
                }
            }
            for (k, &to) in drains.to.iter().enumerate() {
                if holds(to as usize) && !holds(k) {
                    inflow[f.nearest(grid.back(wide.at(to as usize)))] += drains.area[k];
                }
            }
            (0..f.len())
                .map(|k| {
                    let p = grid.at(k);
                    let bump = frame::noise(mix(seed, 8 + n as u64), p, f.cell * 2.5) - 0.5;
                    layer.frame.smooth(&layer.heights, p)
                        + bump * uplift[k].min(1.0) * f.cell * 0.05
                })
                .collect()
        }
    };
    h.iter_mut()
        .zip(&wet)
        .filter(|(_, w)| **w)
        .for_each(|(h, _)| *h = 0.0);
    if recipe.plateau && n == 0 {
        h.iter_mut()
            .zip(&uplift)
            .for_each(|(h, u)| *h += recipe.peak * u.min(1.0));
    }
    if recipe.plateau {
        uplift.fill(0.0);
    }
    uplift.iter_mut().for_each(|u| *u *= *scale);
    for round in 0..pass.rounds {
        // New dice every round let valleys shift about, so they settle along none of the grid's ways.
        flow.route(
            &f,
            &h,
            &hold,
            &inflow,
            mix(seed, u64::from(round / 4) + ((n as u64) << 32)),
            pass.luck,
        );
        if recipe.floor > 0.0 && round + 3 == pass.rounds && n > 0 {
            floors::widen(&f, &mut h, &hold, &flow.area, recipe.floor);
        }
        flow.wear(&f, &mut h, &hold, &uplift, pass.time, &recipe.rock);
        // Streams carry off the soil that creeps into them. Were they to fill with it, a stream one
        // cell wide would have to be the steeper the finer the grid is. They take it over by degrees,
        // or each would start in a hole.
        let least = (2.0 * recipe.creep).max(6.0 * f.cell * f.cell);
        for (k, held) in held.iter_mut().enumerate() {
            *held = wet[k] || flow.area[k] > least * 5.0;
        }
        before.copy_from_slice(&h);
        creep::creep(&f, &mut h, &held, recipe.creep * pass.time);
        for k in (0..h.len()).filter(|&k| flow.area[k] > least && !held[k]) {
            h[k] += (before[k] - h[k]).min(0.0) * (flow.area[k] / least - 1.0) / 4.0;
        }
        // Heights are in proportion to the uplift, so the recipe's peak is met by scaling both.
        if n == 0 && !recipe.plateau && round % 10 == 9 {
            let mut tops: Vec<f32> = (0..f.len())
                .filter(|&k| map.holds(grid.at(k)))
                .map(|k| h[k])
                .collect();
            tops.sort_by(f32::total_cmp);
            let by = (recipe.peak * 0.55 / tops[tops.len() * 98 / 100].max(0.5)).clamp(0.2, 5.0);
            *scale *= by;
            h.iter_mut().chain(&mut uplift).for_each(|v| *v *= by);
        }
    }
    if n + 1 == PASSES.len() {
        // A stream's bed is one cell wide and its banks as steep as they come. Weather softens
        // them, and what that leaves without a way out fills up.
        rain::fall(&f, &mut h, &wet, recipe.drops, mix(seed, 40));
        creep::creep(&f, &mut h, &wet, recipe.soften);
        flow.route(&f, &h, &hold, &inflow, seed, 0.0);
        flow.fill(&f, &mut h, &hold);
    }
    (h, flow)
}

fn edge(f: &Frame) -> impl Iterator<Item = usize> + use<> {
    let (c, r) = (f.cols, f.rows);
    (0..c * r).filter(move |k| k % c == 0 || k % c == c - 1 || k / c == 0 || k / c == r - 1)
}

impl Made {
    /// Metres above the plain anywhere: the finest layer there, eased into the next near its edge.
    pub fn height(&self, p: (f32, f32)) -> f32 {
        let mut out = self.layers[0].frame.smooth(&self.layers[0].heights, p);
        for layer in &self.layers[1..] {
            let far = layer.frame.far();
            let f = &layer.frame;
            let within = (p.0 - f.x0)
                .min(far.0 - p.0)
                .min(p.1 - f.y0)
                .min(far.1 - p.1);
            let margin = self.land.x0 - f.x0;
            if within > 0.0 {
                let t = super::river::ease(within, 0.0, (f.cell * 60.0).min(margin));
                out += (f.smooth(&layer.heights, p) - out) * t;
            }
        }
        out
    }

    /// The land and its water `by` metres past the map, as finely as the map, for a picture.
    pub fn wide(&self, by: f32) -> Land {
        let first = Frame {
            x0: self.land.x0,
            y0: self.land.y0,
            cell: LAND_CELL,
            cols: self.land.cols as usize,
            rows: self.land.rows as usize,
        };
        let f = first.wider(by, LAND_CELL);
        let dry = self.water.dry(&f);
        let heights = (0..f.len())
            .map(|k| {
                let p = f.at(k);
                if first.holds(p) {
                    return self.land.heights[first.nearest(p)];
                }
                if dry[k] >= f32::from(-EDGE) / FALL {
                    return (self.height(p) * 100.0).clamp(0.0, 32_000.0) as i16;
                }
                let bed = if dry[k] <= -0.5 * FAR { SEABED } else { BED };
                (f32::from(EDGE) + dry[k] * FALL).clamp(f32::from(bed), 0.0) as i16
            })
            .collect();
        let far = f.far();
        Land::of(
            [f.x0, f.y0, far.0, far.1],
            f.cols as u32,
            f.rows as u32,
            heights,
            self.land.climate,
        )
    }
}
