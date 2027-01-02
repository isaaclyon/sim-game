//! Steps that nobody can take any more once developers have built on their ground unasked (ADR 0121).
//!
//! Undo may count on finding things as the step left them, since every step after it is undone first.
//! What steady growth areas build is no step, so a road or piece that a step would bring back may now
//! have a street across it. That step goes, and with it those that can only be reached through it.

use super::pieces::footprint;
use super::{History, Record};
use crate::geometry::Shape;
use crate::road::RoadClass;
use crate::snap::meets_midway;
use crate::world::sites::Ground;

impl History {
    pub(in crate::world) fn forget_under(&mut self, streets: &[(Shape, RoadClass)]) {
        let mut ground = Ground::default();
        for &(shape, class) in streets {
            ground.road(shape, class);
        }
        let blocked = |back: &[Record]| {
            back.iter().any(|&r| match r {
                // Streets that end at the road, or the road at them, get a junction there.
                Record::Road(road) => streets.iter().any(|s| meets_midway(s.0, road.shape())),
                _ => footprint(r).is_some_and(|at| ground.meets(at)),
            })
        };
        // The newest steps are last in both lists, and the next to be taken.
        if let Some(i) = self.undo.iter().rposition(|s| blocked(&s.before)) {
            self.undo.drain(..=i);
        }
        if let Some(i) = self.redo.iter().rposition(|s| blocked(&s.after)) {
            self.redo.drain(..=i);
        }
    }
}
