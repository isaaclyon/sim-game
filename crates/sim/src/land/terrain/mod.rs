//! Land whose ridges and valleys rivers have cut (ADR 0103): it rises where the recipe says, rivers
//! wear it down to the water the map already has, and soil creeps down its slopes. Only adds,
//! multiplies, divides and takes square roots, so every machine makes the same land.

mod around;
mod beds;
mod creep;
mod floors;
mod flow;
mod frame;
mod passes;
mod peaks;
mod rain;
mod shape;
mod streams;

pub(crate) use around::{Path, Sea};
pub(crate) use frame::Frame;
pub(super) use shape::{Recipe, ranges};
pub(crate) use streams::Stream;

use super::beyond::Beyond;
use super::canvas::dist;
use super::river::ease;
use super::slopes::SUMMIT;
use super::{EDGE, FALL};
use crate::geometry::Point;
use crate::rng::mix;
use around::{Around, FAR};
use beds::Beds;
use flow::{Flow, Hold};
use frame::Bent;
use passes::{PASSES, Pass, ROUGH};
use peaks::Peak;

/// The first streets' ground is quite level this far from the middle, and as the land is there from
/// the second, metres.
const SITE: (f32, f32) = (240.0, 800.0);
/// Its middle stands this much higher, metres, so that streams go round it.
const RISE: f32 = 1.0;
/// What `raise` makes of a map's seed.
const SALT: u64 = 0x7570_6c69_6674;
/// The first pass whose streams are drawn past the next one's grid.
const STREAMS: usize = 2;

/// The seed `ranges` takes, for a map's.
pub(super) fn hills(seed: u64) -> u64 {
    mix(seed, SALT)
}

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
    let seed = hills(seed);
    let world = map.wider(PASSES[0].past, PASSES[0].cell);
    let around = Around::new(map, heights, world, seed);
    let beds = Beds::new(seed, recipe.rock.beds);
    let mut layers: Vec<Layer> = Vec::new();
    let mut outer: Option<(Bent, Flow)> = None;
    let mut scale = recipe.peak / 12.0;
    // Nothing near a level map needs more than its scenery does.
    let passes = if rough || recipe.level {
        &PASSES[..ROUGH]
    } else {
        &PASSES
    };
    let mut streams: Vec<Stream> = Vec::new();
    let mut peaks = Vec::new();
    for (n, pass) in passes.iter().enumerate() {
        let grid = Bent::new(
            map.wider(pass.past, pass.cell),
            mix(seed, 20 + n as u64),
            pass.push,
        );
        let before = layers.last().zip(outer.as_ref());
        let mut land = wear(
            &grid, &map, &around, before, pass, seed, recipe, &mut scale, &mut peaks, n,
        );
        let last = n + 1 == passes.len();
        if last {
            land.settle(&grid, &map, recipe, &beds, seed);
        }
        if n >= STREAMS {
            let next = passes.get(n + 1).map(|p| map.wider(p.past, p.cell));
            streams::trace(
                &grid,
                (&land.flow, &land.hold, &land.dry),
                (recipe.spring, seed),
                |p| next.is_none_or(|f| !f.holds(p)),
                &mut streams,
            );
        }
        let frame = grid.frame;
        let Worn { mut h, flow, .. } = land;
        if pass.push > 0.0 {
            h = (0..frame.len())
                .map(|k| frame.sample(&h, grid.back(frame.at(k))))
                .collect();
        }
        layers.push(Layer { frame, heights: h });
        outer = Some((grid, flow));
    }
    streams::join(&mut streams);
    let lasts = layers.len() - 1;
    for (n, layer) in layers.iter_mut().enumerate() {
        for k in 0..layer.frame.len() {
            let past = map.past(layer.frame.at(k));
            let mut h = layer.heights[k];
            if n < lasts {
                h = squash(beds.stand(h, layer.frame.at(k)), past);
            }
            // Water that finds no way out stands on a plain: round a level map it would be a step.
            let share = match recipe.level {
                true => ease(past, shape::LEVEL.0, shape::LEVEL.1),
                false => 1.0,
            };
            layer.heights[k] = h * share;
        }
    }
    if !recipe.level {
        let last = &layers[lasts];
        for (k, height) in heights.iter_mut().enumerate().filter(|(_, h)| **h >= 0) {
            let h = last.frame.sample(&last.heights, map.at(k));
            *height = (h * 100.0).round().clamp(0.0, f32::from(SUMMIT)) as i16;
        }
    }
    let made = layers.into_iter().map(|l| (l.frame, l.heights)).collect();
    Beyond::new(&map, made, around.rivers, around.seas, streams)
}

/// What a pass leaves: heights in metres, which way water runs over them and where it ends.
struct Worn {
    h: Vec<f32>,
    flow: Flow,
    hold: Vec<Hold>,
    wet: Vec<bool>,
    dry: Vec<f32>,
    inflow: Vec<f32>,
}

