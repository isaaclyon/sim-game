//! Land whose ridges and valleys rivers have cut (ADR 0103): it rises where the recipe says, rivers
//! wear it down to the water the map already has, and soil creeps down its slopes. Only adds,
//! multiplies, divides and takes square roots, so every machine makes the same land.

mod around;
mod creep;
mod floors;
mod flow;
mod frame;
mod passes;
mod rain;
mod shape;
#[cfg(test)]
mod tests;

pub(crate) use around::{Path, Sea};
pub(crate) use frame::Frame;
pub(super) use shape::Recipe;

use super::beyond::Beyond;
use super::canvas::dist;
use super::slopes::SUMMIT;
use super::{EDGE, FALL};
use crate::rng::mix;
use around::{Around, FAR};
use flow::{Flow, Hold};
use frame::Bent;
use passes::{PASSES, Pass, ROUGH};

/// The first streets' ground is quite level this far from the middle, and as the land is there from
/// the second, metres.
const SITE: (f32, f32) = (240.0, 420.0);

/// One pass's heights, metres.
struct Layer {
    frame: Frame,
    heights: Vec<f32>,
}

/// Raises the land of `map` round its water, whose heights in centimetres `heights` holds, and makes
/// the land past the map with it. `rough` stops early.
pub(super) fn raise(
    map: Frame,
    heights: &mut [i16],
    seed: u64,
    recipe: &Recipe,
    rough: bool,
) -> Beyond {
    let seed = mix(seed, 0x7570_6c69_6674);
    let world = map.wider(PASSES[0].past, PASSES[0].cell);
    let around = Around::new(map, heights, world, mix(seed, 1));
    let mut layers: Vec<Layer> = Vec::new();
    let mut outer: Option<(Bent, Flow)> = None;
    let mut scale = recipe.peak / 12.0;
    // Nothing near a level map needs more than its scenery does.
    let passes = if rough || recipe.level {
        &PASSES[..ROUGH]
    } else {
        &PASSES
    };
    for (n, pass) in passes.iter().enumerate() {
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
            let past = map.past(layer.frame.at(k));
            let h = squash(recipe.rock.stand(layer.heights[k]), past);
            // Water that finds no way out stands on a plain: round a level map it would be a step.
            let share = match recipe.level {
                true => super::river::ease(past, shape::LEVEL.0, shape::LEVEL.1),
                false => 1.0,
            };
            layer.heights[k] = h * share;
        }
    }
    if recipe.rock.beds > 0.0 {
        let Layer { frame, heights } = &mut layers[passes.len() - 1];
        creep::weather(frame, heights, recipe.rock.beds);
    }
    if !recipe.level {
        let last = &layers[layers.len() - 1];
        let middle = map.middle();
        // The first streets' ground is level at the height of its lowest point: water that finds no
        // way out has filled it to there, and any lower it would lie in a pit with cliffs round it.
        let floor = (0..heights.len())
            .filter(|&k| dist(map.at(k), middle) < SITE.1)
            .map(|k| last.frame.sample(&last.heights, map.at(k)))
            .fold(f32::INFINITY, f32::min)
            .max(0.0);
        for (k, height) in heights.iter_mut().enumerate().filter(|(_, h)| **h >= 0) {
            let p = map.at(k);
            let site = super::river::ease(dist(p, middle), SITE.0, SITE.1);
            let h = floor + (last.frame.sample(&last.heights, p) - floor) * site;
            *height = (h * 100.0).round().clamp(0.0, f32::from(SUMMIT)) as i16;
        }
    }
    let made = layers.into_iter().map(|l| (l.frame, l.heights)).collect();
    Beyond::new(&map, made, around.rivers, around.seas)
}

/// Lowers high land smoothly to below the summit a map may have, so tops keep their shape and water
/// still runs where it did. `past` the map mountains may stand higher.
fn squash(h: f32, past: f32) -> f32 {
    let free = 120.0;
    let room = f32::from(SUMMIT) / 100.0 - free + past * 0.06;
    let over = (h - free).max(0.0);
    h.min(free) + room * over / (room + over)
}

/// A low way out of a lake counts as this far from water, metres.
const GAP: f32 = 60.0;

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
    let mut away: Vec<f32> = (wet.iter().zip(around.gaps(&f)))
        .map(|(&wet, gap)| match wet {
            true => 0.0,
            false if gap < FAR => GAP + gap.max(0.0),
            false => 1e9,
        })
        .collect();
    shape::spread(&f, &mut away, 1.0);
    let mut uplift = recipe.uplift(seed, map, grid, &away);
    let loose = recipe.loose(seed, grid);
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
        creep::creep(&f, &mut h, &held, &loose, recipe.creep * pass.time);
        for k in (0..h.len()).filter(|&k| flow.area[k] > least && !held[k]) {
            h[k] += (before[k] - h[k]).min(0.0) * (flow.area[k] / least - 1.0) / 4.0;
        }
        // Heights are in proportion to the uplift, so the recipe's peak is met by scaling both.
        if n == 0 && !recipe.level && round % 10 == 9 {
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
        creep::creep(&f, &mut h, &wet, &loose, recipe.soften);
        shape::spread(&f, &mut h, recipe.limit);
        flow.route(&f, &h, &hold, &inflow, seed, 0.0);
        flow.fill(&f, &mut h, &hold);
    }
    (h, flow)
}

fn edge(f: &Frame) -> impl Iterator<Item = usize> + use<> {
    let (c, r) = (f.cols, f.rows);
    (0..c * r).filter(move |k| k % c == 0 || k % c == c - 1 || k / c == 0 || k / c == r - 1)
}
