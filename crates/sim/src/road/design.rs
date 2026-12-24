//! Roads the player composes from lanes (ADR 0084). A `Layout` lists what lies between the two
//! pavements, from left to right as seen along the road. The world keeps every layout a city
//! defined, in order and unchanged for good; a road names one by its number.
//!
//! What driving, drawing and money need to know of a layout is worked out once (`Facts`) and
//! travels inside `RoadClass::Custom`, so nothing reads strips while cars move.

use super::section::{MOST_KERB, Place, Section, Side, WIDE_KERB};
use super::{MAX_LANES, RoadClass};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// The most strips a layout can have.
pub const MAX_STRIPS: usize = 24;

/// Cars go one way only.
pub const NOTE_ONE_WAY: u32 = 1;
/// It needs as much ground as a main road: buildings beside a street it replaces may have to go.
pub const NOTE_WIDE: u32 = 2;
/// Something stands between its lanes: people cross only at junctions and crosswalks (ADR 0094).
pub const NOTE_WALLED: u32 = 4;
pub const NOTE_TREES: u32 = 8;
pub const NOTE_BUSES: u32 = 16;
pub const NOTE_BIKES_ONE_SIDE: u32 = 32;
/// One lane for cars some way, where all wait behind one that turns.
pub const NOTE_SINGLE_FILE: u32 = 64;
/// A bike lane has lanes for cars or buses outside it, which cross it at junctions.
pub const NOTE_BIKES_INSIDE: u32 = 256;
/// It needs more ground than a street, but less than a main road.
pub const NOTE_WIDER: u32 = 512;
/// It needs more ground than a main road.
pub const NOTE_WIDEST: u32 = 1024;
/// The sides differ, so the way it is drawn matters.
pub const NOTE_UNEVEN: u32 = 128;
/// A divider parts lanes that go the same way, and each group has turns of its own (ADR 0092).
pub const NOTE_PARTED: u32 = 2048;
/// Where it parts a bus lane from the others, cars turn right over that.
pub const NOTE_RIGHT_OVER_BUSES: u32 = 4096;
/// A lane at the kerb beside a divider, where cars stop at the door (ADR 0093).
pub const NOTE_SIDE_LANES: u32 = 8192;
/// Buses stop at platforms inside the road, which people reach over a crossing (ADR 0094).
pub const NOTE_PLATFORMS: u32 = 16384;
/// People cross it in stages, and wait on an island between them.
pub const NOTE_STAGES: u32 = 32768;
/// A lane for turning at junctions with room for one (ADR 0095).
pub const NOTE_TURN_LANES: u32 = 65536;

/// What a strip of road is for. Vehicles never cross a divider (ADR 0092); trees also keep their
/// noise down and lift the land beside them (ADR 0062).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum StripKind {
    Car = 0,
    Bus = 1,
    Bike = 2,
    Trees = 3,
    Median = 4,
    Barrier = 5,
    /// The pavement of one side, at the end of the list. Without any, pavements fill what the
    /// lanes leave of a street's or a main road's ground.
    Sidewalk = 6,
    /// Where people wait for buses on the inner bus lane to its left (ADR 0094).
    Platform = 7,
}

impl StripKind {
    pub const ALL: [Self; 8] = [
        Self::Car,
        Self::Bus,
        Self::Bike,
        Self::Trees,
        Self::Median,
        Self::Barrier,
        Self::Sidewalk,
        Self::Platform,
    ];

    pub fn from_u8(v: u8) -> Option<Self> {
        Self::ALL.get(v as usize).copied()
    }

    /// Nothing drives or rides on it.
    pub fn divides(self) -> bool {
        !matches!(self, Self::Car | Self::Bus | Self::Bike)
    }

    /// Narrowest, usual and widest, decimetres.
    pub fn widths(self) -> [u8; 3] {
        match self {
            Self::Car => [28, 30, 40],
            Self::Bus => [30, 30, 40],
            Self::Bike => [12, 14, 20],
            Self::Trees => [10, 14, 30],
            Self::Median => [6, 10, 30],
            Self::Barrier => [4, 4, 8],
            Self::Sidewalk => [20, 20, 60],
            Self::Platform => [20, 30, 40],
        }
    }
}

/// One strip. `back` strips carry traffic towards the road's start; dividers ignore it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "(StripKind, u8, u8)", into = "(StripKind, u8, u8)")]
pub struct Strip {
    pub kind: StripKind,
    pub back: bool,
    /// Decimetres.
    pub width: u8,
    /// On a lane for cars the turns allowed from it as `TURN_*` bits, 0 for the usual ones. On a
    /// median or trees `BAY_*` bits: the ways it gives a turn lane to near junctions (ADR 0095).
    pub turns: u8,
}

