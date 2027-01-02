//! Areas left to go on by themselves (ADR 0121). A steady one builds what it would ask for, as long as the
//! town has the services and the money to spare; otherwise it asks, as any other.

use serde::{Deserialize, Serialize};

use super::{Answer, Area, World};
use crate::check::{Check, ensure};
use crate::clock::clock_at;
use crate::geometry::{Point, Shape, dist};
use crate::poly;
use crate::road::RoadClass;
use crate::world::Command;

/// Dollars steady areas leave the town, until the player says otherwise.
pub const RESERVE: i64 = 20_000;
/// The most a player may ask them to leave.
const MOST_RESERVE: i64 = 1_000_000_000;

/// What an area built by itself in one day.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Built {
    pub blocks: u32,
    pub cost: i64,
}

#[derive(Serialize, Deserialize)]
struct Steady {
    area: u32,
    /// The day `built` starts with.
    day: u32,
    /// That day, and the one before.
    built: [Built; 2],
}

impl Steady {
    /// What it built on `day` and the day before.
    fn on(&self, day: u32) -> [Built; 2] {
        match day.saturating_sub(self.day) {
            0 => self.built,
            1 => [Built::default(), self.built[0]],
            _ => Default::default(),
        }
    }
}

/// Saved after the trains. Areas that are not in it ask about everything.
#[derive(Serialize, Deserialize)]
pub(in crate::world) struct Autopilot {
    reserve: i64,
    areas: Vec<Steady>,
    /// Set while developers build unasked: no step of the player's, so the history stays as it is.
    #[serde(skip)]
    pub(in crate::world) building: bool,
}

impl Default for Autopilot {
    fn default() -> Self {
        Self {
            reserve: RESERVE,
            areas: Vec::new(),
            building: false,
        }
    }
}

impl Autopilot {
    fn of(&self, area: u32) -> Option<&Steady> {
        self.areas.iter().find(|s| s.area == area)
    }

    pub(super) fn is_steady(&self, area: u32) -> bool {
        self.of(area).is_some()
    }

    pub(super) fn stop(&mut self, area: u32) {
        self.areas.retain(|s| s.area != area);
    }

    /// Forgets areas that are finished or given up.
    pub(super) fn keep(&mut self, known: impl Fn(u32) -> bool) {
        self.areas.retain(|s| known(s.area));
    }

    pub(super) fn check(&self, known: impl Fn(u32) -> bool) -> Check {
        ensure(
            (0..=MOST_RESERVE).contains(&self.reserve)
                && self.areas.windows(2).all(|w| w[0].area < w[1].area)
                && self.areas.iter().all(|s| known(s.area))
                && (self.areas.iter().flat_map(|s| s.built)).all(|b| b.cost >= 0),
            "steady growth areas",
        )
    }

    /// Nothing while every area asks, as before areas could do without.
    pub(super) fn hash_into(&self, mix: &mut impl FnMut(u64)) {
        if self.reserve != RESERVE {
            mix(self.reserve as u64);
        }
        for s in &self.areas {
            mix(u64::from(s.area) << 32 | u64::from(s.day));
            for b in s.built {
                mix(u64::from(b.blocks));
                mix(b.cost as u64);
            }
        }
    }
}

impl World {
    fn today(&self) -> u32 {
        clock_at(self.totals.tick, self.cfg.dt).day
    }

    /// `Command::LetGrow`: an area goes on by itself, or asks again.
    pub(in crate::world) fn let_grow(&mut self, id: u32, steady: bool) -> bool {
        let Some(area) = self.growth.areas.iter_mut().find(|a| a.id == id) else {
            return false;
        };
        let pilot = &mut self.growth.autopilot;
        if pilot.is_steady(id) == steady {
            return false;
        }
        if !steady {
            pilot.stop(id);
            return true;
        }
        if area.proposal.is_some() {
            // It is not made to wait for what is already on the table.
            area.next = self.totals.tick;
        }
        let day = self.today();
        let pilot = &mut self.growth.autopilot;
        let at = pilot.areas.partition_point(|s| s.area < id);
        let built = Default::default();
        pilot.areas.insert(
            at,
            Steady {
                area: id,
                day,
                built,
            },
        );
        true
    }

