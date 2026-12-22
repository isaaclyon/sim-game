//! How people on foot and on bikes cross a junction (ADR 0026): which light each crossing goes
//! by, and keeping that light while they are on it.

use super::signal::group_bit;
use super::{Control, Junctions, Turn, radius, reverse};
use crate::road::{LaneId, NodeId, RoadNetwork};

/// The signal groups someone goes by from one sidewalk to the next: one before leaving the
/// first corner, one before leaving the corner half way. `None` is not waiting there.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Crossings {
    pub first: Option<u8>,
    pub second: Option<u8>,
}

impl Crossings {
    const NONE: Self = Self {
        first: None,
        second: None,
    };
}

impl Junctions {
    /// The lights a walker obeys from `lane` onto `next`. They keep to the right, so turning
    /// right crosses nothing, straight on crosses with the traffic beside them, and turning
    /// left crosses one road and then the other. Other junctions never hold walkers, and cars
    /// do not yield to them.
    pub fn crossings(&self, net: &RoadNetwork, lane: LaneId, next: LaneId) -> Crossings {
        let n = net.lane_to[lane as usize] as usize;
        if self.control[n] != Control::Signal {
            return Crossings::NONE;
        }
        let own = self.group[lane as usize];
        if next == reverse(lane) {
            // Back along the other side: across their own road, while its traffic waits.
            return Crossings {
                first: Some((own + 1) % self.groups[n]),
                second: None,
            };
        }
        match self.turn(lane, next) {
            // With more than four roads there may be another in between.
            Turn::Right if self.groups[n] == 2 => Crossings::NONE,
            Turn::Left => Crossings {
                first: Some(own),
                second: Some(self.group[reverse(next) as usize]),
            },
            _ => Crossings {
                first: Some(own),
                second: None,
            },
        }
    }

    /// Whether someone may step off at `node` with `group` now: on its plain green, unless that
    /// is only waiting for people to clear.
    pub fn walk_allowed(&self, node: NodeId, group: Option<u8>) -> bool {
        let n = node as usize;
        group.is_none_or(|g| self.phase[n] == g && !self.protected[n] && !self.closing[n])
    }

    /// Whether the green at `node` only waits for people to clear.
    #[cfg(test)]
    pub(crate) fn is_closing(&self, node: NodeId) -> bool {
        self.closing[node as usize]
    }

    /// Whether cars arriving on `lane` have a plain green.
    #[cfg(test)]
    pub(crate) fn has_green(&self, net: &RoadNetwork, lane: LaneId) -> bool {
        let n = net.lane_to[lane as usize] as usize;
        self.phase[n] == self.group[lane as usize] && !self.protected[n]
    }

    /// A walker waits to cross with `group`: it calls for a green like a waiting car.
    pub fn call_walk(&mut self, node: NodeId, group: u8) {
        self.walk_call[node as usize] |= group_bit(group);
    }

    /// Forgets who was on the crossings, before they are marked again. Neither list is saved, so
    /// after a load this makes room for them too.
    pub fn clear_walkers(&mut self) {
        self.walkers_on.resize(self.control.len(), false);
        self.closing.resize(self.control.len(), false);
        for &n in &self.signals {
            self.walkers_on[n as usize] = false;
        }
    }

    /// How far along `lane`, metres, someone who came through the junction it leaves is clear
    /// of it.
    pub fn clear_of(&self, net: &RoadNetwork, lane: LaneId) -> f32 {
        radius(net.lane_len[lane as usize])
    }

    /// Someone is out on a crossing at `node`.
    pub fn walker_on(&mut self, node: NodeId) {
        self.walkers_on[node as usize] = true;
    }
}