impl Strip {
    /// Which way it runs and its turns in one byte, as saves and the page have it.
    pub fn packed(&self) -> u8 {
        u8::from(self.back) | self.turns << 1
    }

    pub fn unpacked(kind: StripKind, packed: u8, width: u8) -> Self {
        Self {
            kind,
            back: packed & 1 != 0,
            width,
            turns: packed >> 1,
        }
    }
}

impl From<(StripKind, u8, u8)> for Strip {
    fn from((kind, packed, width): (StripKind, u8, u8)) -> Self {
        Self::unpacked(kind, packed, width)
    }
}

impl From<Strip> for (StripKind, u8, u8) {
    fn from(s: Strip) -> Self {
        (s.kind, s.packed(), s.width)
    }
}

/// What lies between a road's pavements, left to right along it, and whether it behaves as a
/// main road.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Layout {
    pub main: bool,
    pub strips: Vec<Strip>,
}

/// Why a layout is no road. The page words them by number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Fault {
    /// No lane for cars.
    NoCars = 1,
    TooWide = 2,
    /// More than four lanes one way.
    TooManyLanes = 3,
    /// Lanes coming back lie right of lanes going on.
    Crossed = 4,
    /// A bus lane without a lane for cars the same way.
    BusAlone = 5,
    /// A bus lane that is not the outermost lane of its direction.
    BusInside = 6,
    // 7 was a bike lane inside the road.
    TwoBikeLanes = 8,
    /// A strip too narrow or too wide for its kind, or not in steps of 20 centimetres.
    StripWidth = 9,
    TooManyStrips = 10,
    /// The city keeps no more designs.
    Full = 11,
    /// Designs wait for the town (ADR 0059).
    Village = 12,
    /// The edge of a sidewalk would lie farther from the middle than any road's may.
    WalkTooWide = 13,
    /// Sidewalks belong at both edges of a road, or neither is given.
    WalkPlace = 14,
    /// A platform that is not between the innermost lane, for buses, and the other lanes its way.
    PlatformPlace = 15,
    /// A turn lane where the strip is too narrow, or not beside the lane cars would come from.
    TurnLanePlace = 16,
    /// Arrows that would send cars across each other, or leave a turn to no lane.
    Arrows = 17,
}

/// What a layout means, from its strips alone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Facts {
    main: bool,
    /// The same from either end.
    even: bool,
    /// Rows of trees; more than two do no more than two.
    trees: u8,
    /// Half dollars per metre.
    price: u16,
    /// Seen along the layout.
    section: Section,
}

/// A road of the city's own design: which layout, and whether the road runs against it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Design {
    pub layout: u16,
    pub reversed: bool,
    facts: Facts,
}

/// Only the number and direction are saved; `World::load` works the facts out again.
impl Serialize for Design {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        (self.layout, self.reversed).serialize(s)
    }
}

impl<'de> Deserialize<'de> for Design {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let (layout, reversed) = <(u16, bool)>::deserialize(d)?;
        Ok(Self::unknown(layout, reversed))
    }
}

impl Layout {
    /// Reads `[kind, Strip::packed, width]` per strip; None if that is not what they are.
    pub fn from_flat(main: bool, flat: &[u8]) -> Option<Self> {
        let (strips, rest) = flat.as_chunks::<3>();
        let strip = |&[kind, back, width]: &[u8; 3]| {
            Some(Strip::unpacked(StripKind::from_u8(kind)?, back, width))
        };
        let strips = strips.iter().map(strip).collect::<Option<_>>()?;
        rest.is_empty().then_some(Self { main, strips })
    }

    /// The lanes of a preset, to start a design from. A design left like that acts and costs
    /// the same, but for trees, which take room of their own.
    pub fn of_preset(class: RoadClass) -> Option<Self> {
        const CAR: u8 = StripKind::Car as u8;
        const BUS: u8 = StripKind::Bus as u8;
        const BIKE: u8 = StripKind::Bike as u8;
        const TREES: u8 = StripKind::Trees as u8;
        let flat: &[[u8; 3]] = match class {
            RoadClass::Street => &[[CAR, 1, 40], [CAR, 0, 40]],
            RoadClass::TreeLined => &[[TREES, 0, 10], [CAR, 1, 30], [CAR, 0, 30], [TREES, 0, 10]],
            RoadClass::BikeLanes => &[[BIKE, 1, 12], [CAR, 1, 28], [CAR, 0, 28], [BIKE, 0, 12]],
            RoadClass::OneWay => &[[CAR, 0, 40], [CAR, 0, 40]],
            RoadClass::Main => &[[CAR, 1, 30], [CAR, 1, 30], [CAR, 0, 30], [CAR, 0, 30]],
            RoadClass::BusLanes => &[[BUS, 1, 30], [CAR, 1, 30], [CAR, 0, 30], [BUS, 0, 30]],
            _ => return None,
        };
        Self::from_flat(class.is_main(), flat.as_flattened())
    }