    /// `Command::KeepReserve`: what steady areas leave the town.
    pub(in crate::world) fn keep_reserve(&mut self, dollars: i64) -> bool {
        let reserve = &mut self.growth.autopilot.reserve;
        if !(0..=MOST_RESERVE).contains(&dollars) || *reserve == dollars {
            return false;
        }
        *reserve = dollars;
        true
    }

    pub fn growth_reserve(&self) -> i64 {
        self.growth.autopilot.reserve
    }

    /// What a steady area built by itself today and yesterday; `None` for one that asks.
    pub(super) fn built_lately(&self, id: u32) -> Option<[Built; 2]> {
        Some(self.growth.autopilot.of(id)?.on(self.today()))
    }

    /// Whether paying `cost` leaves the town its reserve. What costs nothing always does.
    pub(super) fn leaves_reserve(&self, cost: i64) -> bool {
        cost <= 0 || self.treasury.balance - cost >= self.growth_reserve()
    }

    /// Steady areas among `looked`, which were just looked at, build what they would ask for if nothing
    /// speaks against it. One after the other: each counts on what those before it left.
    pub(super) fn grow_by_themselves(&mut self, looked: &[u32]) {
        for &id in looked {
            if !self.growth.autopilot.is_steady(id) {
                continue;
            }
            let Some(area) = self.growth.areas.iter().find(|a| a.id == id) else {
                continue;
            };
            let Some(p) = &area.proposal else {
                continue;
            };
            if !self.leaves_reserve(p.cost) || self.strain(area, p) != 0 {
                continue;
            }
            let (phase, cost, blocks) = (area.phase, p.cost, p.faces.len() as u32);
            self.growth.autopilot.building = true;
            let done = self.apply(Command::AnswerArea {
                area: id,
                phase,
                answer: Answer::Yes,
            });
            self.growth.autopilot.building = false;
            if done {
                self.note_built(id, Built { blocks, cost });
            }
        }
    }

    fn note_built(&mut self, id: u32, new: Built) {
        let day = self.today();
        let areas = &mut self.growth.autopilot.areas;
        // A finished area is gone already.
        if let Some(s) = areas.iter_mut().find(|s| s.area == id) {
            s.built = s.on(day);
            s.day = day;
            s.built[0].blocks += new.blocks;
            s.built[0].cost += new.cost;
        }
    }

    /// The middle of each street in a steady area, and the area.
    pub(in crate::world) fn streets_in_steady_areas(&self) -> Vec<(u32, Point)> {
        let steady = |a: &&Area| self.growth.autopilot.is_steady(a.id);
        let mut out = Vec::new();
        for a in self.growth.areas.iter().filter(steady) {
            let middles = (self.roads.active_roads()).map(|r| self.roads.shape(r).point(0.5));
            let inside = middles.filter(|&p| poly::contains(&a.outline, p));
            out.extend(inside.map(|p| (a.id, p)));
        }
        out
    }

    /// The player took streets away: areas they stood in ask again, rather than put them back unasked.
    pub(in crate::world) fn ask_where_streets_went(&mut self, stood: &[(u32, Point)]) {
        for &(area, p) in stood {
            let on = |r| {
                let s = self.roads.shape(r);
                dist(s.point(s.nearest(p)), p) < 1.0
            };
            if !self.roads.active_roads().any(on) {
                self.growth.autopilot.stop(area);
            }
        }
    }

    /// Keeps the history to steps that undo and redo can still take once developers have built `streets`
    /// unasked.
    pub(super) fn built_unasked(&mut self, streets: &[(Shape, RoadClass)]) {
        if self.growth.autopilot.building {
            self.history.forget_under(streets);
        }
    }
}
