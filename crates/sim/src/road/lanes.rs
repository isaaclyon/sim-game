//! What each lane of a road is for (ADR 0064, 0066, 0077, 0084).

use super::design::Layout;
use super::{Design, LaneId, RoadClass, RoadNetwork};

/// Whether `lane` is its road's lane `2k + 1`.
fn back(lane: LaneId) -> bool {
    !lane.is_multiple_of(2)
}

/// What the tick loop asks of a lane for every car, packed in a byte, with how many tracks it has
/// above the flags: derived from the road's
/// class whenever that is set, and never saved.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Uses(u8);

impl Uses {
    const DRIVES: u8 = 1;
    const KERB: u8 = 2;
    const DESIGN: u8 = 4;
    const FLAGS: u32 = 3;

    /// Of a road's lane `2k`, then `2k + 1`.
    pub(super) fn of(class: RoadClass) -> [Self; 2] {
        [false, true].map(|back| {
            let (drives, tracks, kerb, design) = if let RoadClass::Custom(d) = class {
                (d.drives(back), d.tracks(back), d.keeps_kerb(back), true)
            } else {
                let along = if back { class.flipped() } else { class };
                (
                    !matches!(along, RoadClass::OneWayBack | RoadClass::Pedestrian),
                    1 + u8::from(along.is_main() || along == RoadClass::OneWay),
                    along == RoadClass::BusLanes,
                    false,
                )
            };
            let bit = |on: bool, bit: u8| if on { bit } else { 0 };
            Self(
                bit(drives, Self::DRIVES)
                    | bit(kerb, Self::KERB)
                    | bit(design, Self::DESIGN)
                    | tracks << Self::FLAGS,
            )
        })
    }
}

impl RoadNetwork {
    fn uses(&self, lane: LaneId, bit: u8) -> bool {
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

    /// The design `lane`'s road was built to, if the player made it.
    pub(crate) fn lane_design(&self, lane: LaneId) -> Option<(&Design, bool)> {
        match &self.class[lane as usize / 2] {
            RoadClass::Custom(d) => Some((d, back(lane))),
            _ => None,
        }
    }

    /// Whether cars may use `lane`; walkers always may.
    pub fn drives(&self, lane: LaneId) -> bool {
        self.uses(lane, Uses::DRIVES)
    }

    /// How many tracks `lane` has, side by side (ADR 0064, 0089). One closed to cars counts as
    /// one.
    pub fn tracks(&self, lane: LaneId) -> u8 {
        self.lane_uses[lane as usize].0 >> Uses::FLAGS
    }

    /// Whether the kerb track of `lane` is for buses and fire trucks (ADR 0077).
    pub fn keeps_kerb(&self, lane: LaneId) -> bool {
        self.uses(lane, Uses::KERB)
    }

    /// How long a metre of `lane` feels on a bike (`RoadClass::felt`). A design's bike lane
    /// counts only for its own direction.
    pub fn felt(&self, lane: LaneId) -> f32 {
        match self.lane_design(lane) {
            Some((d, back)) if d.has_bike_lane(back) => RoadClass::BikeLanes.felt(),
            _ => self.lane_class(lane).felt(),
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
