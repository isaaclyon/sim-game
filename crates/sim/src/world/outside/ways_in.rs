//! The way in when it is busy (ADR 0106): drivers from outside take the street into town with the shortest
//! queue, and new families wait until it is their turn.

use super::{Errand, Leg, World};
use crate::agents::AgentState;
use crate::road::RoadClass;

/// So often a driver on the road from outside looks which way in is quickest, seconds.
const LOOK_S: f32 = 5.0;
/// With so many cars standing on the road from outside, no new family sets out.
pub(super) const STANDING: usize = 10;
/// Slower than this, m/s, a car stands.
const STANDING_SPEED: f32 = 2.0;

impl World {
    /// Those who set out saw the queues of minutes ago, so they look again on the way. Reads the queues
    /// `measure_queues` found this tick.
    pub(in crate::world) fn look_for_a_way_in(&mut self) {
        let every = self.secs_to_ticks(LOOK_S);
        for k in 0..self.outside.cars.len() {
            let car = self.outside.cars[k];
            let a = car.agent as usize;
            let bound = match car.errand {
                Errand::MovingIn(_) | Errand::ToWork(_) => true,
                Errand::Truck(id) => (self.outside.freight.load(id))
                    .is_some_and(|l| matches!(l.0, Leg::Fetching | Leg::Bringing)),
                _ => false,
            };
            if bound
                && (self.totals.tick + u64::from(car.agent)).is_multiple_of(every)
                && self.agents.state[a] == AgentState::Driving
                && self.roads.lane_class(self.agents.lane[a]) == RoadClass::Outside
            {
                self.redirect(car.agent, self.agents.dest[a], f32::INFINITY);
            }
        }
    }

    /// Whether cars stand in line on the road from outside.
    pub(super) fn way_in_is_full(&self) -> bool {
        let stands = |a: usize| {
            self.agents.state[a] == AgentState::Driving
                && self.agents.speed[a] < STANDING_SPEED
                && self.roads.lane_class(self.agents.lane[a]) == RoadClass::Outside
        };
        (self.outside.cars.iter())
            .filter(|c| stands(c.agent as usize))
            .nth(STANDING - 1)
            .is_some()
    }
}
