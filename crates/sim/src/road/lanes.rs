//! What each lane of a road is for (ADR 0064, 0066, 0077, 0084).

use super::design::Layout;
use super::{Design, LaneId, RoadClass, RoadNetwork};

/// Whether `lane` is its road's lane `2k + 1`.
fn back(lane: LaneId) -> bool {
    !lane.is_multiple_of(2)
}

impl RoadNetwork {
    /// The design `lane`'s road was built to, if the player made it.
    pub(crate) fn lane_design(&self, lane: LaneId) -> Option<(&Design, bool)> {
        match &self.class[lane as usize / 2] {
            RoadClass::Custom(d) => Some((d, back(lane))),
            _ => None,
        }
    }

    /// Whether cars may use `lane`; walkers always may.
    pub fn drives(&self, lane: LaneId) -> bool {
        if let Some((d, back)) = self.lane_design(lane) {
            return d.drives(back);
        }
        !matches!(
            self.class_along(lane),
            RoadClass::OneWayBack | RoadClass::Pedestrian
        )
    }

    /// Whether `lane` has an inner track left of its outer one: beside the centre line of a
    /// main road, or the left lane of a one-way street.
    pub fn has_inner(&self, lane: LaneId) -> bool {
        if let Some((d, back)) = self.lane_design(lane) {
            return d.has_inner(back);
        }
        let class = self.class_along(lane);
        class.is_main() || class == RoadClass::OneWay
    }

    /// Whether the outer track of `lane` is for buses and fire trucks (ADR 0077).
    pub fn keeps_kerb(&self, lane: LaneId) -> bool {
        if let Some((d, back)) = self.lane_design(lane) {
            return d.keeps_kerb(back);
        }
        self.lane_class(lane) == RoadClass::BusLanes
    }

    /// How long a metre of `lane` feels on a bike (`RoadClass::felt`). A design's bike lane
    /// counts only for its own direction.
    pub fn felt(&self, lane: LaneId) -> f32 {
        match self.lane_design(lane) {
            Some((d, back)) if d.has_bike_lane(back) => RoadClass::BikeLanes.felt(),
            _ => self.lane_class(lane).felt(),
        }
    }

    /// Looks up every design's layout again after a load; false if one names none.
    pub(crate) fn resolve_designs(&mut self, layouts: &[Layout]) -> bool {
        self.class.iter_mut().all(|c| c.resolve(layouts))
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
