//! How fast a town can grow denser (ADR 0110). Builders add only so much room in a day, a share of what the
//! town already is, so a shortage that came at once is answered over days.

use serde::{Deserialize, Serialize};

use super::{REVIEW_S, STEP_S, World};
use crate::check::{Check, ensure};
use crate::zone::Zone;

/// Sim seconds in a clock day.
pub(super) const DAY_S: f32 = 4_800.0;
/// Room that denser homes add in a day, and jobs that larger shops, offices and factories add: this
/// share of the town's people, and never less than a few buildings' worth.
const SHARE: f32 = 0.35;
const LEAST: f32 = 120.0;
/// As much as this many days' work may be owed, so one huge building does not stop the town for longer.
const MOST_DAYS: f32 = 1.5;

/// Saved after `Density`.
#[derive(Default, Serialize, Deserialize)]
pub(in crate::world) struct Pace {
    /// Room the builders still have to make up for: in homes, then in places to work.
    owed: [f32; 2],
    /// Jobs the town has lacked lately, per `Trade`.
    pub(super) short: [f32; 3],
}

impl Pace {
    pub(in crate::world) fn check(&self) -> Check {
        ensure(
            (self.owed.iter().chain(&self.short)).all(|v| v.is_finite() && *v >= 0.0),
            "pace of building",
        )
    }

    pub(super) fn hash_into(&self, mix: &mut impl FnMut(u64)) {
        // Towns where nothing may grow denser hash as they did before.
        if self.owed.iter().chain(&self.short).all(|&v| v == 0.0) {
            return;
        }
        for v in self.owed.iter().chain(&self.short) {
            mix(u64::from(v.to_bits()));
        }
    }
}

impl World {
    /// Room added in a day.
    fn room_a_day(&self) -> f32 {
        (self.residents.population as f32 * SHARE).max(LEAST)
    }

    /// The builders catch up a little, once a step.
    pub(super) fn builders_work(&mut self) {
        let done = self.room_a_day() * STEP_S / DAY_S;
        for owed in &mut self.pace.owed {
            *owed = (*owed - done).max(0.0);
        }
    }

    /// Whether builders are free for another home, or another place to work.
    pub(super) fn builders_free(&self, zone: Zone) -> bool {
        self.cfg.ignore_demand
            || self.pace.owed[usize::from(!zone.is_home())] <= self.room_a_day() * REVIEW_S / DAY_S
    }

    /// `room` more people or jobs are on their way.
    pub(super) fn take_builders(&mut self, zone: Zone, room: u32) {
        let most = self.room_a_day() * MOST_DAYS;
        let owed = &mut self.pace.owed[usize::from(!zone.is_home())];
        *owed = (*owed + room as f32).min(most.max(*owed));
    }
}
