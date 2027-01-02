//! Growth areas (ADR 0119): land the player marked for one kind of neighborhood. It keeps the plan of a
//! quarter (ADR 0108) that is not built yet, and developers ask to build it a block at a time, when the
//! town wants what would stand there. The plan is made again when what it goes round changes.

mod phase;
mod plan;
mod steady;
#[cfg(test)]
mod steady_tests;
mod strain;
#[cfg(test)]
mod tests;
mod view;

use serde::{Deserialize, Serialize};

use self::phase::Proposal;
use self::plan::{Face, Street};
use self::steady::Autopilot;
use super::World;
use crate::block::{Rect, intersects, shape_rect, union};
use crate::check::{Check, ensure};
use crate::clock::CLOCK_SECONDS_PER_SIM_SECOND;
use crate::geometry::Point;
use crate::poly;
use crate::quarter::{QuarterKind, QuarterRefusal};
use crate::rng::mix;
pub use steady::Built;
pub use strain::Strain;
pub use view::AreaView;

/// Areas at once.
const MOST: usize = 8;
/// Clock minutes between looks at an area, from a yes to the next proposal, and after a "not now".
const LOOK_MIN: u64 = 15;
const AFTER_YES_MIN: u64 = 60;
const AFTER_NO_MIN: u64 = 12 * 60;
/// Roads this near the outline change what fits in it, metres.
const NEAR_M: f32 = 60.0;

/// What the player says to a proposal, or to the area as a whole.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Answer {
    Yes = 0,
    /// Not now: developers ask again in half a day.
    Later = 1,
    /// Gives up the area. What is built stays.
    Drop = 2,
}

impl Answer {
    pub fn from_u8(v: u8) -> Option<Self> {
        [Self::Yes, Self::Later, Self::Drop]
            .get(v as usize)
            .copied()
    }
}

/// Why an area has no proposal.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum Wait {
    /// Not looked at yet, or there is one.
    #[default]
    None = 0,
    /// Nobody wants what would stand there now.
    Demand = 1,
    /// Lots of the area are still empty.
    Lots = 2,
    /// It was turned down, or the last one has only just started.
    Pause = 3,
}

#[derive(Serialize, Deserialize)]
struct Area {
    id: u32,
    /// `QuarterKind` code.
    kind: u8,
    seed: u32,
    outline: Vec<Point>,
    /// The plan, built and not.
    streets: Vec<Street>,
    faces: Vec<Face>,
    /// How many proposals it has had, so that an answer is to the one on screen.
    phase: u32,
    proposal: Option<Proposal>,
    wait: Wait,
    /// Tick of the next look.
    next: u64,
    /// Of the roads, pieces and era the plan goes round.
    around: u64,
}

impl Area {
    fn rect(&self) -> Rect {
        let mut r = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for &(x, y) in &self.outline {
            r = union(r, [x, y, x, y]);
        }
        [r[0] - NEAR_M, r[1] - NEAR_M, r[2] + NEAR_M, r[3] + NEAR_M]
    }

    fn finished(&self) -> bool {
        self.streets.iter().all(|s| s.built) && self.faces.iter().all(|f| f.zoned)
    }
}

/// Saved after the railway.
#[derive(Default, Serialize, Deserialize)]
pub(super) struct Growth {
    areas: Vec<Area>,
    next_id: u32,
    /// Saved on its own.
    #[serde(skip)]
    pub(super) autopilot: Autopilot,
}

impl Growth {
    pub(super) fn check(&self, cells: usize) -> Check {
        let sound = |a: &Area| {
            let (streets, faces) = (a.streets.len(), a.faces.len());
            let index = |of: &[u16], n: usize| of.iter().all(|&i| usize::from(i) < n);
            a.id < self.next_id
                && QuarterKind::from_u8(a.kind).is_some()
                && a.outline.iter().all(|p| p.0.is_finite() && p.1.is_finite())
                && a.streets.iter().all(|s| s.road.shape().valid())
                && (a.faces.iter()).all(|f| {
                    index(&f.streets, streets)
                        && f.zones
                            .iter()
                            .all(|(_, of)| of.iter().all(|&c| (c as usize) < cells))
                })
                && (a.proposal.iter()).all(|p| index(&p.streets, streets) && index(&p.faces, faces))
        };
        ensure(
            self.areas.len() <= MOST
                && self.areas.windows(2).all(|w| w[0].id < w[1].id)
                && self.areas.iter().all(sound),
            "growth areas",
        )?;
        self.autopilot
            .check(|id| self.areas.iter().any(|a| a.id == id))
    }

