//! Laying out a quarter (ADR 0108): type conversion only, like the rest of this crate.

use sim::Command;
use sim::quarter::QuarterKind;
use wasm_bindgen::prelude::*;

use crate::Sim;

pub(crate) fn points(outline: &[f32]) -> Vec<(f32, f32)> {
    outline
        .as_chunks::<2>()
        .0
        .iter()
        .map(|p| (p[0], p[1]))
        .collect()
}

#[wasm_bindgen]
impl Sim {
    /// Lays out the land inside `outline`, `[x, y]` per corner; see `Command::LayOut`.
    pub fn lay_out(&mut self, kind: u8, outline: &[f32], seed: u32) -> bool {
        QuarterKind::from_u8(kind).is_some_and(|kind| {
            let outline = points(outline);
            self.apply(Command::LayOut {
                kind,
                outline,
                seed,
            })
        })
    }

    /// What `lay_out` would do, changing nothing: `[refusal, cost, affordable, length, r, z, g, growth]`, then
    /// `r` floats of roads, `z` of zones and `g` of ground; see `sim::QuarterDraft`. Refusal 0 = none,
    /// and so is `growth`, why it cannot be a growth area.
    pub fn quarter_draft(&self, kind: u8, outline: &[f32], seed: u32) -> Vec<f32> {
        let Some(kind) = QuarterKind::from_u8(kind) else {
            return vec![1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0];
        };
        let d = self.world.quarter_draft(kind, &points(outline), seed);
        let mut out = vec![
            d.refusal.map_or(0.0, |r| f32::from(r as u8)),
            d.cost as f32,
            f32::from(u8::from(d.affordable)),
            d.length,
            d.roads.len() as f32,
            d.zones.len() as f32,
            2.0 * d.ground.len() as f32,
            d.growth.map_or(0.0, |r| f32::from(r as u8)),
        ];
        out.extend(&d.roads);
        out.extend(&d.zones);
        out.extend(d.ground.iter().flat_map(|&(z, a)| [f32::from(z), a]));
        out
    }
}