    /// What a player should know before building a road that `check` passes: `NOTE_*` bits.
    pub fn notes(&self) -> u32 {
        let f = self.facts();
        let has = |kind| self.strips.iter().any(|s| s.kind == kind);
        let sides = f.section.sides;
        let [parted, over_buses] = self.parts();
        let over = self.way_over();
        let (kerb, main) = (f.section.kerb_m(), f32::from(WIDE_KERB) / 100.0);
        let car = |p: &&Place| p.kind == StripKind::Car;
        let cars = |s: &Side| s.tracks().iter().filter(car).count();
        [
            (f.section.is_one_way(), NOTE_ONE_WAY),
            (kerb == main, NOTE_WIDE),
            (f.section.is_wide() && kerb < main, NOTE_WIDER),
            (kerb > main, NOTE_WIDEST),
            (over.walled, NOTE_WALLED),
            (over.stages.len() > 1, NOTE_STAGES),
            (has(StripKind::Platform), NOTE_PLATFORMS),
            (parted, NOTE_PARTED),
            (over_buses, NOTE_RIGHT_OVER_BUSES),
            (sides.iter().any(Side::has_side_lane), NOTE_SIDE_LANES),
            (f.trees > 0, NOTE_TREES),
            (has(StripKind::Bus), NOTE_BUSES),
            (
                sides[0].bike_lane != sides[1].bike_lane,
                NOTE_BIKES_ONE_SIDE,
            ),
            (sides.iter().any(|s| cars(s) == 1), NOTE_SINGLE_FILE),
            (!f.even, NOTE_UNEVEN),
            (sides.iter().any(|s| s.bike_inside), NOTE_BIKES_INSIDE),
            (sides.iter().any(|s| s.bays() != [None; 2]), NOTE_TURN_LANES),
        ]
        .into_iter()
        .fold(0, |bits, (on, bit)| if on { bits | bit } else { bits })
    }

    /// Dollars a metre costs to build in a town.
    pub fn price(&self) -> f64 {
        f64::from(self.facts().price) / 2.0
    }

    /// Dividers face no way, so equal roads are equal layouts.
    pub(crate) fn tidied(mut self) -> Self {
        for s in &mut self.strips {
            s.back &= !s.kind.divides();
            s.turns &= turns::allowed(s.kind);
        }
        self
    }

    /// Metres between the pavements.
    pub fn width_m(&self) -> f32 {
        self.width_dm() as f32 / 10.0
    }

    /// Whether it is a road, or what is wrong and at which strip.
    pub fn check(&self) -> Result<(), (Fault, Option<usize>)> {
        let at = |f, i| Err((f, Some(i)));
        if self.strips.len() > MAX_STRIPS {
            return Err((Fault::TooManyStrips, None));
        }
        for (i, s) in self.strips.iter().enumerate() {
            let [least, _, most] = s.kind.widths();
            if !(least..=most).contains(&s.width) || s.width % 2 != 0 {
                return at(Fault::StripWidth, i);
            }
        }
        let walks = |s: &Strip| s.kind == StripKind::Sidewalk;
        let last = self.strips.len().saturating_sub(1);
        if self.strips.iter().any(walks)
            && let Some(i) =
                (0..=last).find(|&i| walks(&self.strips[i]) != (last > 0 && (i == 0 || i == last)))
        {
            return at(Fault::WalkPlace, i);
        }
        let travel = |i: &usize| !self.strips[*i].kind.divides();
        let order: Vec<usize> = (0..self.strips.len()).filter(travel).collect();
        let strip = |i: usize| self.strips[i];
        if !order.iter().any(|&i| strip(i).kind == StripKind::Car) {
            return Err((Fault::NoCars, None));
        }
        if let Some(w) = (order.windows(2)).find(|w| !strip(w[0]).back && strip(w[1]).back) {
            return at(Fault::Crossed, w[1]);
        }
        if let Some(i) = self.stray_platform() {
            return at(Fault::PlatformPlace, i);
        }
        for back in [false, true] {
            // From the road's middle out.
            let mut way: Vec<usize> = (order.iter().copied())
                .filter(|&i| strip(i).back == back)
                .collect();
            if back {
                way.reverse();
            }
            let (mut lanes, mut bus, mut bike) = (0, None, false);
            // A bus lane may be the innermost lane with a platform beside it (ADR 0094).
            let inner = self.platform_beside(&way);
            let way = &way[usize::from(inner.is_some())..];
            if let Some(b) = inner
                && !way.iter().any(|&i| strip(i).kind == StripKind::Car)
            {
                return at(Fault::BusAlone, b);
            }
            lanes += usize::from(inner.is_some());
            for &i in way {
                match strip(i).kind {
                    StripKind::Bike if bike => return at(Fault::TwoBikeLanes, i),
                    StripKind::Bike => bike = true,
                    _ if lanes == MAX_LANES => return at(Fault::TooManyLanes, i),
                    kind => {
                        if let Some(b) = bus {
                            return at(Fault::BusInside, b);
                        }
                        if kind == StripKind::Bus {
                            if lanes == 0 {
                                return at(Fault::BusAlone, i);
                            }
                            bus = Some(i);
                        }
                        lanes += 1;
                    }
                }
            }
        }
        if self.width_m() > self.room_m() {
            return Err((Fault::TooWide, None));
        }
        match (0..=last).find(|&i| walks(&self.strips[i]) && self.beyond_m(i) > 0.0) {
            Some(i) => at(Fault::WalkTooWide, i),
            None => self.check_turns(),
        }
    }

