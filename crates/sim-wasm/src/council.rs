//! Thin wasm-bindgen bridge for the city council (ADR 0098).
use crate::Sim;
use sim::Command;
use sim::world::Policy;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
impl Sim {
    /// Refused too if the decision would no longer stand until day `until`, as the player was told.
    pub fn enact(&mut self, policy: u8, level: u8, until: u32) -> bool {
        self.world.term_ends_day() == until
            && Policy::from_u8(policy)
                .is_some_and(|policy| self.apply(Command::Enact { policy, level }))
    }

    /// `[decisions left, of, day of the next session, day a decision now would run out, riders
    /// yesterday, dollars an hour for buses, from fares, cars parked, of them where a fee applies,
    /// stalls at workplaces, workers with a car, dollars an hour in taxes from homes, from shops and
    /// offices, and from industry]`, then `[level or -1, day it is free again or 0,
    /// unlocked]` per policy.
    pub fn council(&self) -> Vec<i32> {
        let w = &self.world;
        let f = w.council_facts();
        let mut out = vec![
            w.decisions_left() as i32,
            w.decisions() as i32,
            w.next_session_day() as i32,
            w.term_ends_day() as i32,
            f.riders as i32,
            f.bus_cost as i32,
            f.fares as i32,
            f.parked as i32,
            f.paying as i32,
            f.work_stalls as i32,
            f.drivers as i32,
        ];
        out.extend(f.taxes.map(|dollars| dollars as i32));
        for p in Policy::ALL {
            let info = w.policy(p);
            out.extend([
                info.level.map_or(-1, i32::from),
                info.held_until.unwrap_or(0) as i32,
                i32::from(info.unlocked),
            ]);
        }
        out
    }
}
