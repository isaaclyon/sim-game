//! Which turns the lanes of a design allow (ADR 0092), for the page to draw.

use super::{Layout, StripKind};
use crate::road::section::{Place, Side};

/// Turns a lane allows, as bits.
pub const TURN_LEFT: u8 = 1;
pub const TURN_ON: u8 = 2;
pub const TURN_RIGHT: u8 = 4;

/// The groups that cars leave by to the left and to the right, where dividers make a difference.
fn ends(side: &Side) -> Option<[u8; 2]> {
    let car = |p: &&Place| p.kind == StripKind::Car;
    let mut cars = side.tracks().iter().filter(car);
    let kerb = cars.next()?.group;
    let inner = cars.next_back().map_or(kerb, |p| p.group);
    (side.groups() > 1).then_some([inner, kerb])
}

impl Layout {
    /// Per strip, the turns cars on it may make as `TURN_*` bits; 0 for any other strip, and
    /// for lanes with no divider between them and another that goes their way.
    pub fn turns(&self) -> Vec<u8> {
        let sides = self.section().sides;
        let mut out = vec![0; self.strips.len()];
        for (side, back) in sides.iter().zip([false, true]) {
            let Some([left, right]) = ends(side) else {
                continue;
            };
            let driven = |i: &usize| {
                let s = self.strips[*i];
                matches!(s.kind, StripKind::Car | StripKind::Bus) && s.back == back
            };
            let mut own: Vec<usize> = (0..self.strips.len()).filter(driven).collect();
            if !back {
                own.reverse();
            }
            for (i, track) in own.into_iter().zip(side.tracks()) {
                if track.kind == StripKind::Car {
                    out[i] = TURN_ON
                        | if track.group == left { TURN_LEFT } else { 0 }
                        | if track.group == right { TURN_RIGHT } else { 0 };
                }
            }
        }
        out
    }

    /// Whether a divider parts lanes that go the same way, and whether cars then turn right
    /// from beside a bus lane, over it.
    pub(super) fn parts(&self) -> [bool; 2] {
        let sides = self.section().sides;
        let parted = sides.iter().any(|s| s.groups() > 1);
        let over = |s: &Side| ends(s).is_some_and(|[_, right]| right > 0);
        [parted, sides.iter().any(over)]
    }
}
