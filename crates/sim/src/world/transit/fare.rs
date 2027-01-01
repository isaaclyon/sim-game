//! What a ride costs, in the whole town at once, and who it keeps off the bus. The council decides
//! it (ADR 0098).
//!
//! Citizens have no money. A dollar feels like minutes on the way (`Traits::dollar_s`).

use serde::{Deserialize, Serialize};

use super::LineId;
use crate::citizen::{CitizenId, Traits};
use crate::world::World;

/// What everyone pays to get on a bus. Free is as buses were before there were fares.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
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
        let dollar_s = Traits::of(self.cfg.seed, c).dollar_s(self.citizens.education[c as usize]);
        self.transit.fare.dollars() as f32 * dollar_s
    }

    /// `riders` got on a bus or train: they pay at once.
    pub(in crate::world) fn collect_fares(&mut self, riders: usize) {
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
            .sum::<i64>()
            + self.rail_fares()
    }

    /// People who got on a bus yesterday.
    pub(in crate::world) fn riders_yesterday(&self) -> u32 {
        self.transit.boarded.iter().map(|b| b[1]).sum()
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
