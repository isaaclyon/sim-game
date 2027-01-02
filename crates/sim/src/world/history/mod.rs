//! Edit history (ADR 0051): undo and redo for roads, power plants and lines, pumps, towers,
//! fire stations, schools and zoning. A step records what an edit removed (`before`) and added (`after`) as shapes
//! and footprints, never IDs; undo and redo replay them as new edits with new IDs.

mod apply;
mod capture;
mod forget;
mod pieces;
mod roads;
mod view;
mod zones;

use serde::{Deserialize, Serialize};

use super::{Command, GarageKind, ParkKind, SchoolKind, World};
use crate::check::{Check, ensure};
use crate::geometry::{Point, Shape};
use crate::power::PlantKind;
use crate::road::RoadClass;
use crate::water::WaterKind;
use crate::zone::{Zone, ZoneGrid};

pub(super) use capture::Capture;
pub use view::HistoryView;

/// At most this many steps, undo and redo together; the oldest steps go first.
pub const MAX_STEPS: usize = 100;
/// At most this many records across all steps; the oldest steps go first.
pub const MAX_RECORDS: usize = 10_000;

/// A road as it stood: its ends, a curve's control point and its class.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RoadRecord {
    pub a: Point,
    pub b: Point,
    pub control: Option<Point>,
    pub class: RoadClass,
}

impl RoadRecord {
    pub(crate) fn shape(self) -> Shape {
        Shape {
            a: self.a,
            b: self.b,
            control: self.control,
        }
    }

    /// Same position, whatever the class: a class change, applied in place.
    fn same_place(self, other: Self) -> bool {
        self.a == other.a && self.b == other.b && self.control == other.control
    }
}

/// One placeable as it stood. Plants, pumps, towers, stations and schools keep their placed footprint
/// (centre and the unit direction their front faces), lines their snapped ends.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Record {
    Road(RoadRecord),
    Plant {
        kind: PlantKind,
        centre: Point,
        front: Point,
    },
    Line {
        a: Point,
        b: Point,
    },
    Water {
        kind: WaterKind,
        centre: Point,
        front: Point,
    },
    Station {
        centre: Point,
        front: Point,
    },
    School {
        kind: SchoolKind,
        centre: Point,
        front: Point,
    },
    /// A bus stop (ADR 0069): its line and place in it, its point on the road and the direction
    /// it faces.
    Stop {
        line: u32,
        index: u32,
        on: Point,
        front: Point,
    },
    Via {
        line: u32,
        index: u32,
        on: Point,
    },
    /// Same shape as Stop, but restores a loop even after reusing a vacant line slot.
    LoopStop {
        line: u32,
        index: u32,
        on: Point,
        front: Point,
    },
    Park {
        kind: ParkKind,
        centre: Point,
        front: Point,
    },
    /// A rectangle of zone cells with one zone (ADR 0083), by its first cell in the grid.
    Zone {
        cell: u32,
        cols: u32,
        rows: u32,
        zone: Zone,
    },
    Crosswalk(Point),
    /// A stop on a platform inside the road (ADR 0094).
    Platform {
        line: u32,
        index: u32,
        on: Point,
        front: Point,
        looping: bool,
    },
    Garage {
        kind: GarageKind,
        centre: Point,
        front: Point,
    },
    /// A station on the railway (ADR 0120), by its building.
    RailStation {
        centre: Point,
        front: Point,
    },
}

impl Record {
    fn points(&self) -> Vec<Point> {
        match *self {
            Self::Road(r) => [r.a, r.b].into_iter().chain(r.control).collect(),
            Self::Line { a, b } => vec![a, b],
            Self::Zone { .. } => Vec::new(),
            Self::Crosswalk(on) | Self::Via { on, .. } => vec![on],
            Self::LoopStop { on, front, .. }
            | Self::Platform { on, front, .. }
            | Self::Stop { on, front, .. } => vec![on, front],
            Self::Plant { centre, front, .. }
            | Self::Water { centre, front, .. }
            | Self::Park { centre, front, .. }
            | Self::Garage { centre, front, .. }
            | Self::School { centre, front, .. }
            | Self::RailStation { centre, front }
            | Self::Station { centre, front } => vec![centre, front],
        }
    }
}

/// What a step did, for the buttons' labels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum StepKind {
    Road,
    Curve,
    Grid,
    Class,
    Bulldoze,
    Plant(PlantKind),
    Line,
    Water(WaterKind),
    Station,
    School(SchoolKind),
    Stop,
    Via,
    Park(ParkKind),
    Zone,
    Unzone,
    Crosswalk,
    Garage(GarageKind),
    Quarter,
    RailStation,
}

