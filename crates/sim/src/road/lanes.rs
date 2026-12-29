//! What each lane of a road is for (ADR 0064, 0066, 0077, 0084).

use std::ops::Range;

use super::design::Layout;
use super::section::Side;
use super::{ALLEY_SPEED, LaneId, RoadClass, RoadId, RoadNetwork, STREET_SPEED, StripKind};

/// Each metre climbed takes a car as long as this many more on the level (ADR 0100).
const CAR_CLIMB: f32 = 4.0;

/// What the tick loop asks of a lane for every car, packed in a word, with how many tracks it has
/// above the flags: derived from the road's class whenever that is set, and never saved.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Uses(u16);

impl Uses {
    const DRIVES: u16 = 1;
    const KERB: u16 = 2;
    const DESIGN: u16 = 4;
    const PARTED: u16 = 8;
    const SIDE: u16 = 16;
    const INNER: u16 = 32;
    const SORTED: u16 = 64;
    /// Turn lanes near the junction it ends at, set once it is known whether they fit (ADR 0095).
    const LEFT: u16 = 128;
    const RIGHT: u16 = 256;
    const BAYS: u16 = Self::LEFT | Self::RIGHT;
    const FLAGS: u32 = 9;
    /// How many tracks and turn lanes, above how many tracks.
    const QUEUES: u32 = 12;
    const COUNT: u16 = 7;
    /// Its design has a turn lane on the left, whether or not there is one here: the one on the
    /// right comes after it.
    const LEFT_DRAWN: u16 = 1 << 15;

    /// Of a road's lane `2k`, then `2k + 1`.
    pub(super) fn of(class: RoadClass) -> [Self; 2] {
        let design = matches!(class, RoadClass::Custom(_));
        [false, true].map(|back| {
            let tracks = class.side(back).tracks();
            let kerb = tracks.first().is_some_and(|t| t.kind == StripKind::Bus);
            let bit = |on: bool, bit: u16| if on { bit } else { 0 };
            Self(
                bit(!tracks.is_empty(), Self::DRIVES)
                    | bit(kerb, Self::KERB)
                    | bit(design, Self::DESIGN)
                    | bit(class.side(back).groups() > 1, Self::PARTED)
                    | bit(class.side(back).has_side_lane(), Self::SIDE)
                    | bit(class.side(back).platform().is_some(), Self::INNER)
                    | bit(class.side(back).is_sorted(), Self::SORTED)
                    | bit(class.side(back).bays()[0].is_some(), Self::LEFT_DRAWN)
                    | (tracks.len().max(1) as u16) << Self::FLAGS,
            )
            .with_bays([false; 2])
        })
    }

    /// The same with a turn lane on the left, on the right, both or neither.
    fn with_bays(self, [left, right]: [bool; 2]) -> Self {
        let kept = self.0 & (((1 << Self::QUEUES) - 1) | Self::LEFT_DRAWN) & !Self::BAYS;
        let drawn = right && kept & Self::LEFT_DRAWN != 0;
        let queues =
            (kept >> Self::FLAGS & Self::COUNT) + u16::from(left || drawn) + u16::from(right);
        let bays = if left { Self::LEFT } else { 0 } | if right { Self::RIGHT } else { 0 };
        Self(kept | bays | queues << Self::QUEUES)
    }
}

impl RoadNetwork {
    fn uses(&self, lane: LaneId, bit: u16) -> bool {
        self.lane_uses[lane as usize].0 & bit != 0
    }

    /// Whether what is kept per lane is what its road's class says now.
    pub(crate) fn lane_uses_fresh(&self) -> bool {
        let fresh = self.class.iter().flat_map(|&c| Uses::of(c));
        (self.lane_uses.iter().map(|u| u.with_bays([false; 2]))).eq(fresh)
    }

    /// Whether the player made the design of `lane`'s road.
    pub(crate) fn is_design(&self, lane: LaneId) -> bool {
        self.uses(lane, Uses::DESIGN)
    }