impl Worn {
    /// Gives the last pass's land its final shape and lets water find its way over that.
    fn settle(&mut self, grid: &Bent, map: &Frame, recipe: &Recipe, beds: &Beds, seed: u64) {
        let (f, h) = (&grid.frame, &mut self.h);
        for (k, h) in h.iter_mut().enumerate() {
            *h = squash(beds.stand(*h, grid.at(k)), map.past(grid.at(k)));
        }
        if recipe.rock.beds > 0.0 {
            creep::weather(f, h, recipe.rock.beds);
        }
        // The first streets' ground is level at the height of its lowest point: water that finds no
        // way out has filled it to there, and any lower it would lie in a pit with cliffs round it.
        let middle = map.middle();
        let site: Vec<(usize, f32)> = (0..f.len())
            .map(|k| (k, dist(grid.at(k), middle)))
            .filter(|&(k, d)| d < SITE.1 && !self.wet[k])
            .collect();
        let floor = (site
            .iter()
            .filter(|v| v.1 < SITE.0 + 180.0)
            .map(|&(k, _)| h[k]))
        .fold(f32::INFINITY, f32::min)
        .max(0.0);
        for (k, d) in site {
            let own = ease(d, SITE.0, SITE.1);
            h[k] = floor + (h[k] - floor) * own + RISE * (1.0 - ease(d, 0.0, SITE.1));
        }
        self.flow.route(f, h, &self.hold, &self.inflow, seed, 0.0);
        self.flow.fill(f, h, &self.hold);
        // A valley that filled to its lip has a hard brink all round it, along the grid's points.
        let much = BRINK * (1.0 - recipe.rock.beds);
        if much > 0.0 {
            creep::creep(f, h, &self.wet, &vec![1.0; f.len()], much, creep::SHORT);
            self.flow.route(f, h, &self.hold, &self.inflow, seed, 0.0);
            self.flow.fill(f, h, &self.hold);
        }
    }
}

/// Lowers high land smoothly to below the summit a map may have, so tops keep their shape and water
/// still runs where it did. `past` the map mountains may stand higher.
fn squash(h: f32, past: f32) -> f32 {
    let free = 190.0;
    let room = f32::from(SUMMIT) / 100.0 - free + past * 0.25;
    let over = (h - free).max(0.0);
    h.min(free) + room * over / (room + over)
}

/// Hills are as high as their recipe says where a tenth of the map is this far from water, metres, and
/// this share of that at the least.
const ROOMY: (f32, f32) = (0.55, 1300.0);

/// Valleys wind this often, metres, and about a quarter of this far each way.
const WINDS: (f32, f32) = (520.0, 350.0);
/// How far soil creeps over the brinks of level valley floors, square metres.
const BRINK: f32 = 200.0;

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
    peaks: &mut Vec<Peak>,
    n: usize,
) -> Worn {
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
    if n == 0 {
        *peaks = peaks::place(seed, map, recipe, &f, &away);
    }
    // On a strip of land between waters, hills as high as elsewhere would leave no way past them.
    let room = {
        let mut gaps: Vec<f32> = (0..f.len())
            .filter(|&k| n == 0 && map.holds(grid.at(k)))
            .map(|k| away[k])
            .collect();
        gaps.sort_by(f32::total_cmp);
        let far = gaps.get(gaps.len() * 9 / 10).copied().unwrap_or(ROOMY.1);
        (far / ROOMY.1).clamp(ROOMY.0, 1.0)
    };
    let mut uplift = recipe.uplift(seed, map, peaks, grid, &away);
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
                    let from = if n + 1 == PASSES.len() {
                        wander(map, p, away[k], seed)
                    } else {
                        p
                    };
                    layer.frame.smooth(&layer.heights, from)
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
        // The marks a long step leaves along the grid are gone once a few short ones follow.
        let longest = if round + 2 < pass.rounds {
            creep::LONG
        } else {
            creep::SHORT
        };
        creep::creep(&f, &mut h, &held, &loose, recipe.creep * pass.time, longest);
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
            let by =
                (recipe.peak * 0.55 * room / tops[tops.len() * 98 / 100].max(0.5)).clamp(0.2, 5.0);
            *scale *= by;
            h.iter_mut().chain(&mut uplift).for_each(|v| *v *= by);
        }
    }
    if n + 1 == PASSES.len() {
        // A stream's bed is one cell wide and its banks as steep as they come. Weather softens
        // them, and what that leaves without a way out fills up.
        rain::fall(&f, &mut h, &wet, recipe.drops, mix(seed, 40));
        creep::creep(&f, &mut h, &wet, &loose, recipe.soften, creep::SHORT);
        if recipe.limit < 1.0 {
            creep::slump(&f, &mut h, &wet, recipe.limit);
        }
        shape::spread(&f, &mut h, recipe.limit);
    }
    Worn {
        h,
        flow,
        hold,
        wet,
        dry,
        inflow,
    }
}

/// Where the land at `p`, `away` metres from water, is taken from: a little to the side, so that valleys
/// wind. Between parallel ridges they would run as straight as a ditch. Nothing moves near water or where
/// the grid meets the coarser one.
fn wander(map: &Frame, p: Point, away: f32, seed: u64) -> Point {
    let free = ease(away, 40.0, 400.0) * (1.0 - ease(map.past(p), 60.0, 560.0));
    let by = |n: u64| free * WINDS.1 * (frame::noise(mix(seed, n), p, WINDS.0) - 0.5);
    (p.0 + by(80), p.1 + by(81))
}

fn edge(f: &Frame) -> impl Iterator<Item = usize> + use<> {
    let (c, r) = (f.cols, f.rows);
    (0..c * r).filter(move |k| k % c == 0 || k % c == c - 1 || k / c == 0 || k / c == r - 1)
}
