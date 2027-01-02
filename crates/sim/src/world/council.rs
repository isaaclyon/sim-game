//! The city council (ADR 0098): every few days the mayor makes a decision or two on city policy, and
//! each one stands for a while. What a policy sets lives with what it governs (`Transit::fare`,
//! `ParkingPolicy`, `TaxRates`); only who may decide what, and when, is kept here.

use serde::{Deserialize, Serialize};

use super::rates::Payer;
use super::{Fare, ParkingPolicy, World};
use crate::clock::clock_at;
use crate::era::Era;

/// Days from one session to the next. The first is open from the city's first morning.
pub const SESSION_DAYS: u32 = 2;
/// Sessions a decision stands for, the one it was made in included.
pub const TERM_SESSIONS: u32 = 2;

/// What the council can decide on. Append-only: saves count terms in this order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Policy {
    /// What a bus ride costs: `Fare`.
    BusFares = 0,
    /// What parking on the street and in public lots and garages costs: free, $4 or $8.
    ParkingFees = 1,
    /// Which new buildings have to come with stalls: all, homes only or none.
    RequiredParking = 2,
    /// Taxes on homes, on shops and offices, and on industry: low, normal or high (ADR 0122).
    HomeTaxes = 3,
    TradeTaxes = 4,
    IndustryTaxes = 5,
}

impl Policy {
    pub const ALL: [Policy; 6] = [
        Policy::BusFares,
        Policy::ParkingFees,
        Policy::RequiredParking,
        Policy::HomeTaxes,
        Policy::TradeTaxes,
        Policy::IndustryTaxes,
    ];
    /// Every policy so far has three levels, 0 to 2.
    pub const LEVELS: u8 = 3;

    pub fn from_u8(v: u8) -> Option<Policy> {
        Self::ALL.get(usize::from(v)).copied()
    }

    /// The era it comes up in: there is nothing to charge for before buses.
    fn era(self) -> Era {
        match self {
            Policy::BusFares => Era::Town,
            _ => Era::Village,
        }
    }

    /// Whose taxes it sets, if any.
    fn payer(self) -> Option<Payer> {
        match self {
            Policy::HomeTaxes => Some(Payer::Homes),
            Policy::TradeTaxes => Some(Payer::Trade),
            Policy::IndustryTaxes => Some(Payer::Industry),
            _ => None,
        }
    }
}

/// Dollars to park, per level of `Policy::ParkingFees`.
pub const PARKING_FEES: [u8; 3] = [0, 4, 8];

/// `[res, com, off, ind]` of `ParkingPolicy`, per level of `Policy::RequiredParking`.
fn required(level: u8) -> [u8; 4] {
    let ParkingPolicy {
        res, com, off, ind, ..
    } = ParkingPolicy::default();
    match level {
        0 => [res, com, off, ind],
        1 => [res, 0, 0, 0],
        _ => [0; 4],
    }
}

/// Decisions made and how long they stand. Saved after the world.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Council {
    /// The last session anything was decided in, from 0, and how many decisions that was.
    session: u32,
    used: u32,
    /// Per policy, the first session it may be decided again; shorter than the list where nobody has
    /// decided yet.
    free_from: Vec<u32>,
}

impl Council {
    pub(super) fn hash_into(&self, mix: &mut impl FnMut(u64)) {
        if *self != Council::default() {
            mix(u64::from(self.session) << 32 | u64::from(self.used));
            self.free_from.iter().for_each(|&s| mix(u64::from(s)));
        }
    }
}

/// One policy as it stands, for its card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PolicyInfo {
    /// `None` for a mix no level describes, as an older city may have.
    pub level: Option<u8>,
    /// The day it may be decided again; `None` if it may be now.
    pub held_until: Option<u32>,
    pub unlocked: bool,
}

/// Today's facts for the cards, which promise nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CouncilFacts {
    /// People who got on a bus yesterday, and dollars per clock hour the buses cost and take.
    pub riders: u32,
    pub bus_cost: i64,
    pub fares: i64,
    /// Cars parked now, and those of them where a fee applies.
    pub parked: u32,
    pub paying: u32,
    /// Stalls that workplaces have of their own, and people with both a job and a car.
    pub work_stalls: u32,
    pub drivers: u32,
    /// Dollars per clock hour in taxes from homes, from shops and offices, and from industry.
    pub taxes: [i64; 3],
}

impl World {
    /// The council's terms and the taxes it set.
    pub(super) fn hash_policy(&self, mix: &mut impl FnMut(u64)) {
        self.council.hash_into(mix);
        self.tax_rates.hash_into(mix);
    }

    /// The session that is open, from 0.
    pub(super) fn session(&self) -> u32 {
        (clock_at(self.totals.tick, self.cfg.dt).day - 1) / SESSION_DAYS
    }

    /// The day session `s` opens.
    pub(super) fn opens(s: u32) -> u32 {
        s.saturating_mul(SESSION_DAYS).saturating_add(1)
    }

