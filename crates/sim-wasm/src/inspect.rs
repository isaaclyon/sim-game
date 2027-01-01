//! The inspector's answers (ADR 0022, 0029): type conversion only, like the rest of this crate.

use sim::world::{Errand, Leg, Place, Trade};
use wasm_bindgen::prelude::*;

use crate::Sim;
use crate::budget::BudgetView;

/// One citizen's details for the inspector (ADR 0022); see `World::citizen_info`. Places are
/// building IDs with their original use as a zone byte; `None` when absent or removed.
/// `activity` is 0 = home, 1 = work, 2 = shop, 3 = school (a child's school day), 4 = school run (an
/// adult driving children to or from school; ADR 0055), 5 = a worker's break (ADR 0081).
#[wasm_bindgen(getter_with_clone)]
pub struct CitizenView {
    pub name: String,
    pub resident: bool,
    pub home: Option<u32>,
    pub home_zone: Option<u8>,
    pub job: Option<u32>,
    pub job_zone: Option<u8>,
    pub activity: u8,
    pub location: Option<u32>,
    pub location_zone: Option<u8>,
    pub destination: Option<u32>,
    pub destination_zone: Option<u8>,
    pub agent: Option<u32>,
    pub driving: bool,
    pub on_foot: bool,
    /// Going by bike (ADR 0070).
    pub cycling: bool,
    /// Age in years; a child until 18 (ADR 0054).
    pub age: u32,
    /// A child, who lives at home.
    pub child: bool,
    /// An adult who came of age in town.
    pub grew_up: bool,
    /// A grown child still living with their family, looking for a home of their own.
    pub wants_home: bool,
    /// Mood 0 to 100 (ADR 0058); 0 once they have left town.
    pub mood: u8,
    /// `sim::world::Complaint` codes, in code order.
    pub complaints: Vec<u8>,
    /// Clock minutes the last trip to work took; 0 = none yet or no job.
    pub commute: u32,
    /// `sim::citizen::Education`: 0 = none, 1 = primary, 2 = high school, 3 = university.
    pub education: u8,
    /// The school a child holds a seat at.
    pub school: Option<u32>,
    pub school_zone: Option<u8>,
    /// A child in an adult's car on a lift; `destination` is where the car takes them.
    pub riding: bool,
    /// A trip by bus (ADR 0069): 0 = none, 1 = walking to the stop, 2 = waiting, 3 = aboard; and
    /// its line.
    pub bus: u8,
    pub bus_line: u32,
    /// `sim::world::Way` they reckoned to be quicker than by going as they do (ADR 0072): 1 =
    /// walking, 2 = cycling, 3 = driving, 0 = nothing to say.
    pub quicker_than: u8,
    pub priced_out: bool,
    /// Share of the trip under way behind them, 0 to 1, and clock minutes left on a clear road;
    /// undefined before it sets off (ADR 0061).
    pub trip_done: Option<f32>,
    pub trip_minutes: Option<u32>,
}

/// Sim-owned counts for one standing building; no attendance or visitor counts.
#[wasm_bindgen]
#[derive(Clone, Copy)]
pub struct BuildingView {
    pub building: u32,
    pub zone: u8,
    pub capacity: u32,
    pub occupied: u32,
    /// Jobs and workers; the shops' under flats (ADR 0067), 0 for other homes.
    pub jobs: u32,
    pub workers: u32,
    /// People from outside in more of the jobs (ADR 0106).
    pub commuters: u32,
    pub closing: bool,
    /// Percent built and clock minutes until it opens; `None` once it has (ADR 0117).
    pub works_done: Option<u32>,
    pub works_left: Option<u32>,
    pub powered: bool,
    /// Has water, or is low density and does not need it (ADR 0052).
    pub watered: bool,
    /// A school's seats and seats taken (ADR 0055); `None` for anything else.
    pub seats: Option<u32>,
    pub park: Option<u8>,
    /// People at a public space now.
    pub visitors: Option<u32>,
    /// For a beach, whether today is warm enough to draw people.
    pub warm: Option<bool>,
    pub pupils: Option<u32>,
    /// Taxes in cents per clock hour, and how many adults or filled jobs pay them (ADR 0060).
    pub tax_cents: u32,
    pub payers: u32,
    /// A home's land value, 0 to 255, and its `sim::world::SITE_*` bits.
    pub land: Option<u8>,
    pub condition: Option<u8>,
    pub site: Option<u16>,
    /// The zone value of what could replace a home and its `Hold` code, 0 = about to (ADR 0109).
    pub next: Option<u8>,
    pub hold: Option<u8>,
    /// A school's budget (ADR 0056); `None` for anything else.
    pub budget: Option<BudgetView>,
}

