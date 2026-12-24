//! Which turns the lanes of a design allow (ADR 0092), and the turn lanes that take the room of a
//! median near junctions (ADR 0095).

use super::{Fault, Layout, Strip, StripKind};
use crate::road::section::{Place, Side};

/// Turns a lane allows, as bits, from left to right.
pub const TURN_LEFT: u8 = 1;
pub const TURN_ON: u8 = 2;
pub const TURN_RIGHT: u8 = 4;
pub(crate) const ANY_TURN: u8 = TURN_LEFT | TURN_ON | TURN_RIGHT;
/// A median or trees make room for a turn lane for cars going along the road, or back.
pub const BAY_ON: u8 = 1;
pub const BAY_BACK: u8 = 2;
/// The narrowest strip a turn lane fits in, decimetres: a lane for cars.
const BAY_DM: u8 = 28;

/// The `Strip::turns` that mean something on such a strip.
pub(super) fn allowed(kind: StripKind) -> u8 {
    match kind {
        StripKind::Car => ANY_TURN,
        StripKind::Median | StripKind::Trees => BAY_ON | BAY_BACK,
        _ => 0,
    }
}

impl Strip {
    /// Which way it runs and its turns in one byte, as saves and the page have it.
    pub fn packed(&self) -> u8 {
        u8::from(self.back) | self.turns << 1
    }

    pub fn unpacked(kind: StripKind, packed: u8, width: u8) -> Self {
        Self {
            kind,
            back: packed & 1 != 0,
            width,
            turns: packed >> 1,
        }
    }
}

impl From<(StripKind, u8, u8)> for Strip {
    fn from((kind, packed, width): (StripKind, u8, u8)) -> Self {
        Self::unpacked(kind, packed, width)
    }
}

impl From<Strip> for (StripKind, u8, u8) {
    fn from(s: Strip) -> Self {
        (s.kind, s.packed(), s.width)
    }
}

/// The groups that cars leave by to the left and to the right, where dividers make a difference.
fn ends(side: &Side) -> Option<[u8; 2]> {
    let car = |p: &&Place| p.kind == StripKind::Car;
    let mut cars = side.tracks().iter().filter(car);
    let kerb = cars.next()?.group;
    let inner = cars.next_back().map_or(kerb, |p| p.group);
    (side.groups() > 1).then_some([inner, kerb])
}

impl Layout {
    /// Whether strip `i` could give cars going one way a turn lane, on their left (0) or right (1).
    fn bay_at(&self, i: usize, back: bool) -> Option<usize> {
        let s = &self.strips[i];
        if s.width < BAY_DM || !matches!(s.kind, StripKind::Median | StripKind::Trees) {
            return None;
        }
        let way = |s: &Strip| !s.kind.divides() && s.back == back;
        let first = self.strips.iter().position(way)?;
        let last = self.strips.iter().rposition(way)?;
        // As seen along the road.
        let on_left = if i + 1 == first {
            true
        } else if i == last + 1 {
            false
        } else {
            return None;
        };
        let inward = |by: usize| {
            let k = if on_left { i + by } else { i.checked_sub(by)? };
            self.strips.get(k).map(|s| s.kind)
        };
        if on_left != back {
            return (inward(1) == Some(StripKind::Car)).then_some(0);
        }
        // Riders keep to the left of cars turning right, and only the kerb's group turns right.
        let past = 1 + usize::from(inward(1) == Some(StripKind::Bike));
        let parted = self.strips[first..last].iter().any(|s| s.kind.divides());
        (!parted && inward(past) == Some(StripKind::Car)).then_some(1)
    }

    /// The strips that give cars going one way a turn lane, on their left and on their right.
    pub(in crate::road) fn bay_strips(&self, back: bool) -> [Option<usize>; 2] {
        let bit = if back { BAY_BACK } else { BAY_ON };
        let mut out = [None; 2];
        for (i, s) in self.strips.iter().enumerate() {
            if s.kind.divides()
                && s.turns & bit != 0
                && let Some(hand) = self.bay_at(i, back)
            {
                out[hand] = Some(i);
            }
        }
        out
    }