    /// Whether a loaded council could have come about by now: no decision from a session to come, none
    /// that stands for longer than a term, and no more of them than are allowed.
    pub(super) fn council_is_sound(&self) -> bool {
        let (c, now) = (&self.council, self.session());
        let latest = c.session.saturating_add(TERM_SESSIONS);
        let terms = || c.free_from.iter().copied().chain(self.district_terms());
        c.session <= now
            && c.used <= self.decisions()
            && c.free_from.len() <= Policy::ALL.len()
            && terms().all(|s| s <= latest)
            && terms().filter(|&s| s == latest).count() <= c.used as usize
    }

    /// Decisions a session allows: more with every era.
    pub fn decisions(&self) -> u32 {
        match self.era() {
            Era::Village => 1,
            Era::Town => 2,
        }
    }

    pub fn decisions_left(&self) -> u32 {
        let used = if self.council.session == self.session() {
            self.council.used
        } else {
            0
        };
        self.decisions().saturating_sub(used)
    }

    /// The day the next session opens.
    pub fn next_session_day(&self) -> u32 {
        Self::opens(self.session() + 1)
    }

    /// The day something decided now may be decided again.
    pub fn term_ends_day(&self) -> u32 {
        Self::opens(self.session() + TERM_SESSIONS)
    }

    pub fn policy(&self, p: Policy) -> PolicyInfo {
        let free = (self.council.free_from.get(p as usize)).map_or(0, |&s| s);
        PolicyInfo {
            level: self.level(p),
            held_until: (free > self.session()).then(|| Self::opens(free)),
            unlocked: p.era() <= self.era(),
        }
    }

    fn level(&self, p: Policy) -> Option<u8> {
        if let Some(payer) = p.payer() {
            return Some(self.tax_rates.level(payer));
        }
        let now = &self.parking.policy;
        match p {
            Policy::BusFares => Some(self.fare() as u8),
            Policy::ParkingFees => (0..Policy::LEVELS)
                .find(|&l| [now.curb_fee, now.garage_fee] == [PARKING_FEES[usize::from(l)]; 2]),
            Policy::RequiredParking => {
                (0..Policy::LEVELS).find(|&l| [now.res, now.com, now.off, now.ind] == required(l))
            }
            _ => None,
        }
    }

    /// Decides that `p` is at `level` from now on. False, and nothing changes, if that is how it is
    /// already, if an earlier decision still stands, or if this session has none left.
    pub(super) fn enact(&mut self, p: Policy, level: u8) -> bool {
        let info = self.policy(p);
        if !info.unlocked
            || info.held_until.is_some()
            || info.level == Some(level)
            || level >= Policy::LEVELS
            || self.decisions_left() == 0
        {
            return false;
        }
        if let Some(payer) = p.payer() {
            self.tax_rates.set(payer, level);
        }
        let now = self.parking.policy;
        match p {
            Policy::BusFares => {
                self.set_fare(Fare::ALL[usize::from(level)]);
            }
            Policy::ParkingFees => {
                let fee = PARKING_FEES[usize::from(level)];
                self.set_parking_policy(ParkingPolicy {
                    curb_fee: fee,
                    garage_fee: fee,
                    ..now
                });
            }
            Policy::RequiredParking => {
                let [res, com, off, ind] = required(level);
                self.set_parking_policy(ParkingPolicy {
                    res,
                    com,
                    off,
                    ind,
                    ..now
                });
            }
            _ => {}
        }
        let free_from = self.use_decision();
        let c = &mut self.council;
        if c.free_from.len() <= p as usize {
            c.free_from.resize(p as usize + 1, 0);
        }
        c.free_from[p as usize] = free_from;
        true
    }

    /// Takes one of this session's decisions. Returns the first session it may be made anew.
    pub(super) fn use_decision(&mut self) -> u32 {
        let session = self.session();
        let c = &mut self.council;
        if c.session != session {
            (c.session, c.used) = (session, 0);
        }
        c.used += 1;
        session + TERM_SESSIONS
    }