    /// A town that never had one hashes as it did before there were any.
    pub(super) fn hash_into(&self, mix: &mut impl FnMut(u64)) {
        if self.next_id == 0 {
            return;
        }
        mix(u64::from(self.next_id));
        for a in &self.areas {
            mix(u64::from(a.id) << 32 | u64::from(a.phase));
            mix(u64::from(a.seed) << 16 | u64::from(a.kind) << 8 | a.wait as u64);
            mix(a.next);
            mix(a.around);
            mix(a.streets.iter().filter(|s| s.built).count() as u64);
            mix(a.faces.iter().filter(|f| f.zoned).count() as u64);
            mix(a.proposal.as_ref().map_or(u64::MAX, |p| p.cost as u64));
        }
        self.autopilot.hash_into(mix);
    }
}

impl World {
    fn minutes_to_ticks(&self, minutes: u64) -> u64 {
        self.secs_to_ticks((minutes * 60 / CLOCK_SECONDS_PER_SIM_SECOND) as f32)
    }

    /// `Command::GrowArea`: marks the land and has its streets planned. Costs nothing.
    pub(super) fn grow_area(&mut self, kind: QuarterKind, outline: &[Point], seed: u32) -> bool {
        self.refresh_blocks();
        if self.growth.areas.len() >= MOST || self.meets_an_area(outline) {
            return false;
        }
        let Ok((streets, faces)) = self.plan_area(kind, outline, seed) else {
            return false;
        };
        let mut area = Area {
            id: self.growth.next_id,
            kind: kind as u8,
            seed,
            outline: outline.to_vec(),
            streets,
            faces,
            phase: 0,
            proposal: None,
            wait: Wait::None,
            next: 0,
            around: 0,
        };
        area.around = self.around(area.rect());
        self.growth.next_id += 1;
        self.look_at(&mut area);
        self.growth.areas.push(area);
        true
    }

    /// `Command::AnswerArea`. Refused if `phase` is no longer the one proposed.
    pub(super) fn answer_area(&mut self, id: u32, phase: u32, answer: Answer) -> bool {
        let Some(i) = self.growth.areas.iter().position(|a| a.id == id) else {
            return false;
        };
        if answer == Answer::Drop {
            self.growth.areas.remove(i);
            self.growth.autopilot.stop(id);
            return true;
        }
        let mut area = self.growth.areas.remove(i);
        let asked = area.phase == phase && area.proposal.is_some();
        let done = asked
            && match answer {
                Answer::Yes => self.build_phase(&mut area),
                _ => true,
            };
        if done {
            area.proposal = None;
            area.phase += 1;
            area.wait = Wait::Pause;
            let pause = if answer == Answer::Yes {
                AFTER_YES_MIN
            } else {
                AFTER_NO_MIN
            };
            area.next = self.totals.tick + self.minutes_to_ticks(pause);
            area.around = self.around(area.rect());
        }
        if area.finished() {
            self.growth.autopilot.stop(id);
        } else {
            self.growth.areas.insert(i, area);
        }
        done
    }

    fn meets_an_area(&self, outline: &[Point]) -> bool {
        let ring = poly::ring(outline.iter().copied());
        self.growth.areas.iter().any(|a| {
            let other = poly::ring(a.outline.iter().copied());
            !poly::intersect(std::slice::from_ref(&ring), &[other]).is_empty()
        })
    }

    /// Why an outline a quarter fits in cannot be a growth area.
    pub(super) fn growth_refusal(
        &self,
        kind: QuarterKind,
        outline: &[Point],
        seed: u32,
    ) -> Option<QuarterRefusal> {
        if self.meets_an_area(outline) || self.growth.areas.len() >= MOST {
            return Some(QuarterRefusal::Taken);
        }
        self.plan_area(kind, outline, seed).err()
    }

