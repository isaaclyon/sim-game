//! The road designs of a city (ADR 0084): kept in the order they were made, never changed or
//! dropped, so roads, the edit history and command logs can name one by its number.

use serde::{Deserialize, Serialize};

use super::{Command, World};
use crate::check::{Check, ensure};
use crate::era::Era;
use crate::road::design::Fault;
use crate::road::{CUSTOM_CODE, Layout, RoadClass};

/// The most designs a city keeps, so shared links stay small.
pub const MAX_DESIGNS: usize = 200;
const NAME_MAX: usize = 24;

/// How a design is listed. Never hashed: the simulation does not read it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Label {
    pub name: String,
    /// Taken off the road board; roads built to it stand.
    pub hidden: bool,
}

#[derive(Default, Serialize, Deserialize)]
pub(super) struct Designs {
    pub layouts: Vec<Layout>,
    labels: Vec<Label>,
    /// Bumped when a design or label changes, for the page.
    #[serde(skip)]
    pub version: u32,
}

impl Designs {
    fn design(&self, layout: u16) -> Option<RoadClass> {
        let l = self.layouts.get(layout as usize)?;
        Some(RoadClass::Custom(l.design(layout)))
    }

    /// Whether the city has the design `class` names, if it names one.
    pub fn knows(&self, class: RoadClass) -> bool {
        match class {
            RoadClass::Custom(d) => self.design(d.layout) == Some(class),
            _ => true,
        }
    }

    fn check(&self) -> Check {
        ensure(
            self.layouts.len() <= MAX_DESIGNS
                && self.labels.len() == self.layouts.len()
                && self.layouts.iter().all(|l| l.check().is_ok())
                && self
                    .labels
                    .iter()
                    .all(|l| l.name.chars().count() <= NAME_MAX),
            "road designs",
        )
    }
}

impl World {
    /// The class with this number in snapshots and page messages, if a player may ask for it.
    pub fn class_of(&self, code: u32) -> Option<RoadClass> {
        match code.checked_sub(CUSTOM_CODE) {
            None => RoadClass::from_u8(code as u8),
            Some(c) if c.is_multiple_of(2) => self.designs.design(u16::try_from(c / 2).ok()?),
            Some(_) => None,
        }
    }

    /// Every design, by number.
    pub fn designs(&self) -> impl Iterator<Item = (&Layout, &Label)> {
        self.designs.layouts.iter().zip(&self.designs.labels)
    }

    /// Whether this city was saved when dividers were only looks, and has roads where they now
    /// part lanes that go the same way (ADR 0092).
    pub fn dividers_new(&self) -> bool {
        self.dividers_new
    }

    pub(super) fn has_parted_roads(&self) -> bool {
        (self.roads.active_roads())
            .any(|r| [2 * r, 2 * r + 1].iter().any(|&l| self.roads.is_parted(l)))
    }

    pub fn designs_version(&self) -> u32 {
        self.designs.version
    }

    /// The number of the design with this layout.
    pub fn design_number(&self, layout: &Layout) -> Option<u16> {
        let layout = layout.clone().tidied();
        let at = self.designs.layouts.iter().position(|l| *l == layout);
        at.map(|i| i as u16)
    }

    /// What keeps the city from building to `layout`, and at which strip.
    pub fn design_fault(&self, layout: &Layout) -> Option<(Fault, Option<usize>)> {
        if self.era < Era::Town {
            return Some((Fault::Village, None));
        }
        if let Err(fault) = layout.check() {
            return Some(fault);
        }
        let full = self.designs.layouts.len() >= MAX_DESIGNS;
        (full && self.design_number(layout).is_none()).then_some((Fault::Full, None))
    }

    /// `[fault, strip, width, room, price, upkeep, notes, pavement]` for the page: what is wrong and where
    /// (0 and -1 for nothing), metres between the pavements and the most that fit, dollars per
    /// metre to build and per clock hour, `Layout::notes`, metres of pavement on each side, how far a
    /// road may reach and by how much a sidewalk passes that, then `Layout::turns` per strip.
    pub fn design_quote(&self, layout: &Layout) -> Vec<f32> {
        let layout = layout.clone().tidied();
        let fault = self.design_fault(&layout);
        let price = if fault.is_none() {
            layout.price() as f32
        } else {
            0.0
        };
        let notes = if fault.is_none() { layout.notes() } else { 0 };
        let mut out = vec![
            fault.map_or(0.0, |(f, _)| f32::from(f as u8)),
            fault.and_then(|(_, at)| at).map_or(-1.0, |i| i as f32),
            layout.width_m(),
            layout.room_m(),
            price,
            price / 100.0,
            f32::from(notes),
            layout.pavement_m(),
            Layout::reach_m(),
            match fault {
                Some((Fault::WalkTooWide, Some(i))) => layout.beyond_m(i),
                _ => 0.0,
            },
        ];
        if fault.is_none() {
            out.extend(layout.turns().into_iter().map(f32::from));
        }
        out
    }

    pub(super) fn define_road(&mut self, layout: Layout) -> bool {
        if self.design_fault(&layout).is_some() || self.design_number(&layout).is_some() {
            return false;
        }
        self.designs.layouts.push(layout.tidied());
        self.designs.labels.push(Label::default());
        self.designs.version += 1;
        true
    }

    /// Names design `number` and lists it, or takes it off the board. Like the town's name it is
    /// no `Command`, and nothing the simulation reads. False when there is no such design.
    pub fn label_design(&mut self, number: u16, name: &str, hidden: bool) -> bool {
        let Some(label) = self.designs.labels.get_mut(number as usize) else {
            return false;
        };
        *label = Label {
            name: super::name::tidy(name, NAME_MAX),
            hidden,
        };
        self.designs.version += 1;
        true
    }

    /// `cmd` with its road class looked up: a command log only holds a design's number.
    pub(super) fn with_known_class(&self, mut cmd: Command) -> Command {
        if let Command::BuildRoad { class, .. }
        | Command::BuildCurve { class, .. }
        | Command::BuildGrid { class, .. }
        | Command::SetRoadClass { class, .. } = &mut cmd
        {
            class.resolve(&self.designs.layouts);
        }
        cmd
    }

    /// Checks loaded designs and tells the roads and the edit history what theirs mean.
    pub(super) fn resolve_designs(&mut self) -> Check {
        self.designs.check()?;
        let layouts = &self.designs.layouts;
        ensure(
            self.roads.resolve_designs(layouts) && self.history.resolve_designs(layouts),
            "roads of unknown design",
        )
    }

    /// Mixes the designs and the roads built to them into a state hash. A city without any
    /// hashes as it did before there were designs.
    pub(super) fn hash_designs(&self, mix: &mut impl FnMut(u64)) {
        if self.designs.layouts.is_empty() {
            return;
        }
        for layout in &self.designs.layouts {
            mix(u64::from(layout.main) | (layout.strips.len() as u64) << 1);
            for s in &layout.strips {
                mix(s.kind as u64 | u64::from(s.back) << 8 | u64::from(s.width) << 16);
            }
        }
        for road in self.roads.active_roads() {
            mix(u64::from(self.roads.road_class(road).code()));
        }
    }
}
