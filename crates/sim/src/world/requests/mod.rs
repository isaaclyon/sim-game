//! What residents ask for (ADR 0116): a park where many have none to walk to, a school where children
//! have no seat. Each request stands at a spot found for the people asking. It changes nothing in town
//! until the player builds, and a while after that it says what came of it.

mod find;
#[cfg(test)]
mod tests;
mod view;

use serde::{Deserialize, Serialize};

use self::find::Seekers;
use super::{ParkKind, SchoolKind, World};
use crate::building::BuildingId;
use crate::check::{Check, below, ensure};
use crate::citizen::CitizenId;
use crate::clock::CLOCK_SECONDS_PER_SIM_SECOND;
use crate::geometry::{Point, dist};
use crate::power::Footprint;
pub use view::REQUEST_STRIDE;

/// Wishes open at once. Shortages do not count towards them.
const MOST_WISHES: usize = 2;
/// A wish for a park is made by this many people who could walk there, and is over at half of them.
const MIN_WISH: u32 = 50;
/// A wish turned down is made again nearby by this many times as many people.
const AGAIN: u32 = 2;
/// What "nearby" is, metres.
const NEARBY_M: f32 = 400.0;
/// Children without a seat before anyone asks for a school.
pub(super) const MIN_CHILDREN: u32 = 15;
/// Clock hours: between looks at the town, from one wish to the next, after an answer to a wish, until
/// a shortage turned down is brought up again, and until people say what came of it and stop saying so.
const LOOK_H: u64 = 1;
const BETWEEN_WISHES_H: u64 = 12;
const AFTER_ANSWER_H: u64 = 24;
const SHORTAGE_AGAIN_H: u64 = 48;
const TOLD_FROM_H: u64 = 48;
const TOLD_UNTIL_H: u64 = 72;
/// Pieces built on request that are remembered.
const KEPT: usize = 40;

/// What can be asked for. Saves and the page count in this order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum Ask {
    Park = 0,
    PrimarySchool = 1,
    HighSchool = 2,
}

impl Ask {
    /// A wish would make life better. Anything else is a shortage, which is never held back.
    pub fn is_wish(self) -> bool {
        self == Ask::Park
    }

    fn school(self) -> Option<SchoolKind> {
        match self {
            Ask::Park => None,
            Ask::PrimarySchool => Some(SchoolKind::Primary),
            Ask::HighSchool => Some(SchoolKind::High),
        }
    }
}

/// Something that answers a request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Piece {
    Park(ParkKind),
    School(SchoolKind),
}

impl Piece {
    pub fn ask(self) -> Ask {
        match self {
            Piece::Park(_) => Ask::Park,
            Piece::School(SchoolKind::Primary) => Ask::PrimarySchool,
            Piece::School(SchoolKind::High) => Ask::HighSchool,
        }
    }
}

/// One request, until it is answered or its cause is gone.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Request {
    pub id: u32,
    pub ask: Ask,
    /// The kind of public space that suits the people asking; means nothing for a school.
    pub park: ParkKind,
    /// The middle of the site they propose; `None` if there is no room anywhere near.
    pub spot: Option<Point>,
    /// Everyone who lacks it, and those it would help at that spot. The same for a wish.
    pub count: u32,
    pub helped: u32,
    /// A school that is full, close to some of them and could take on more classes.
    pub full: Option<BuildingId>,
}

impl Request {
    pub fn piece(&self) -> Piece {
        match self.ask.school() {
            Some(kind) => Piece::School(kind),
            None => Piece::Park(self.park),
        }
    }
}

/// A request turned down.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Declined {
    ask: Ask,
    spot: Option<Point>,
    helped: u32,
    /// The tick a shortage may be brought up again.
    until: u64,
}

/// What was built for people who asked.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Answered {
    building: BuildingId,
    ask: Ask,
    at: u64,
    /// Whom it was built for, and who of them has been to the park or had a seat; both in ID order.
    asked: Vec<CitizenId>,
    been: Vec<CitizenId>,
}

impl Answered {
    fn note(&mut self, c: CitizenId) {
        if self.asked.binary_search(&c).is_ok()
            && let Err(i) = self.been.binary_search(&c)
        {
            self.been.insert(i, c);
        }
    }
}

/// Saved after the land's past.
#[derive(Default, Serialize, Deserialize)]
pub(super) struct Requests {
    /// In the order they were made.
    open: Vec<Request>,
    declined: Vec<Declined>,
    answered: Vec<Answered>,
    next_id: u32,
    /// Ticks of the next look, and until which nobody makes a wish.
    next_look: u64,
    quiet_until: u64,
}