    /// How far from its middle a road may reach, metres.
    pub(crate) fn reach_m() -> f32 {
        f32::from(MOST_KERB) / 100.0
    }

    /// The most metres there may be between its pavements, which are at least 2 m wide.
    pub(crate) fn room_m(&self) -> f32 {
        2.0 * (Self::reach_m() - 2.0)
    }

    /// How much too far out sidewalk `i` reaches, metres; 0 if it fits.
    pub(crate) fn beyond_m(&self, i: usize) -> f32 {
        let out = self.width_dm() * 5 + 10 * u32::from(self.strips[i].width);
        out.saturating_sub(MOST_KERB as u32) as f32 / 100.0
    }

    fn facts(&self) -> Facts {
        let section = self.section();
        let count = |kind| self.strips.iter().filter(|s| s.kind == kind).count();
        let mut price: u16 = (self.strips.iter())
            .map(|s| match s.kind {
                StripKind::Car => 10,
                StripKind::Bus => 15,
                StripKind::Bike => 4,
                StripKind::Trees => 6,
                StripKind::Median | StripKind::Barrier => 2,
                StripKind::Platform => 12,
                // $2.50 for each metre beyond the usual two.
                StripKind::Sidewalk => (u16::from(s.width) - 20) / 2,
            })
            .sum();
        if section.is_one_way() {
            price += 4; // Signs.
        }
        if self.main {
            price += 10; // Lights and right of way.
        }
        Facts {
            main: self.main,
            even: self.mirrored() == *self,
            trees: count(StripKind::Trees).min(2) as u8,
            price,
            section,
        }
    }

    /// The same road seen from its other end.
    fn mirrored(&self) -> Self {
        let mut strips = self.strips.clone();
        strips.reverse();
        for s in &mut strips {
            s.back ^= !s.kind.divides();
            if s.kind.divides() {
                s.turns = s.turns >> 1 | (s.turns & 1) << 1;
            }
        }
        Self {
            main: self.main,
            strips,
        }
    }

    /// The road this makes, as layout number `layout`. The caller has checked it.
    pub(crate) fn design(&self, layout: u16) -> Design {
        Design {
            layout,
            reversed: false,
            facts: self.facts(),
        }
    }
}

impl Design {
    /// Layout `layout` before anyone looked it up; no road may keep this.
    pub(crate) fn unknown(layout: u16, reversed: bool) -> Self {
        Self {
            layout,
            reversed,
            facts: Facts::default(),
        }
    }

    pub(crate) fn turned(self) -> Self {
        Self {
            reversed: self.reversed != !self.facts.even,
            ..self
        }
    }

    pub fn is_even(self) -> bool {
        self.facts.even
    }

    pub(crate) fn main(self) -> bool {
        self.facts.main
    }

    /// What lies where, seen along its layout.
    pub(crate) fn section(&self) -> &Section {
        &self.facts.section
    }

    pub(crate) fn trees(self) -> u8 {
        self.facts.trees
    }

    /// Dollars per metre.
    pub(crate) fn price(self) -> f64 {
        f64::from(self.facts.price) / 2.0
    }
}

#[cfg(test)]
mod tests;
mod turns;
pub(crate) use turns::ANY_TURN;
pub use turns::{BAY_BACK, BAY_ON, TURN_LEFT, TURN_ON, TURN_RIGHT};