#[wasm_bindgen]
impl Sim {
    pub fn building_info(&self, id: u32) -> Option<BuildingView> {
        let b = self.world.building_info(id)?;
        let school = self.world.school_info(id);
        let outlook = self.world.outlook(id);
        Some(BuildingView {
            building: b.building,
            zone: b.zone as u8,
            capacity: b.capacity,
            occupied: b.occupied,
            jobs: b.jobs,
            workers: b.workers,
            commuters: b.commuters,
            closing: b.closing,
            works_done: b.works.map(|w| w.0),
            works_left: b.works.map(|w| w.1),
            powered: self.world.building_powered(id),
            watered: self.world.building_watered(id),
            seats: school.map(|s| s.seats),
            park: self.world.park_kind(id).map(|k| k as u8),
            visitors: self.world.park_kind(id).map(|_| self.world.visitors(id)),
            warm: (self.world.park_kind(id) == Some(sim::world::ParkKind::Beach))
                .then(|| self.world.warm_today()),
            pupils: school.map(|s| s.pupils),
            tax_cents: b.tax_cents,
            payers: b.payers,
            condition: b.condition.map(|c| c as u8),
            land: b.land.map(|l| l.0),
            site: b.land.map(|l| l.1),
            next: outlook.map(|o| o.next as u8),
            hold: outlook.map(|o| o.hold.map_or(0, |h| h as u8)),
            budget: self.world.school_budget(id).map(BudgetView::from),
        })
    }

    /// Citizen IDs of up to `max` residents of a home, or workers of anything else; see
    /// `World::building_people`.
    pub fn building_people(&self, id: u32, max: u32) -> Vec<u32> {
        self.world.building_people(id, max as usize)
    }

    /// `[x, y]` per outline point of the ground building `id` stands on, not closed.
    pub fn building_ground(&self, id: u32) -> Vec<f32> {
        let ring = self.world.building_ground(id);
        ring.into_iter().flat_map(|p| [p.0, p.1]).collect()
    }

    /// The resident who owns vehicle slot `agent`; `None` for synthetic or unknown slots.
    pub fn citizen_of_agent(&self, agent: u32) -> Option<u32> {
        self.world.citizen_of_agent(agent)
    }

    /// Read-only details of citizen `id`, or `None` for an unknown ID.
    pub fn citizen_info(&self, id: u32) -> Option<CitizenView> {
        let c = self.world.citizen_info(id)?;
        let split = |p: Option<Place>| (p.map(|p| p.building), p.map(|p| p.zone as u8));
        let (home, home_zone) = split(c.home);
        let (job, job_zone) = split(c.job);
        let (location, location_zone) = split(c.location);
        let (destination, destination_zone) = split(c.destination);
        let (school, school_zone) = split(c.school);
        Some(CitizenView {
            name: c.name,
            resident: c.resident,
            home,
            home_zone,
            job,
            job_zone,
            activity: c.activity as u8,
            location,
            location_zone,
            destination,
            destination_zone,
            agent: c.agent,
            driving: c.driving,
            on_foot: c.on_foot,
            cycling: c.cycling,
            age: c.age,
            child: c.child,
            grew_up: c.grew_up,
            wants_home: c.wants_home,
            mood: c.mood,
            complaints: c.complaints.iter().map(|&k| k as u8).collect(),
            commute: c.commute,
            education: c.education as u8,
            school,
            school_zone,
            riding: c.riding,
            bus: c.bus.map_or(0, |b| b.0 as u8),
            bus_line: c.bus.map_or(0, |b| b.1),
            priced_out: c.priced_out,
            quicker_than: c.quicker_than.map_or(0, |w| w as u8),
            trip_done: c.trip.map(|t| t.done),
            trip_minutes: c.trip.map(|t| t.minutes_left),
        })
    }
}