impl Requests {
    pub(super) fn check(&self, buildings: usize, citizens: usize) -> Check {
        let spots = (self.open.iter().map(|r| r.spot)).chain(self.declined.iter().map(|d| d.spot));
        ensure(
            self.open.windows(2).all(|w| w[0].id < w[1].id)
                && self.open.iter().all(|r| r.id < self.next_id)
                && spots.flatten().all(|(x, y)| x.is_finite() && y.is_finite()),
            "requests",
        )?;
        let standing = self.answered.iter().map(|a| &a.building);
        below(
            standing.chain(self.open.iter().filter_map(|r| r.full.as_ref())),
            buildings,
            "buildings asked for",
        )?;
        for a in &self.answered {
            below(a.asked.iter().chain(&a.been), citizens, "people who asked")?;
            ensure(
                a.asked.is_sorted() && a.been.is_sorted(),
                "people who asked",
            )?;
        }
        Ok(())
    }

    /// A town where nobody has asked for anything hashes as it did before they could.
    pub(super) fn hash_into(&self, mix: &mut impl FnMut(u64)) {
        if self.next_id == 0 {
            return;
        }
        let mut spot = |p: Option<Point>| {
            let (x, y) = p.unwrap_or((f32::MAX, f32::MAX));
            mix(u64::from(x.to_bits()) << 32 | u64::from(y.to_bits()));
        };
        for r in &self.open {
            spot(r.spot);
        }
        for d in &self.declined {
            spot(d.spot);
        }
        for r in &self.open {
            mix(u64::from(r.id) << 32 | u64::from(r.helped));
            mix(u64::from(r.count) << 16 | (r.ask as u64) << 8 | r.park as u64);
            mix(r.full.map_or(u64::MAX, u64::from));
        }
        for d in &self.declined {
            mix(d.until);
            mix(u64::from(d.helped) << 8 | d.ask as u64);
        }
        for a in &self.answered {
            mix(a.at);
            mix(u64::from(a.building) << 8 | a.ask as u64);
            (a.asked.iter().chain(&a.been)).for_each(|&c| mix(u64::from(c)));
        }
        mix(u64::from(self.next_id));
        mix(self.next_look);
        mix(self.quiet_until);
    }
}

impl World {
    /// Ticks in so many clock hours.
    fn hours_to_ticks(&self, hours: u64) -> u64 {
        self.secs_to_ticks((hours * 3600 / CLOCK_SECONDS_PER_SIM_SECOND) as f32)
    }

    /// Once an hour of the clock: whether those who asked still need it, and who else does.
    pub(super) fn tick_requests(&mut self) {
        let now = self.totals.tick;
        if now < self.requests.next_look {
            return;
        }
        self.requests.next_look = now + self.hours_to_ticks(LOOK_H);
        let (buildings, until) = (&self.buildings.active, self.hours_to_ticks(TOLD_UNTIL_H));
        // Once it has been told, a card still says so, but the oldest are let go of.
        let answered = &mut self.requests.answered;
        answered.retain(|a| buildings[a.building as usize]);
        if answered.len() > KEPT && now >= answered[0].at + until {
            answered.remove(0);
        }
        self.note_seats();
        self.look_at_schools(Ask::PrimarySchool);
        self.look_at_schools(Ask::HighSchool);
        self.look_at_parks();
    }

    fn look_at_schools(&mut self, ask: Ask) {
        let seekers = self.seekers(ask);
        let count = seekers.len() as u32;
        let old = self.requests.open.iter().position(|r| r.ask == ask);
        let now = self.totals.tick;
        self.requests
            .declined
            .retain(|d| d.ask != ask || d.until > now);
        if count < MIN_CHILDREN {
            if let Some(i) = old {
                self.requests.open.remove(i);
            }
            return;
        }
        if self.requests.declined.iter().any(|d| d.ask == ask) {
            return;
        }
        let spot = old.and_then(|i| self.requests.open[i].spot);
        let piece = Piece::School(ask.school().expect("a school"));
        let found = (spot.and_then(|p| self.still_fits(piece, p, &seekers)))
            .or_else(|| self.find_spots(ask, &seekers).into_iter().next());
        let full = self.full_school(&seekers, piece);
        let request = Request {
            id: old.map_or(self.requests.next_id, |i| self.requests.open[i].id),
            ask,
            park: ParkKind::Pocket,
            spot: found.as_ref().map(|f| f.at),
            count,
            helped: found.as_ref().map_or(0, |f| f.helped),
            full,
        };
        match old {
            Some(i) => self.requests.open[i] = request,
            None => self.open_request(request),
        }
    }

