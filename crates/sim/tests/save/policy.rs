//! Real saves from before what the council governs.

use super::*;

/// Written by 49c8e7d on main, before parking and parking requirements (ADR 0097).
#[test]
fn town_before_parking() {
    let mut w = World::load(include_bytes!("v31.city")).unwrap();
    advance(&mut w, 20);
    let copy = World::load(&w.save().unwrap()).unwrap();
    assert_eq!(copy.state_hash(), w.state_hash());
}

/// Written by 749ab05 on main, before the council (ADR 0098): three bus stops, fees and requirements
/// of its own. Buses stay free there, and nothing has been decided yet.
#[test]
fn town_before_the_council() {
    use sim::world::{Fare, Policy};
    let mut w = World::load(include_bytes!("v32.city")).unwrap();
    assert_eq!(w.stats().population, 1537);
    assert_eq!((w.fare(), w.decisions_left()), (Fare::Free, 2));
    assert_eq!(
        w.policy(Policy::ParkingFees).level,
        None,
        "a mix of its own"
    );
    assert!(w.apply(Command::Enact {
        policy: Policy::BusFares,
        level: 1
    }));
    advance(&mut w, 20);
    let copy = World::load(&w.save().unwrap()).unwrap();
    assert_eq!(copy.fare(), Fare::Standard);
    assert_eq!(copy.state_hash(), w.state_hash());
}

/// Written by efddefc on policy, before districts (ADR 0099): an $8 fare, decided on the first day.
#[test]
fn town_before_districts() {
    use sim::world::{DistrictPolicy, Fare};
    let mut w = World::load(include_bytes!("v33.city")).unwrap();
    assert_eq!(w.stats().population, 1327);
    assert_eq!((w.fare(), w.decisions_left()), (Fare::Standard, 1));
    assert!(w.districts().is_empty());
    let path = vec![(170.0, 50.0), (290.0, 50.0), (290.0, 170.0), (170.0, 170.0)];
    assert!(w.apply(Command::DrawDistrict { erase: false, path }));
    assert!(w.apply(Command::EnactIn {
        district: 1,
        policy: DistrictPolicy::CalmStreets,
        level: 1,
    }));
    let streets = |w: &World| {
        let mut out = Vec::new();
        w.write_district_streets(&mut out);
        out
    };
    let calm = streets(&w);
    assert!(!calm.is_empty() && calm.chunks(5).all(|s| s[4] == 1.0));
    advance(&mut w, 20);
    let copy = World::load(&w.save().unwrap()).unwrap();
    assert_eq!(streets(&copy), calm);
    assert_eq!(copy.districts(), w.districts());
    assert_eq!(copy.state_hash(), w.state_hash());
}

/// Written by f7cbb8a on main, before climates (ADR 0102): the town above with its calm district.
/// It loads temperate, with nothing else changed.
#[test]
fn town_before_climates() {
    let old = include_bytes!("v34.city");
    let mut w = World::load(old).unwrap();
    assert_eq!(w.stats().population, 1331);
    assert_eq!(w.land.climate(), sim::land::Climate::TEMPERATE);
    assert!(!w.districts().is_empty());
    let new = w.save().unwrap();
    assert_eq!(new.len(), old.len() + 3, "only the climate is added");
    advance(&mut w, 20);
    let copy = World::load(&w.save().unwrap()).unwrap();
    assert_eq!(copy.land.climate(), w.land.climate());
    assert_eq!(copy.districts(), w.districts());
    assert_eq!(copy.state_hash(), w.state_hash());
}