/// A car of the road from outside (ADR 0104): `errand` 1 = a family moving in, 2 = people leaving
/// town, 3 = only passing through, 4 = having a look, 5 = coming to work in town, 6 = going home
/// from it, 7 = carrying goods (ADR 0106). `home` is where a family is bound, or the workplace.
#[wasm_bindgen]
pub struct OutsiderView {
    pub errand: u8,
    pub home: Option<u32>,
    pub home_zone: Option<u8>,
    pub truck: bool,
    /// How far a truck's load is, 0 to 4 as `sim::world::Leg`, and between which buildings.
    pub leg: Option<u8>,
    pub maker: Option<u32>,
    pub maker_zone: Option<u8>,
    pub shop: Option<u32>,
    pub shop_zone: Option<u8>,
    pub trip_done: Option<f32>,
    pub trip_minutes: Option<u32>,
}

#[wasm_bindgen]
impl Sim {
    /// `[sells, partner, coming, short]` of building `id` (`sim::world::Goods`); empty without goods.
    pub fn building_goods(&self, id: u32) -> Vec<u8> {
        let goods = self.world.goods_at(id).into_iter();
        goods
            .flat_map(|g| {
                let sells = g.trade == Trade::Sells;
                [sells as u8, g.partner as u8, g.coming as u8, g.short as u8]
            })
            .collect()
    }

    /// `[score, on_foot, driving, corner, stop]` of the place of shop `id` (`sim::world::Footfall`); empty for
    /// anything else.
    pub fn building_footfall(&self, id: u32) -> Vec<f32> {
        (self.world.shop_footfall(id).into_iter())
            .flat_map(|f| {
                let (corner, stop) = (f32::from(f.corner), f32::from(f.stop));
                [f.score, f.on_foot as f32, f.driving as f32, corner, stop]
            })
            .collect()
    }

    /// What car `agent` is doing on the road from outside; `None` for any other.
    pub fn outsider_info(&self, agent: u32) -> Option<OutsiderView> {
        let info = self.world.outsider_info(agent)?;
        let (maker, shop): (Option<Place>, Option<Place>) = info
            .load
            .map_or((None, None), |(_, maker, shop)| (maker, shop));
        Some(OutsiderView {
            errand: match info.errand {
                Errand::None => return None,
                Errand::MovingIn(_) => 1,
                Errand::MovingOut => 2,
                Errand::PassingThrough => 3,
                Errand::Looking => 4,
                Errand::ToWork(_) => 5,
                Errand::FromWork(_) => 6,
                Errand::Truck(_) => 7,
            },
            truck: info.truck,
            leg: info.load.as_ref().map(|l| match l.0 {
                Leg::Fetching => 0,
                Leg::Loading(_) => 1,
                Leg::Bringing => 2,
                Leg::Unloading(_) => 3,
                Leg::Leaving => 4,
            }),
            maker: maker.map(|p| p.building),
            maker_zone: maker.map(|p| p.zone as u8),
            shop: shop.map(|p| p.building),
            shop_zone: shop.map(|p| p.zone as u8),
            home: info.home.as_ref().map(|p| p.building),
            home_zone: info.home.as_ref().map(|p| p.zone as u8),
            trip_done: info.trip.map(|t| t.done),
            trip_minutes: info.trip.map(|t| t.minutes_left),
        })
    }
}
