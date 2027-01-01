//! Growth areas (ADR 0119): type conversion only.

use sim::Command;
use sim::quarter::QuarterKind;
use sim::world::Answer;
use wasm_bindgen::prelude::*;

use crate::Sim;
use crate::quarter::points;

#[wasm_bindgen]
impl Sim {
    /// Marks the land inside `outline` as a growth area; see `Command::GrowArea`.
    pub fn grow_area(&mut self, kind: u8, outline: &[f32], seed: u32) -> bool {
        QuarterKind::from_u8(kind).is_some_and(|kind| {
            let outline = points(outline);
            self.apply(Command::GrowArea {
                kind,
                outline,
                seed,
            })
        })
    }

    /// `answer` as `Answer`; false if `phase` is no longer what the area asks for.
    pub fn answer_area(&mut self, area: u32, phase: u32, answer: u8) -> bool {
        Answer::from_u8(answer).is_some_and(|answer| {
            self.apply(Command::AnswerArea {
                area,
                phase,
                answer,
            })
        })
    }

    /// Per area `[id, kind, phase, wait, done, blocks, asks, o, r]`, if `asks` is 1 then `[reason, wanted,
    /// lots, cost, affordable, length, strain, x, y, s, z]`, then `o` floats of outline, `r` of streets
    /// to come, `s` of streets asked for and `z` of zones; see `sim::world::AreaView`.
    pub fn growth_areas(&self) -> Vec<f32> {
        let mut out = Vec::new();
        for a in self.world.growth_areas() {
            out.extend([
                a.id as f32,
                f32::from(a.kind),
                a.phase as f32,
                f32::from(a.wait as u8),
                a.done as f32,
                a.blocks as f32,
                f32::from(u8::from(a.proposal.is_some())),
                2.0 * a.outline.len() as f32,
                a.roads.len() as f32,
            ]);
            if let Some(p) = &a.proposal {
                out.extend([
                    f32::from(p.reason as u8),
                    p.wanted as f32,
                    p.lots as f32,
                    p.cost as f32,
                    f32::from(u8::from(p.affordable)),
                    p.length,
                    f32::from(p.strain),
                    p.at.0,
                    p.at.1,
                    p.roads.len() as f32,
                    p.zones.len() as f32,
                ]);
            }
            out.extend(a.outline.iter().flat_map(|&(x, y)| [x, y]));
            out.extend(&a.roads);
            if let Some(p) = &a.proposal {
                out.extend(&p.roads);
                out.extend(&p.zones);
            }
        }
        out
    }
}
