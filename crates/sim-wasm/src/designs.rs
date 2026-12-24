//! The player's own road designs (ADR 0084): type conversion only.

use sim::Command;
use sim::road::{CUSTOM_CODE, Layout, RoadClass, Strip, StripKind};
use wasm_bindgen::prelude::*;

use crate::Sim;

/// `[half, left, right, n, then left per strip]` in centimetres: from the middle to the edge of the
/// asphalt and to the outer edges of the left and right pavements, and each strip's left edge,
/// right of the middle.
fn lay(out: &mut Vec<i16>, class: RoadClass, strips: &[(Strip, i16)]) {
    out.push(class.section().half_cm());
    out.extend([true, false].map(|back| class.side(back).edge_cm()));
    out.push(strips.len() as i16);
    out.extend(strips.iter().map(|&(_, left)| 10 * left));
}

/// `[main, hidden, n, then kind, packed, width per strip]`.
fn pack(out: &mut Vec<u8>, layout: &Layout, hidden: bool) {
    out.extend([u8::from(layout.main), u8::from(hidden)]);
    out.push(layout.strips.len() as u8);
    for s in &layout.strips {
        out.extend([s.kind as u8, s.packed(), s.width]);
    }
}

/// What changing every road of a class would do; see `sim::world::Refit`.
#[wasm_bindgen(getter_with_clone)]
pub struct RefitPreview {
    pub roads: u32,
    pub cost: f64,
    pub affordable: bool,
    pub reclass: Vec<f32>,
    pub kept: Vec<f32>,
    pub lost: Vec<f32>,
    pub cut_off: Vec<f32>,
    pub undoable: bool,
}

#[wasm_bindgen]
impl Sim {
    /// How many roads are built to this class, whichever way they run.
    pub fn roads_of(&self, class: u32) -> u32 {
        self.world
            .class_of(class)
            .map_or(0, |c| self.world.roads_of(c) as u32)
    }

    /// What giving every road of `class` this layout would do (ADR 0096); undefined for a layout
    /// that is no road.
    pub fn refit_preview(&self, class: u32, main: bool, strips: &[u8]) -> Option<RefitPreview> {
        let from = self.world.class_of(class)?;
        let seen = self
            .world
            .refit_preview(from, &Layout::from_flat(main, strips)?)?;
        Some(RefitPreview {
            roads: seen.roads as u32,
            cost: seen.cost as f64,
            affordable: seen.affordable,
            reclass: seen.reclass,
            kept: seen.kept,
            lost: seen.lost,
            cut_off: seen.cut_off,
            undoable: seen.undoable,
        })
    }

    /// Gives every road of `from` that can take it the class `to`, as one step.
    pub fn refit_roads(&mut self, from: u32, to: u32) -> bool {
        match (self.world.class_of(from), self.world.class_of(to)) {
            (Some(from), Some(to)) => self.apply(Command::RefitRoads { from, to }),
            _ => false,
        }
    }

    /// What the sim makes of a layout of `[kind, packed, width]` per strip, packed as `Strip::packed`:
    /// `[fault, strip, width, room, price, upkeep, notes, pavement]`, where fault 0 = none, strip -1 =
    /// none, room is what fits between the pavements at most, price and upkeep are per metre
    /// (0 with a fault) and notes are `Layout::notes`, then metres of pavement on each side,
    /// the most a road may reach from its middle and how much too far the sidewalk at fault does,
    /// and last the turns cars may make from each strip, `Layout::turns`, without a fault. See `World::design_quote`.
    pub fn design_quote(&self, main: bool, strips: &[u8]) -> Vec<f32> {
        Layout::from_flat(main, strips).map_or_else(Vec::new, |l| self.world.design_quote(&l))
    }

    /// Keeps a design under this name and lists it; the class roads are built to it with, or
    /// undefined if it is no road. A layout the city has already only takes the name.
    pub fn save_design(&mut self, name: &str, main: bool, strips: &[u8]) -> Option<u32> {
        let layout = Layout::from_flat(main, strips)?;
        if self.world.design_number(&layout).is_none() {
            let layout = layout.clone();
            self.apply(Command::DefineRoad { layout });
        }
        let number = self.world.design_number(&layout)?;
        self.world.label_design(number, name, false);
        Some(CUSTOM_CODE + 2 * u32::from(number))
    }

    /// Takes a design off the road board; roads built to it stand.
    pub fn hide_design(&mut self, class: u32) -> bool {
        let number = class.checked_sub(CUSTOM_CODE).map_or(u32::MAX, |c| c / 2);
        let label = self.world.designs().nth(number as usize);
        let Some(name) = label.map(|(_, label)| label.name.clone()) else {
            return false;
        };
        self.world.label_design(number as u16, &name, true)
    }

    /// Every design by number: `[main, hidden, n, then kind, packed, width per strip]`.
    pub fn designs(&self) -> Vec<u8> {
        let mut out = Vec::new();
        for (layout, label) in self.world.designs() {
            pack(&mut out, layout, label.hidden);
        }
        out
    }

    /// How every design lies on the ground, by number, as `lay` packs one.
    pub fn design_sections(&self) -> Vec<i16> {
        let mut out = Vec::new();
        for (number, (layout, _)) in self.world.designs().enumerate() {
            let class = self.world.class_of(CUSTOM_CODE + 2 * number as u32);
            lay(&mut out, class.unwrap_or_default(), &layout.lying());
        }
        out
    }

    /// The same for every preset by code, without strips.
    pub fn preset_sections() -> Vec<i16> {
        let mut out = Vec::new();
        for class in (0..=u8::MAX).map_while(RoadClass::from_u8) {
            lay(&mut out, class, &[]);
        }
        out
    }

    /// See `World::dividers_new`.
    pub fn dividers_new(&self) -> bool {
        self.world.dividers_new()
    }

    pub fn design_names(&self) -> Vec<String> {
        (self.world.designs().map(|(_, label)| label.name.clone())).collect()
    }

    pub fn designs_version(&self) -> u32 {
        self.world.designs_version()
    }

    /// Designs to start from besides the presets, packed as `designs` packs them, and their names.
    pub fn ready_designs() -> Vec<u8> {
        let mut out = Vec::new();
        for (_, layout) in Layout::ready() {
            pack(&mut out, &layout, false);
        }
        out
    }

    pub fn ready_names() -> Vec<String> {
        Layout::ready().map(|(name, _)| name.to_owned()).to_vec()
    }

    /// `[narrowest, usual, widest]` decimetres per kind of strip.
    pub fn strip_widths() -> Vec<u8> {
        StripKind::ALL.iter().flat_map(|k| k.widths()).collect()
    }

    /// The lanes of a preset class packed as `designs` packs them, to start a design from;
    /// empty for one without.
    pub fn preset_design(class: u8) -> Vec<u8> {
        let mut out = Vec::new();
        if let Some(l) = RoadClass::from_u8(class).and_then(Layout::of_preset) {
            pack(&mut out, &l, false);
        }
        out
    }
}