    /// Changes with the roads and placed pieces in `rect`, and with the era.
    fn around(&self, rect: Rect) -> u64 {
        let mut h = self.era as u64;
        let mut point =
            |p: Point| h = mix(h, u64::from(p.0.to_bits()) << 32 | u64::from(p.1.to_bits()));
        for r in self.roads.active_roads() {
            let s = self.roads.shape(r);
            if intersects(shape_rect(s), rect) {
                point(s.a);
                point(s.b);
                s.control.into_iter().for_each(&mut point);
                point((f32::from(self.roads.road_class(r).code() as u16), 0.0));
            }
        }
        let sites = self.sites();
        (sites.centres())
            .filter(|&(x, y)| intersects([x, y, x, y], rect))
            .for_each(point);
        h
    }

    /// After a command: plans again what is left of areas whose surroundings it changed.
    pub(super) fn replan_areas(&mut self) {
        if self.growth.areas.is_empty() {
            return;
        }
        let mut areas = std::mem::take(&mut self.growth.areas);
        areas.retain_mut(|area| {
            if self.around(area.rect()) != area.around {
                self.refresh_blocks();
                self.replan(area);
            }
            !area.finished()
        });
        self.set_areas(areas);
    }

    fn set_areas(&mut self, areas: Vec<Area>) {
        self.growth
            .autopilot
            .keep(|id| areas.iter().any(|a| a.id == id));
        self.growth.areas = areas;
    }

    fn replan(&mut self, area: &mut Area) {
        let kind = QuarterKind::from_u8(area.kind).expect("checked on load");
        area.around = self.around(area.rect());
        let waited = area.wait == Wait::Pause && area.proposal.is_none();
        (area.streets, area.faces) =
            (self.plan_area(kind, &area.outline, area.seed)).unwrap_or_default();
        area.phase += 1;
        area.proposal = None;
        if !waited {
            self.look_at(area);
        }
    }

    pub(super) fn tick_growth(&mut self) {
        let now = self.totals.tick;
        if self.growth.areas.iter().all(|a| now < a.next) {
            return;
        }
        self.refresh_blocks();
        let mut areas = std::mem::take(&mut self.growth.areas);
        let mut looked = Vec::new();
        areas.retain_mut(|area| {
            if now >= area.next {
                looked.push(area.id);
                if self.around(area.rect()) == area.around {
                    self.look_at(area);
                } else {
                    area.wait = Wait::None;
                    self.replan(area);
                }
            }
            !area.finished()
        });
        self.set_areas(areas);
        self.grow_by_themselves(&looked);
    }

    /// Keeps the proposal if it can still be built, or looks for the next.
    fn look_at(&self, area: &mut Area) {
        area.next = self.totals.tick + self.minutes_to_ticks(LOOK_MIN);
        // What a steady area could not build is not built once nobody wants it any more.
        if self.growth.autopilot.is_steady(area.id)
            && let Some(p) = &area.proposal
            && p.reason != phase::Reason::Streets
            && self.wanted(p.reason) == 0
        {
            area.proposal = None;
            area.phase += 1;
        }
        if let Some(p) = &area.proposal
            && let Some((_, cost)) = self.fit_phase(area, &p.streets)
        {
            if let Some(p) = area.proposal.as_mut().filter(|p| p.cost != cost) {
                p.cost = cost;
                area.phase += 1;
            }
            return;
        }
        if area.proposal.take().is_some() {
            area.phase += 1;
        }
        if self.has_empty_lots(area) {
            area.wait = Wait::Lots;
            return;
        }
        match self.next_phase(area, |reason| self.wanted(reason)) {
            Ok(p) => (area.proposal, area.wait) = (Some(p), Wait::None),
            Err(Some(wait)) => area.wait = wait,
            // Nothing of it can be built any more.
            Err(None) => {
                area.streets.clear();
                area.faces.clear();
            }
        }
    }
}
