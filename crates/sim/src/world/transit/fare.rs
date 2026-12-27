//! What a ride costs, in the whole town at once, and who it keeps off the bus. A trial of the first
//! priced policy (docs/POLICY-SPEC.md): not saved yet, so a loaded town rides free.
//!
//! Citizens have no money. A dollar feels like minutes on the way, and like more of them to those
//! whose schooling earns them less.

use super::LineId;
use crate::citizen::{CitizenId, Education};
use crate::world::World;

/// How much longer a dollar makes a trip feel to someone who finished primary school, seconds: a
/// minute and a half on the clock. A dollar of parking feels like more (`Traits::fee_seconds`); the spec
/// leaves which is right to the owner.
const FELT_S_PER_DOLLAR: f32 = 5.0;

/// What everyone pays to get on a bus. Free is as buses were before there were fares.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Fare {
    #[default]
    Free = 0,
    Standard = 1,
    High = 2,
}

impl Fare {
    pub const ALL: [Fare; 3] = [Fare::Free, Fare::Standard, Fare::High];

    pub fn from_u8(v: u8) -> Option<Fare> {
        Self::ALL.get(usize::from(v)).copied()
    }

    /// Dollars a ride.
    pub fn dollars(self) -> i64 {
        match self {
            Fare::Free => 0,
            Fare::Standard => 8,
            Fare::High => 16,
        }
    }
}

/// How dear a dollar is by schooling, against someone who finished primary school. It follows what
/// their jobs pay in tax (ADR 0060).
fn dearness(e: Education) -> f32 {
    match e {
        Education::None => 2.0,
        Education::Primary => 1.0,
        Education::HighSchool => 0.67,
        Education::University => 0.4,
    }
}

impl World {
    pub fn fare(&self) -> Fare {
        self.transit.fare
    }

    /// Sets what a ride costs on every line; false if it costs that already.
    pub(in crate::world) fn set_fare(&mut self, fare: Fare) -> bool {
        std::mem::replace(&mut self.transit.fare, fare) != fare
    }

    /// How many seconds longer the fare makes a trip by bus feel to `c`.
    pub(in crate::world) fn fare_feels_s(&self, c: CitizenId) -> f32 {
        let dollars = self.transit.fare.dollars() as f32;
        dollars * FELT_S_PER_DOLLAR * dearness(self.citizens.education[c as usize])
    }

    /// `riders` got on a bus: they pay at once.
    pub(super) fn collect_fares(&mut self, riders: usize) {
        self.treasury.balance += riders as i64 * self.transit.fare.dollars();
    }

    /// What `line` takes in fares per clock hour, from yesterday's riders, or today's so far on its
    /// first day.
    pub(super) fn line_fares(&self, line: LineId) -> i64 {
        let [today, yesterday] = self.transit.boarded[line as usize];
        let riders = if yesterday > 0 { yesterday } else { today };
        (i64::from(riders) * self.transit.fare.dollars() + 12) / 24
    }

    /// The same for all lines that still have a stop.
    pub(in crate::world) fn fares(&self) -> i64 {
        (0..self.transit.lines.len())
            .filter(|&l| !self.transit.lines[l].is_empty())
            .map(|l| self.line_fares(l as LineId))
            .sum()
    }

    /// Notes whether `c` would have taken the bus had it been free, for their card only.
    pub(in crate::world) fn note_priced_out(&mut self, c: CitizenId, out: bool) {
        if out {
            self.transit.priced_out.insert(c);
        } else {
            self.transit.priced_out.remove(&c);
        }
    }

    /// Whether the fare kept `c` off the bus on the trip under way.
    pub(in crate::world) fn priced_out(&self, c: CitizenId) -> bool {
        self.citizens.destination[c as usize].is_some() && self.transit.priced_out.contains(&c)
    }
}