    pub fn council_facts(&self) -> CouncilFacts {
        let s = self.parking_stats();
        let paying = s.curb_used + s.garage_used;
        let c = &self.citizens;
        let works = |b: usize| self.buildings.active[b] && !self.buildings.zone[b].is_home();
        CouncilFacts {
            riders: self.riders_yesterday(),
            bus_cost: self.bus_upkeep(),
            taxes: self.taxes_by_payer().map(|cents| (cents + 50) / 100),
            fares: self.fares(),
            parked: paying + s.off_street_used,
            paying,
            work_stalls: (self.parking.building_stalls.iter().enumerate())
                .filter(|&(b, _)| works(b))
                .map(|(_, &n)| u32::from(n))
                .sum(),
            drivers: (0..c.active.len())
                .filter(|&i| c.active[i] && c.owns_car[i] && c.job[i].is_some())
                .count() as u32,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Command, Config};

    const DAY: u64 = 48_000;

    fn village() -> World {
        World::empty(Config::default(), 10, 10)
    }

    fn decide(w: &mut World, policy: Policy, level: u8) -> bool {
        w.apply(Command::Enact { policy, level })
    }

    /// Moves the clock alone to six in the morning of `day`.
    fn go_to(w: &mut World, day: u64) {
        w.totals.tick = (day - 1) * DAY;
    }

    #[test]
    fn a_village_decides_once_a_session_and_a_town_twice() {
        let mut w = village();
        assert!(!decide(&mut w, Policy::BusFares, 0), "no buses yet");
        assert!(decide(&mut w, Policy::ParkingFees, 1));
        assert!(!decide(&mut w, Policy::RequiredParking, 1), "one is all");
        assert!(w.apply(Command::UnlockAll));
        assert!(decide(&mut w, Policy::BusFares, 0));
        assert!(!decide(&mut w, Policy::RequiredParking, 1), "two are all");
        assert_eq!((w.decisions_left(), w.next_session_day()), (0, 3));
        go_to(&mut w, 3);
        assert_eq!(
            w.decisions_left(),
            2,
            "a new session, and no more than its own"
        );
        assert!(decide(&mut w, Policy::RequiredParking, 1));
    }

    #[test]
    fn a_decision_stands_for_its_term() {
        let mut w = village();
        assert!(
            !decide(&mut w, Policy::ParkingFees, 0),
            "it is free already"
        );
        assert!(!decide(&mut w, Policy::ParkingFees, 3), "no such level");
        assert_eq!(w.decisions_left(), 1, "a refusal uses nothing up");
        assert!(decide(&mut w, Policy::ParkingFees, 2));
        assert_eq!(w.parking.policy.curb_fee, 8);
        assert_eq!(w.policy(Policy::ParkingFees).held_until, Some(5));
        go_to(&mut w, 3);
        assert!(!decide(&mut w, Policy::ParkingFees, 0));
        go_to(&mut w, 5);
        assert_eq!(w.policy(Policy::ParkingFees).held_until, None);
        assert!(decide(&mut w, Policy::ParkingFees, 0));
        assert_eq!(w.parking.policy, ParkingPolicy::default());
    }

    #[test]
    fn fees_and_requirements_leave_each_other_alone() {
        let mut w = village();
        w.apply(Command::UnlockAll);
        assert!(decide(&mut w, Policy::RequiredParking, 1));
        assert!(decide(&mut w, Policy::ParkingFees, 1));
        let p = w.parking.policy;
        assert_eq!([p.res, p.com, p.off, p.ind], [10, 0, 0, 0]);
        assert_eq!([p.curb_fee, p.garage_fee], [4, 4]);
        // A mix set by hand is no level, and any level can take its place.
        go_to(&mut w, 5);
        w.apply(Command::SetParkingPolicy(ParkingPolicy { com: 3, ..p }));
        assert_eq!(w.policy(Policy::RequiredParking).level, None);
        assert!(decide(&mut w, Policy::RequiredParking, 0));
    }

    #[test]
    fn a_council_that_cannot_have_come_about_is_refused() {
        let mut w = village();
        assert!(decide(&mut w, Policy::ParkingFees, 1));
        assert!(World::load(&w.save().unwrap()).is_ok());
        let bad = |change: fn(&mut Council)| {
            let mut w = World::load(&w.save().unwrap()).unwrap();
            change(&mut w.council);
            World::load(&w.save().unwrap()).is_err()
        };
        assert!(bad(|c| c.free_from[1] = u32::MAX), "held for ever");
        assert!(bad(|c| c.session = 1), "a session to come");
        assert!(bad(|c| c.used = 2), "more than a village decides");
        assert!(
            bad(|c| c.free_from = vec![0; Policy::ALL.len() + 1]),
            "a policy nobody knows"
        );
    }

    #[test]
    fn the_fare_counts_in_the_hash_before_there_are_buses() {
        let [free, high] = [0, 2].map(|level| {
            let mut w = village();
            w.apply(Command::UnlockAll);
            assert!(decide(&mut w, Policy::BusFares, level));
            w.state_hash()
        });
        assert_ne!(free, high);
    }

    #[test]
    fn a_new_town_charges_and_what_was_decided_is_saved() {
        let mut w = village();
        assert_eq!(w.fare(), Fare::Standard);
        w.apply(Command::UnlockAll);
        assert!(decide(&mut w, Policy::BusFares, 2));
        let before = w.state_hash();
        let mut loaded = World::load(&w.save().unwrap()).unwrap();
        assert_eq!((loaded.fare(), loaded.decisions_left()), (Fare::High, 1));
        assert_eq!(loaded.state_hash(), before);
        assert!(!decide(&mut loaded, Policy::BusFares, 0));
        assert!(decide(&mut loaded, Policy::ParkingFees, 1));
        assert_ne!(loaded.state_hash(), before);
    }
}