impl StepKind {
    /// Whether it changes zoned ground: by zoning, or by placing something that unzones it.
    fn zones(self) -> bool {
        matches!(
            self,
            Self::Zone
                | Self::Unzone
                | Self::Plant(_)
                | Self::Water(_)
                | Self::Station
                | Self::School(_)
                | Self::Park(_)
                | Self::Garage(_)
                | Self::Quarter
                | Self::RailStation
        )
    }

    /// The kind of step a command makes, or None for commands outside the history.
    fn of(cmd: &Command) -> Option<Self> {
        Some(match *cmd {
            Command::BuildRoad { .. } => Self::Road,
            Command::BuildCurve { .. } => Self::Curve,
            Command::BuildGrid { .. } => Self::Grid,
            Command::LayOut { .. }
            | Command::AnswerArea {
                answer: super::Answer::Yes,
                ..
            } => Self::Quarter,
            Command::SetRoadClass { .. } | Command::RefitRoads { .. } => Self::Class,
            Command::DeleteRoad { .. } => Self::Bulldoze,
            Command::PlacePlant { kind, .. } => Self::Plant(kind),
            Command::BuildLine { .. } => Self::Line,
            Command::PlaceWater { kind, .. } => Self::Water(kind),
            Command::PlacePark { kind, .. } => Self::Park(kind),
            Command::PlaceGarage { kind, .. } => Self::Garage(kind),
            Command::PlaceRailStation { .. } => Self::RailStation,
            Command::PlaceStation { .. } => Self::Station,
            Command::PlaceSchool { kind, .. } => Self::School(kind),
            Command::StartLoop { .. } | Command::PlaceStop { .. } => Self::Stop,
            Command::PlaceCrosswalk { .. } => Self::Crosswalk,
            Command::PlaceVia { .. } => Self::Via,
            Command::ZoneSweep {
                zone: Zone::None, ..
            } => Self::Unzone,
            Command::ZoneSweep { .. } => Self::Zone,
            _ => return None,
        })
    }
}

/// One undoable edit. Undo removes `after` and restores `before`, refunding `cost`; redo
/// removes `before` and restores `after`, charging it again.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Step {
    pub kind: StepKind,
    pub before: Vec<Record>,
    pub after: Vec<Record>,
    /// Whole dollars the edit took from the balance.
    pub cost: i64,
}

/// The undo and redo lists, newest last, saved with the city.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct History {
    undo: Vec<Step>,
    redo: Vec<Step>,
    /// Whether the newest undo step is a continuous curve chain that later pieces join.
    chain_open: bool,
}

impl History {
    /// Looks up the design of every recorded road after a load; false if one names none.
    pub(super) fn resolve_designs(&mut self, layouts: &[crate::road::Layout]) -> bool {
        let steps = self.undo.iter_mut().chain(&mut self.redo);
        let mut records = steps.flat_map(|s| s.before.iter_mut().chain(&mut s.after));
        records.all(|r| match r {
            Record::Road(road) => road.class.resolve(layouts),
            _ => true,
        })
    }

    /// Steps from before land opened up to any size bring that back instead (ADR 0109, 0110).
    pub(super) fn open_up_land(&mut self) {
        let steps = self.undo.iter_mut().chain(&mut self.redo);
        for r in steps.flat_map(|s| s.before.iter_mut().chain(&mut s.after)) {
            if let Record::Zone { zone, .. } = r {
                *zone = zone.opened_up();
            }
        }
    }

    /// The step `Undo` would take back.
    pub fn undo_step(&self) -> Option<&Step> {
        self.undo.last()
    }

    /// The step `Redo` would make again.
    pub fn redo_step(&self) -> Option<&Step> {
        self.redo.last()
    }

    /// Makes the newest undo step one from before its edit cost money.
    #[cfg(test)]
    pub(in crate::world) fn newest_was_free(&mut self) {
        self.undo.last_mut().unwrap().cost = 0;
    }

    pub fn len(&self) -> (usize, usize) {
        (self.undo.len(), self.redo.len())
    }

    /// Drops steps past the caps, oldest first: undo steps, then the farthest redo steps. The
    /// newest step (the redo step undo just made when `newest_redo`, else the newest undo step)
    /// goes last, and only when it alone breaks the caps, so every history saves and loads.
    fn trim(&mut self, newest_redo: bool) {
        let records = |s: &Step| s.before.len() + s.after.len();
        let mut total: usize = self.undo.iter().chain(&self.redo).map(records).sum();
        let over = |h: &Self, total| h.undo.len() + h.redo.len() > MAX_STEPS || total > MAX_RECORDS;
        let keep_undo = usize::from(!newest_redo);
        while self.undo.len() > keep_undo && over(self, total) {
            total -= records(&self.undo.remove(0));
        }
        let keep_redo = usize::from(newest_redo);
        while self.redo.len() > keep_redo && over(self, total) {
            total -= records(&self.redo.remove(0));
        }
        if over(self, total) {
            *self = Self::default();
        }
    }