    /// Per strip, the ways it could give a turn lane to, as `BAY_*` bits.
    pub fn bay_room(&self) -> Vec<u8> {
        let bit = |i, back, bit| self.bay_at(i, back).map_or(0, |_| bit);
        (0..self.strips.len())
            .map(|i| bit(i, false, BAY_ON) | bit(i, true, BAY_BACK))
            .collect()
    }

    /// This road where it meets a junction with these turn lanes one way: they are lanes there.
    pub(in crate::road) fn at_mouth(&self, back: bool, bays: [bool; 2]) -> Self {
        let mut out = self.clone();
        for (strip, there) in self.bay_strips(back).into_iter().zip(bays) {
            if let Some(i) = strip.filter(|_| there) {
                (out.strips[i].kind, out.strips[i].back) = (StripKind::Car, back);
            }
        }
        out
    }

    /// The strips that are lanes for cars or buses going one way, from the kerb inward.
    fn driven(&self, back: bool) -> Vec<usize> {
        let driven = |i: &usize| {
            let s = self.strips[*i];
            matches!(s.kind, StripKind::Car | StripKind::Bus) && s.back == back
        };
        let mut own: Vec<usize> = (0..self.strips.len()).filter(driven).collect();
        if !back {
            own.reverse();
        }
        own
    }

    /// Per strip, the turns cars on it make as `TURN_*` bits; 0 for any that is no lane for cars.
    pub fn turns(&self) -> Vec<u8> {
        let sides = self.section().sides;
        let mut out = vec![0; self.strips.len()];
        for (side, back) in sides.iter().zip([false, true]) {
            for (k, i) in self.driven(back).into_iter().enumerate() {
                if self.strips[i].kind != StripKind::Car {
                    continue;
                }
                out[i] = side.turns(k as u8);
                if self.strips[i].turns == 0 {
                    // The turn lane has those.
                    let [left, right] = side.bays().map(|b| b.is_some());
                    out[i] &= !((u8::from(left) * TURN_LEFT) | (u8::from(right) * TURN_RIGHT));
                }
            }
        }
        out
    }

    /// Whether every turn lane has a place, and the arrows the player drew leave no turn out and
    /// send nobody across the lane beside them.
    pub(super) fn check_turns(&self) -> Result<(), (Fault, Option<usize>)> {
        for (i, s) in self.strips.iter().enumerate() {
            let stray =
                |&(back, bit): &(bool, u8)| s.turns & bit != 0 && self.bay_at(i, back).is_none();
            if s.kind.divides() && [(false, BAY_ON), (true, BAY_BACK)].iter().any(stray) {
                return Err((Fault::TurnLanePlace, Some(i)));
            }
        }
        let turns = self.turns();
        for back in [false, true] {
            let mut cars = self.driven(back);
            cars.retain(|&i| self.strips[i].kind == StripKind::Car);
            if cars.iter().all(|&i| self.strips[i].turns == 0) {
                continue;
            }
            for w in cars.windows(2) {
                let [outer, inner] = [w[0], w[1]].map(|i| turns[i]);
                // The farthest left from the outer one, and the farthest right from the inner.
                if outer.trailing_zeros() < 7 - inner.leading_zeros() {
                    return Err((Fault::Arrows, Some(w[0])));
                }
            }
            let [left, right] = self.bay_strips(back).map(|b| u8::from(b.is_some()));
            let lanes = cars.iter().fold(0, |all, &i| all | turns[i]);
            if lanes | (left * TURN_LEFT) | (right * TURN_RIGHT) != ANY_TURN {
                return Err((Fault::Arrows, cars.first().copied()));
            }
        }
        Ok(())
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