    /// What goes along `lane`, and where.
    pub fn side(&self, lane: LaneId) -> &Side {
        self.class[lane as usize / 2].side(!lane.is_multiple_of(2))
    }

    /// Whether cars may use `lane`; walkers always may.
    pub fn drives(&self, lane: LaneId) -> bool {
        self.uses(lane, Uses::DRIVES)
    }

    /// How many tracks `lane` has, side by side (ADR 0064, 0089). One closed to cars counts as
    /// one.
    pub fn tracks(&self, lane: LaneId) -> u8 {
        ((self.lane_uses[lane as usize].0 >> Uses::FLAGS) & Uses::COUNT) as u8
    }

    /// Its tracks and turn lanes: how many queues of cars it has. The turn lanes come last, left
    /// before right (ADR 0095), and one its design has on the left keeps its number where only
    /// the right one fits.
    pub(crate) fn queues(&self, lane: LaneId) -> u8 {
        ((self.lane_uses[lane as usize].0 >> Uses::QUEUES) & Uses::COUNT) as u8
    }

    /// Whether `lane` has a turn lane at its end.
    pub fn has_bay(&self, lane: LaneId) -> bool {
        self.uses(lane, Uses::BAYS)
    }

    /// The numbers of the turn lanes at the end of `lane`, on the left and on the right.
    pub fn bays(&self, lane: LaneId) -> [Option<u8>; 2] {
        let left = self.uses(lane, Uses::LEFT);
        let tracks = self.tracks(lane);
        [
            left.then_some(tracks),
            (self.uses(lane, Uses::RIGHT))
                .then(|| tracks + u8::from(self.uses(lane, Uses::LEFT_DRAWN))),
        ]
    }

    pub(super) fn set_bays(&mut self, lane: LaneId, bays: [bool; 2]) {
        let uses = &mut self.lane_uses[lane as usize];
        *uses = uses.with_bays(bays);
    }

    /// Whether track `index` of `lane` is the one cars turn right from past everyone else.
    pub(crate) fn is_kerbside(&self, lane: LaneId, index: u8) -> bool {
        if self.uses(lane, Uses::RIGHT) {
            self.bays(lane)[1] == Some(index)
        } else {
            index == 0
        }
    }

    /// Whether each track of `lane` is for some turns only (`Side::turns`).
    pub(crate) fn is_sorted(&self, lane: LaneId) -> bool {
        self.uses(lane, Uses::SORTED)
    }

    /// Whether the kerb track of `lane` is for buses and fire trucks (ADR 0077).
    pub fn keeps_kerb(&self, lane: LaneId) -> bool {
        self.uses(lane, Uses::KERB)
    }

    /// The tracks of `lane` that a car may drive onto or, if `kerb`, a bus or fire truck: on a
    /// road with bus lanes each has its own (ADR 0077).
    pub(crate) fn open_tracks(&self, lane: LaneId, kerb: bool) -> Range<u8> {
        let tracks = self.tracks(lane);
        if self.has_inner_buses(lane) {
            return self.beside_buses(lane, tracks, kerb);
        }
        match (self.keeps_kerb(lane), kerb) {
            (false, _) => 0..tracks,
            (true, true) => 0..1,
            (true, false) => 1..tracks,
        }
    }

    #[cold]
    fn beside_buses(&self, lane: LaneId, tracks: u8, kerb: bool) -> Range<u8> {
        match kerb {
            true => tracks - 1..tracks,
            false => u8::from(self.keeps_kerb(lane))..tracks - 1,
        }
    }

    /// Whether the innermost track of `lane` is for buses and fire trucks, with a platform on its
    /// right (ADR 0094).
    pub fn has_inner_buses(&self, lane: LaneId) -> bool {
        self.uses(lane, Uses::INNER)
    }

    /// Whether something stands between the tracks of `lane`, in groups of their own (ADR 0092).
    pub fn is_parted(&self, lane: LaneId) -> bool {
        self.uses(lane, Uses::PARTED)
    }