    pub(crate) fn check(&self, grid: &ZoneGrid) -> Check {
        let steps = || self.undo.iter().chain(&self.redo);
        let records: usize = steps().map(|s| s.before.len() + s.after.len()).sum();
        ensure(
            self.undo.len() + self.redo.len() <= MAX_STEPS && records <= MAX_RECORDS,
            "history size",
        )?;
        ensure(
            steps().all(|s| s.cost >= 0)
                && zones::valid(steps().flat_map(|s| [&s.before[..], &s.after[..]]), grid)
                && steps()
                    .flat_map(|s| s.before.iter().chain(&s.after))
                    .flat_map(Record::points)
                    .all(|p| {
                        p.0.is_finite() && p.1.is_finite() && p.0.abs() <= 1e6 && p.1.abs() <= 1e6
                    }),
            "history records",
        )
    }
}

impl World {
    pub fn history(&self) -> &History {
        &self.history
    }

    /// What a history command needs captured before it runs, or None for other commands.
    pub(super) fn before_command(&self, cmd: &Command) -> Option<(StepKind, Capture)> {
        let kind = StepKind::of(cmd)?;
        let mut capture = Capture::of(self);
        if kind.zones() {
            capture.with_zones(self);
        }
        Some((kind, capture))
    }

    /// Records a successful command. A history command that changed placeables makes a step,
    /// or joins the open curve chain's step, and clears the redo list. Every other success
    /// closes the chain.
    pub(super) fn after_command(&mut self, chain: bool, captured: Option<(StepKind, Capture)>) {
        let Some((kind, capture)) = captured else {
            self.history.chain_open = false;
            return;
        };
        let seen = capture.diff(self);
        if seen.before.is_empty() && seen.after.is_empty() {
            self.history.chain_open = false;
            return;
        }
        let h = &mut self.history;
        match h.undo.last_mut() {
            Some(step) if chain && h.chain_open => {
                for r in seen.before {
                    match step.after.iter().position(|&a| a == r) {
                        Some(i) => drop(step.after.remove(i)),
                        None => step.before.push(r),
                    }
                }
                step.after.extend(seen.after);
                step.cost += seen.cost;
            }
            _ => h.undo.push(Step {
                kind,
                before: seen.before,
                after: seen.after,
                cost: seen.cost,
            }),
        }
        h.chain_open = kind == StepKind::Curve;
        h.redo.clear();
        h.trim(false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(records: usize) -> Step {
        let line = Record::Line {
            a: (0.0, 0.0),
            b: (1.0, 0.0),
        };
        Step {
            kind: StepKind::Line,
            before: vec![line; records],
            after: Vec::new(),
            cost: 0,
        }
    }

    fn history(undo: &[usize], redo: &[usize]) -> History {
        History {
            undo: undo.iter().map(|&n| step(n)).collect(),
            redo: redo.iter().map(|&n| step(n)).collect(),
            chain_open: false,
        }
    }

    fn grid() -> ZoneGrid {
        ZoneGrid::covering([0.0; 4])
    }

    fn sizes(steps: &[Step]) -> Vec<usize> {
        steps.iter().map(|s| s.before.len()).collect()
    }

    #[test]
    fn an_undo_that_grew_its_redo_step_still_saves_within_the_caps() {
        // Undo made the redo step bigger than the step it took back (an alley split the
        // road since): the oldest redo steps go once no undo step is left to drop.
        let mut h = history(&[], &[4_000, 3_000, 3_001]);
        h.trim(true);
        assert_eq!(
            (sizes(&h.undo), sizes(&h.redo)),
            (vec![], vec![3_000, 3_001])
        );
        assert!(h.check(&grid()).is_ok());
    }

    #[test]
    fn trimming_keeps_the_newest_step_and_drops_the_oldest_first() {
        let mut h = history(&[5_000, 4_000, 1_001], &[100]);
        h.trim(false);
        assert_eq!(
            (sizes(&h.undo), sizes(&h.redo)),
            (vec![4_000, 1_001], vec![100])
        );
        // After a redo, other redo steps go before the step it just made.
        let mut h = history(&[9_000], &[1_000, 500]);
        h.trim(false);
        assert_eq!((sizes(&h.undo), sizes(&h.redo)), (vec![9_000], vec![500]));
        // A newest step past the cap on its own is dropped too, so the save still loads.
        let mut h = history(&[10, MAX_RECORDS + 1], &[]);
        h.trim(false);
        assert!(h.undo.is_empty() && h.check(&grid()).is_ok());
    }
}
