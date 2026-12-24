//! What each lane of a road is for (ADR 0064, 0066, 0077, 0084).

use std::ops::Range;

use super::design::Layout;
use super::section::Side;
use super::{LaneId, RoadClass, RoadNetwork, STREET_SPEED, StripKind};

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
    const FLAGS: u32 = 6;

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
                    | (tracks.len().max(1) as u16) << Self::FLAGS,
            )
        })
    }
}

impl RoadNetwork {
    fn uses(&self, lane: LaneId, bit: u16) -> bool {
        self.lane_uses[lane as usize].0 & bit != 0
    }

    /// Whether what is kept per lane is what its road's class says now.
    pub(crate) fn lane_uses_fresh(&self) -> bool {
        let fresh = self.class.iter().flat_map(|&c| Uses::of(c));
        self.lane_uses.iter().copied().eq(fresh)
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
        (self.lane_uses[lane as usize].0 >> Uses::FLAGS) as u8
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

    /// How long a metre of `lane` feels on a bike (`RoadClass::felt`). A design's bike lane
    /// counts only for its own direction.
    pub fn felt(&self, lane: LaneId) -> f32 {
        if self.side(lane).bike_lane {
            RoadClass::BikeLanes.felt()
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
