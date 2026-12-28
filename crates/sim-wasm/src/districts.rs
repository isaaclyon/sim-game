//! Thin wasm-bindgen bridge for districts (ADR 0099).
use crate::Sim;
use sim::Command;
use sim::world::DistrictPolicy;
use wasm_bindgen::prelude::*;

fn points(path: &[f32]) -> Vec<(f32, f32)> {
    path.chunks_exact(2).map(|p| (p[0], p[1])).collect()
}

#[wasm_bindgen]
impl Sim {
    /// Adds the blocks along `path`, `[x, y]` per point, to a district or takes them out.
    pub fn draw_district(&mut self, path: &[f32], erase: bool) -> bool {
        let path = points(path);
        self.apply(Command::DrawDistrict { erase, path })
    }

    /// What `draw_district` would do: `[refusal, district or 0, 1 if it is new]`, then
    /// `[n, x0, y0, …]` per block. Changes nothing.
    pub fn district_preview(&mut self, path: &[f32], erase: bool) -> Vec<f32> {
        let plan = self.world.plan_district(&points(path), erase);
        let mut out = vec![
            f32::from(plan.refusal as u8),
            f32::from(plan.id),
            f32::from(u8::from(plan.new)),
        ];
        for ring in &plan.outlines {
            out.push(ring.len() as f32);
            out.extend(ring.iter().flat_map(|p| [p.0, p.1]));
        }
        out
    }

    /// `enact` for one district, numbered as it was at `version`: a number is used again once its
    /// district is gone.
    pub fn enact_in(
        &mut self,
        district: u8,
        policy: u8,
        level: u8,
        until: u32,
        version: u32,
    ) -> bool {
        self.world.term_ends_day() == until
            && self.world.districts_version() == version
            && DistrictPolicy::from_u8(policy).is_some_and(|policy| {
                self.apply(Command::EnactIn {
                    district,
                    policy,
                    level,
                })
            })
    }

    pub fn districts_version(&self) -> u32 {
        self.world.districts_version()
    }

    /// District per zone cell, 0 = none; empty while there is none.
    pub fn district_cells(&self) -> Vec<u8> {
        self.world.district_cells().to_vec()
    }

    /// `[ax, ay, bx, by, calm]` per segment of the streets inside districts, main roads left out.
    pub fn district_streets(&self) -> Vec<f32> {
        let mut out = Vec::new();
        self.world.write_district_streets(&mut out);
        out
    }

    /// `[number, x, y, calm, day calm streets are free again or 0, streets, residents, cars on them
    /// now, of those only passing through]` per district.
    pub fn districts(&self) -> Vec<f32> {
        let all = self.world.districts();
        (all.iter())
            .flat_map(|d| {
                [
                    f32::from(d.id),
                    d.at.0,
                    d.at.1,
                    f32::from(u8::from(d.calm)),
                    d.held_until.unwrap_or(0) as f32,
                    d.streets as f32,
                    d.residents as f32,
                    d.cars as f32,
                    d.passing as f32,
                ]
            })
            .collect()
    }

    pub fn district_name(&self, district: u8) -> String {
        self.world.district_name(district).to_owned()
    }
}