    fn look_at_parks(&mut self) {
        let seekers = self.seekers(Ask::Park);
        let now = self.totals.tick;
        let mut left = seekers;
        let mut open = std::mem::take(&mut self.requests.open);
        open.retain_mut(|r| {
            if r.ask != Ask::Park {
                return true;
            }
            // Someone else's road or house may have taken the spot.
            let here = r.spot.and_then(|p| self.still_fits(r.piece(), p, &left));
            let found = here.or_else(|| {
                let near = |at: Point| r.spot.is_some_and(|p| dist(p, at) < NEARBY_M);
                (self.find_spots(Ask::Park, &left).into_iter()).find(|f| near(f.at))
            });
            let Some(f) = found.filter(|f| f.helped * 2 >= MIN_WISH) else {
                return false;
            };
            (r.spot, r.park, r.count, r.helped) = (Some(f.at), f.park, f.helped, f.helped);
            let helped = self.helped(r.piece(), f.site, &left);
            left.drop_all(&helped);
            true
        });
        let wishes = open.iter().filter(|r| r.ask.is_wish()).count();
        self.requests.open = open;
        if wishes >= MOST_WISHES
            || now < self.requests.quiet_until
            || left.len() < MIN_WISH as usize
        {
            return;
        }
        let declined = &self.requests.declined;
        let fine = |f: &find::Found| {
            f.helped >= MIN_WISH
                && !(declined.iter()).any(|d| {
                    d.ask == Ask::Park
                        && d.spot.is_some_and(|p| dist(p, f.at) < NEARBY_M)
                        && f.helped < d.helped * AGAIN
                })
        };
        let Some(f) = self
            .find_spots(Ask::Park, &left)
            .into_iter()
            .find(|f| fine(f))
        else {
            return;
        };
        self.requests.quiet_until = now + self.hours_to_ticks(BETWEEN_WISHES_H);
        self.open_request(Request {
            id: self.requests.next_id,
            ask: Ask::Park,
            park: f.park,
            spot: Some(f.at),
            count: f.helped,
            helped: f.helped,
            full: None,
        });
    }

    fn open_request(&mut self, request: Request) {
        debug_assert_eq!(request.id, self.requests.next_id);
        self.requests.next_id += 1;
        self.requests.open.push(request);
    }

    /// Turns a request down for now.
    pub(super) fn not_now(&mut self, id: u32) -> bool {
        let Some(i) = self.requests.open.iter().position(|r| r.id == id) else {
            return false;
        };
        let r = self.requests.open.remove(i);
        let now = self.totals.tick;
        if r.ask.is_wish() {
            // The same people again: what they are told now is what counts.
            let near = |d: &Declined| {
                d.ask == r.ask && (d.spot.zip(r.spot)).is_some_and(|(a, b)| dist(a, b) < NEARBY_M)
            };
            self.requests.declined.retain(|d| !near(d));
            self.requests.quiet_until = now + self.hours_to_ticks(AFTER_ANSWER_H);
        }
        self.requests.declined.push(Declined {
            ask: r.ask,
            spot: r.spot,
            helped: r.helped,
            until: now + self.hours_to_ticks(SHORTAGE_AGAIN_H),
        });
        true
    }

    /// Before `piece` goes up at `at`: the people it would help, and those who would still go without,
    /// if anyone asked for one.
    pub(super) fn who_asked(&self, piece: Piece, at: Footprint) -> Option<[Seekers; 2]> {
        let ask = piece.ask();
        if !self.requests.open.iter().any(|r| r.ask == ask) {
            return None;
        }
        let seekers = self.seekers(ask);
        let helped = self.helped(piece, at, &seekers);
        Some(seekers.split(&helped))
    }

    /// `building` went up, however the player came to build it: every request it leaves fewer than half
    /// of the people for is answered.
    pub(super) fn answer_requests(
        &mut self,
        piece: Piece,
        building: BuildingId,
        who: Option<[Seekers; 2]>,
    ) {
        let Some([people, rest]) = who else { return };
        let ask = piece.ask();
        let now = self.totals.tick;
        let mut open = std::mem::take(&mut self.requests.open);
        let before = open.len();
        open.retain(|r| {
            if r.ask != ask {
                return true;
            }
            match r.spot.and_then(|p| self.piece_site(r.piece(), p)) {
                Some(site) => self.helped(r.piece(), site, &rest).len() * 2 >= r.helped as usize,
                None => rest.len() * 2 >= r.count as usize,
            }
        });
        let answered = open.len() < before;
        self.requests.open = open;
        if !answered {
            return;
        }
        if ask.is_wish() {
            self.requests.quiet_until = now + self.hours_to_ticks(AFTER_ANSWER_H);
        }
        self.requests.answered.push(Answered {
            building,
            ask,
            at: now,
            asked: people.ids(),
            been: Vec::new(),
        });
    }

    /// Citizen `c` has got to where they were going.
    pub(super) fn note_visit(&mut self, c: CitizenId) {
        let here = self.citizens.location[c as usize];
        for a in &mut self.requests.answered {
            if a.building == here && a.ask == Ask::Park {
                a.note(c);
            }
        }
    }

    /// Children who asked and have a seat in the school built for them. They finish it, so it is noted.
    fn note_seats(&mut self) {
        for k in 0..self.requests.answered.len() {
            let a = &self.requests.answered[k];
            if a.ask == Ask::Park {
                continue;
            }
            let seated: Vec<CitizenId> = (a.asked.iter().copied())
                .filter(|&c| self.school_building(c) == Some(a.building))
                .collect();
            for c in seated {
                self.requests.answered[k].note(c);
            }
        }
    }
}
