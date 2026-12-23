//! Roads the player composes from lanes (ADR 0084). A `Layout` lists what lies between the two
//! pavements, from left to right as seen along the road. The world keeps every layout a city
//! defined, in order and unchanged for good; a road names one by its number.
//!
//! What driving, drawing and money need to know of a layout is worked out once (`Facts`) and
//! travels inside `RoadClass::Custom`, so nothing reads strips while cars move.

use super::RoadClass;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Room between the pavements of a street and of a main road, decimetres.
pub const NARROW_DM: u32 = 80;
pub const WIDE_DM: u32 = 120;
/// From a road's middle to the outer edge of its pavement, metres.
pub const NARROW_KERB: f32 = 6.0;
pub const WIDE_KERB: f32 = 8.0;
/// The most strips a layout can have.
pub const MAX_STRIPS: usize = 16;
/// The most lanes for cars and buses each way.
const MAX_LANES: u8 = 2;
/// How far riders keep from the edge of the outermost lane, decimetres.
const RIDER_DM: i32 = 5;

/// Cars go one way only.
pub const NOTE_ONE_WAY: u16 = 1;
/// It needs the room of a main road: buildings beside a street it replaces may have to go.
pub const NOTE_WIDE: u16 = 2;
/// Has a median or barrier, which changes nothing but the look.
pub const NOTE_LOOKS: u16 = 4;
pub const NOTE_TREES: u16 = 8;
pub const NOTE_BUSES: u16 = 16;
pub const NOTE_BIKES_ONE_SIDE: u16 = 32;
/// One lane for cars some way, where all wait behind one that turns.
pub const NOTE_SINGLE_FILE: u16 = 64;
/// The sides differ, so the way it is drawn matters.
pub const NOTE_UNEVEN: u16 = 128;

/// What a strip of road is for. Dividers are only looks to the traffic; trees also keep their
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
}

impl StripKind {
    pub const ALL: [Self; 6] = [
        Self::Car,
        Self::Bus,
        Self::Bike,
        Self::Trees,
        Self::Median,
        Self::Barrier,
    ];

    pub fn from_u8(v: u8) -> Option<Self> {
        Self::ALL.get(v as usize).copied()
    }

    /// Nobody travels on it.
    pub fn divides(self) -> bool {
        matches!(self, Self::Trees | Self::Median | Self::Barrier)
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
        }
    }
}

/// One strip. `back` strips carry traffic towards the road's start; dividers ignore it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Strip {
    pub kind: StripKind,
    pub back: bool,
    /// Decimetres.
    pub width: u8,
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
    /// More than two lanes one way.
    TooManyLanes = 3,
    /// Lanes coming back lie right of lanes going on.
    Crossed = 4,
    /// A bus lane without a lane for cars the same way.
    BusAlone = 5,
    /// A bus lane that is not the outermost lane of its direction.
    BusInside = 6,
    /// A bike lane with lanes for cars or buses outside it.
    BikeInside = 7,
    TwoBikeLanes = 8,
    /// A strip too narrow or too wide for its kind, or not in steps of 20 centimetres.
    StripWidth = 9,
    TooManyStrips = 10,
    /// The city keeps no more designs.
    Full = 11,
    /// Designs wait for the town (ADR 0059).
    Village = 12,
}

/// The lanes of one direction. Offsets are decimetres right of the road's middle, travelling
/// that way.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Side {
    tracks: u8,
    /// Its outer track is for buses and fire trucks.
    bus: bool,
    bike_lane: bool,
    outer: i8,
    inner: i8,
    rider: i8,
}

