//! Which queue of a lane a car is in.

use crate::road::{LaneId, RoadNetwork};

/// One queue of cars: a lane's track 0 beside the kerb, or one further in. Ordered by lane, then
/// from the kerb inward.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Track {
    pub lane: LaneId,
    pub index: u8,
}

impl Track {
    pub fn new(lane: LaneId, index: u8) -> Self {
        Self { lane, index }
    }

    /// The one beside the kerb, which every lane has.
    pub fn kerb(lane: LaneId) -> Self {
        Self::new(lane, 0)
    }

    /// The same for a car that is on it, maybe in a turn lane.
    pub(crate) fn there(net: &RoadNetwork, lane: LaneId, index: u8) -> Self {
        if index < net.queues(lane) {
            Self::new(lane, index)
        } else {
            Self::within(net, lane, index)
        }
    }

    /// Track `index` of `lane` for a car driving onto it, or its innermost if the road has lost
    /// that one since.
    pub fn within(net: &RoadNetwork, lane: LaneId, index: u8) -> Self {
        Self::new(lane, index.min(net.tracks(lane) - 1))
    }

    /// Every queue of `lane`: its tracks from the kerb inward, then its turn lanes (ADR 0095).
    pub fn of(net: &RoadNetwork, lane: LaneId) -> impl ExactSizeIterator<Item = Self> + use<> {
        (0..net.queues(lane)).map(move |index| Self::new(lane, index))
    }

    /// The tracks of `lane` that a car may drive onto or, if `kerb`, a bus or fire truck: on a
    /// road with bus lanes each has its own (ADR 0077).
    pub fn open_to(
        net: &RoadNetwork,
        lane: LaneId,
        kerb: bool,
    ) -> impl DoubleEndedIterator<Item = Self> + ExactSizeIterator + use<> {
        net.open_tracks(lane, kerb)
            .map(move |index| Self::new(lane, index))
    }
}