    /// Whether the kerb track of `lane` is for cars bound for a door there (ADR 0093).
    pub fn has_side_lane(&self, lane: LaneId) -> bool {
        self.uses(lane, Uses::SIDE)
    }

    /// The fastest anyone drives on `track`.
    pub(crate) fn track_speed(&self, lane: LaneId, index: u8) -> f32 {
        let limit = self.lane_speed[lane as usize];
        if index == 0 && self.has_side_lane(lane) {
            limit.min(STREET_SPEED)
        } else {
            limit
        }
    }

    /// The tracks of `lane` that cars driving through use.
    pub(crate) fn main_tracks(&self, lane: LaneId, kerb: bool) -> Range<u8> {
        let open = self.open_tracks(lane, kerb);
        let side = !kerb && self.has_side_lane(lane);
        open.start + u8::from(side)..open.end
    }

    /// Whether the council has made `road` a calm street (ADR 0099).
    pub fn is_calm(&self, road: RoadId) -> bool {
        self.calm.get(road as usize) == Some(&true)
    }

    /// Metres `lane` climbs for each metre along it, on average; 0 on the level or downhill.
    pub(crate) fn grade(&self, lane: LaneId) -> f32 {
        self.grades.get(lane as usize).copied().unwrap_or(0.0)
    }

    /// The speed limit of `road`: its class's, or 30 km/h if it is calm and that is less.
    fn limit(&self, road: RoadId) -> f32 {
        let full = self.class[road as usize].speed();
        if self.is_calm(road) {
            full.min(ALLEY_SPEED)
        } else {
            full
        }
    }

    /// Makes these roads calm and no others, and gives every lane what it climbs (`grade`). Cars are
    /// slower uphill, and no faster down.
    pub(crate) fn set_limits(&mut self, calm: Vec<bool>, grades: Vec<f32>) {
        self.calm = calm;
        self.grades = grades;
        let mut changed = false;
        for lane in 0..self.lane_speed.len() {
            let limit = self.limit((lane / 2) as RoadId);
            let speed = limit / (1.0 + CAR_CLIMB * self.grade(lane as LaneId));
            changed |= self.lane_speed[lane] != speed;
            self.lane_speed[lane] = speed;
        }
        if changed {
            self.adjacency_dirty = true;
            self.version += 1;
        }
    }

    /// The share of its class's speed that `road` may be driven at.
    pub(crate) fn pace(&self, road: RoadId) -> f32 {
        self.limit(road) / self.class[road as usize].speed()
    }

    /// How long a metre of `lane` feels on a bike (`RoadClass::felt`). A design's bike lane
    /// counts only for its own direction.
    pub fn felt(&self, lane: LaneId) -> f32 {
        if self.side(lane).bike_lane {
            RoadClass::BikeLanes.felt()
        } else if self.is_calm(lane / 2) {
            self.lane_class(lane).felt().min(RoadClass::Alley.felt())
        } else {
            self.lane_class(lane).felt()
        }
    }

    /// Looks up every design's layout again after a load, and what each lane is for; false if a
    /// road names no design.
    pub(crate) fn resolve_designs(&mut self, layouts: &[Layout]) -> bool {
        let known = self.class.iter_mut().all(|c| c.resolve(layouts));
        self.lane_uses = self.class.iter().flat_map(|&c| Uses::of(c)).collect();
        known
    }
}

impl RoadClass {
    /// Works out what a loaded design means; false if `layouts` has no such design.
    pub(crate) fn resolve(&mut self, layouts: &[Layout]) -> bool {
        let Self::Custom(d) = self else {
            return true;
        };
        let Some(layout) = layouts.get(d.layout as usize) else {
            return false;
        };
        let known = layout.design(d.layout);
        let turned = d.reversed;
        *d = if turned { known.turned() } else { known };
        d.reversed == turned
    }
}