/// What a layout means, from its strips alone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Facts {
    main: bool,
    wide: bool,
    /// The same from either end.
    even: bool,
    /// Rows of trees; more than two do no more than two.
    trees: u8,
    /// Half dollars per metre.
    price: u8,
    /// Half the room between the pavements, decimetres.
    half: u8,
    /// Along the layout, then back.
    sides: [Side; 2],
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
    /// Reads `[kind, back, width]` per strip; None if that is not what they are.
    pub fn from_flat(main: bool, flat: &[u8]) -> Option<Self> {
        let (strips, rest) = flat.as_chunks::<3>();
        let strip = |&[kind, back, width]: &[u8; 3]| {
            Some(Strip {
                kind: StripKind::from_u8(kind)?,
                back: back != 0,
                width,
            })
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
    pub fn notes(&self) -> u16 {
        let f = self.facts();
        let has = |kind| self.strips.iter().any(|s| s.kind == kind);
        let cars = |s: &Side| s.tracks - u8::from(s.bus);
        [
            (f.sides.iter().any(|s| s.tracks == 0), NOTE_ONE_WAY),
            (f.wide, NOTE_WIDE),
            (
                has(StripKind::Median) || has(StripKind::Barrier),
                NOTE_LOOKS,
            ),
            (f.trees > 0, NOTE_TREES),
            (has(StripKind::Bus), NOTE_BUSES),
            (
                f.sides[0].bike_lane != f.sides[1].bike_lane,
                NOTE_BIKES_ONE_SIDE,
            ),
            (f.sides.iter().any(|s| cars(s) == 1), NOTE_SINGLE_FILE),
            (!f.even, NOTE_UNEVEN),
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
        }
        self
    }

    /// Metres between the pavements.
    pub fn width_m(&self) -> f32 {
        self.width_dm() as f32 / 10.0
    }

    fn width_dm(&self) -> u32 {
        self.strips.iter().map(|s| u32::from(s.width)).sum()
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
        let travel = |i: &usize| !self.strips[*i].kind.divides();
        let order: Vec<usize> = (0..self.strips.len()).filter(travel).collect();
        let strip = |i: usize| self.strips[i];
        if !order.iter().any(|&i| strip(i).kind == StripKind::Car) {
            return Err((Fault::NoCars, None));
        }
        if let Some(w) = (order.windows(2)).find(|w| !strip(w[0]).back && strip(w[1]).back) {
            return at(Fault::Crossed, w[1]);
        }
        for back in [false, true] {
            // From the road's middle out.
            let mut way: Vec<usize> = (order.iter().copied())
                .filter(|&i| strip(i).back == back)
                .collect();
            if back {
                way.reverse();
            }
            let (mut lanes, mut bus, mut bike) = (0, None, None);
            for i in way {
                match strip(i).kind {
                    StripKind::Bike if bike.is_some() => return at(Fault::TwoBikeLanes, i),
                    StripKind::Bike => bike = Some(i),
                    _ if let Some(b) = bike => return at(Fault::BikeInside, b),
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
        if self.width_dm() > WIDE_DM {
            return Err((Fault::TooWide, None));
        }
        Ok(())
    }

    fn facts(&self) -> Facts {
        let half = self.width_dm() as i32 / 2;
        let mut left = -half;
        let mut sides = [Side::default(); 2];
        // How far out the lanes reach to the right and left, whichever way they go.
        let mut reach = [i32::MIN; 2];
        let (mut trees, mut price) = (0u8, 0u32);
        for s in &self.strips {
            let width = i32::from(s.width);
            let middle = left + width / 2;
            left += width;
            price += match s.kind {
                StripKind::Car => 10,
                StripKind::Bus => 15,
                StripKind::Bike => 4,
                StripKind::Trees => 6,
                StripKind::Median | StripKind::Barrier => 2,
            };
            if s.kind.divides() {
                trees += u8::from(s.kind == StripKind::Trees);
                continue;
            }
            reach[0] = reach[0].max(left);
            reach[1] = reach[1].max(width - left);
            let side = &mut sides[usize::from(s.back)];
            let out = if s.back { -middle } else { middle } as i8;
            if s.kind == StripKind::Bike {
                side.bike_lane = true;
                side.rider = out;
                continue;
            }
            side.bus |= s.kind == StripKind::Bus;
            if side.tracks == 0 {
                (side.outer, side.inner) = (out, out);
            } else {
                (side.outer, side.inner) = (side.outer.max(out), side.inner.min(out));
            }
            side.tracks += 1;
        }
        for (side, reach) in sides.iter_mut().zip(reach) {
            if !side.bike_lane {
                side.rider = (reach - RIDER_DM) as i8;
            }
        }
        if sides.iter().any(|s| s.tracks == 0) {
            price += 4; // Signs.
        }
        if self.main {
            price += 10; // Lights and right of way.
        }
        Facts {
            main: self.main,
            wide: self.width_dm() > NARROW_DM,
            even: self.mirrored() == *self,
            trees: trees.min(2),
            price: price as u8,
            half: half as u8,
            sides,
        }
    }

    /// The same road seen from its other end.
    fn mirrored(&self) -> Self {
        let mut strips = self.strips.clone();
        strips.reverse();
        for s in &mut strips {
            s.back ^= !s.kind.divides();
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

    pub(crate) fn wide(self) -> bool {
        self.facts.wide
    }

    pub(crate) fn trees(self) -> u8 {
        self.facts.trees
    }

    /// From the road's middle to its kerbs, metres.
    pub(crate) fn half_m(self) -> f32 {
        f32::from(self.facts.half) / 10.0
    }

    /// Dollars per metre.
    pub(crate) fn price(self) -> f64 {
        f64::from(self.facts.price) / 2.0
    }

    /// The road's lane `2k`, or `2k + 1` if `back`.
    fn side(&self, back: bool) -> Side {
        self.facts.sides[usize::from(back != self.reversed)]
    }

    pub(crate) fn drives(&self, back: bool) -> bool {
        self.side(back).tracks > 0
    }

    pub(crate) fn has_inner(&self, back: bool) -> bool {
        self.side(back).tracks > 1
    }

    pub(crate) fn keeps_kerb(&self, back: bool) -> bool {
        self.side(back).bus
    }

    pub(crate) fn has_bike_lane(&self, back: bool) -> bool {
        self.side(back).bike_lane
    }

    pub(crate) fn one_way(self) -> bool {
        self.facts.sides.iter().any(|s| s.tracks == 0)
    }

    /// Metres right of the road's middle, travelling that way: cars on a track...
    pub(crate) fn track_m(&self, back: bool, inner: bool) -> f32 {
        let s = self.side(back);
        f32::from(if inner { s.inner } else { s.outer }) / 10.0
    }

    /// ...and riders.
    pub(crate) fn rider_m(&self, back: bool) -> f32 {
        f32::from(self.side(back).rider) / 10.0
    }

    /// Walkers keep to the middle of the pavement, which fills what the lanes leave.
    pub(crate) fn walker_m(self) -> f32 {
        let kerb = if self.wide() { WIDE_KERB } else { NARROW_KERB };
        (self.half_m() + kerb) / 2.0
    }
}

#[cfg(test)]
mod tests;
