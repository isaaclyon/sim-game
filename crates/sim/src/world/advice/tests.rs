use super::*;
use crate::power::PlantKind;
use crate::rng::Rng;
use crate::road::RoadNetwork;
use crate::{Command, Config, Zone};

/// `blocks` blocks of houses in a row, 120 m each, grown for a while.
fn town(blocks: u32) -> World {
    let mut w = World::new(
        Config {
            ignore_demand: true,
            ..Config::default()
        },
        RoadNetwork::generate_lattice(blocks + 1, 2, 120.0),
        Rng::new(3),
    );
    w.treasury.balance = 1_000_000;
    for i in 0..blocks {
        assert!(w.apply(Command::FillBlock {
            x: 60.0 + 120.0 * i as f32,
            y: 60.0,
            zone: Zone::ResidentialLow,
        }));
    }
    advance(&mut w, 4_000);
    w
}

fn advance(w: &mut World, ticks: u32) {
    for _ in 0..ticks {
        w.tick();
    }
}

fn sign(w: &World, need: Need) -> Option<Advice> {
    w.advice().into_iter().find(|a| a.need == need)
}

#[test]
fn an_empty_city_needs_no_signs() {
    let w = World::empty(Config::default(), 20, 20);
    assert_eq!(w.advice(), []);
}

#[test]
fn homes_without_a_shop_get_a_sign_among_them_that_a_shop_takes_down() {
    let mut w = town(4);
    let people = w.stats().population;
    let shops = sign(&w, Need::Shops).expect("nobody has a shop");
    assert_eq!(shops.count, people);
    assert!(shops.here > 0 && shops.here <= shops.count);
    let (x, y) = shops.at.unwrap();
    assert!((0.0..=480.0).contains(&x) && (0.0..=120.0).contains(&y));
    // Shops take over the second block; most people can walk there.
    assert!(w.apply(Command::FillBlock {
        x: 180.0,
        y: 60.0,
        zone: Zone::CommercialLow,
    }));
    advance(&mut w, 12_000);
    let left = sign(&w, Need::Shops).map_or(0, |a| a.count);
    assert!(left < people / 2, "{left} of {people} still without");
}

#[test]
fn shop_warning_follows_each_person_and_the_streets_that_join_them() {
    let mut w = town(8);
    assert!(w.apply(Command::FillBlock {
        x: 60.0,
        y: 60.0,
        zone: Zone::CommercialLow,
    }));
    advance(&mut w, 12_000);
    // Even the far block is within a kilometre, well beyond the land-value bonus.
    w.citizens.walk_limit.fill(1_000.0);
    assert!(sign(&w, Need::Shops).is_none());
    // Limit one person per distant household, leaving their neighbours in reach.
    let mut short = 0;
    for (i, members) in w.households.members.iter().enumerate() {
        if w.households.active[i] && w.building_front(w.home_building(members[0])).0 > 240.0 {
            w.citizens.walk_limit[members[0] as usize] = 1.0;
            short += 1;
        }
    }
    assert!(short < w.stats().population);
    assert_eq!(sign(&w, Need::Shops).unwrap().count, short);
    // A generous limit cannot cross a break in both streets.
    w.citizens.walk_limit.fill(1_000.0);
    for y in [0.0, 120.0] {
        assert!(w.apply(Command::DeleteRoad { x: 300.0, y }));
    }
    assert!(sign(&w, Need::Shops).is_some());
}

#[test]
fn children_without_a_seat_are_counted_by_the_school_they_need() {
    let w = town(8);
    let s = w.stats();
    let of = |need| sign(&w, need).map_or(0, |a| a.count);
    let (primary, high) = (of(Need::PrimarySchool), of(Need::HighSchool));
    assert!(primary + high <= s.education.unschooled);
    assert!(primary >= MIN_CHILDREN || high >= MIN_CHILDREN, "{s:?}");
}

#[test]
fn a_blackout_is_the_first_sign_and_points_at_the_dark_buildings() {
    let mut w = town(4);
    w.cfg.ignore_demand = false;
    assert!(w.apply(Command::PlacePlant {
        kind: PlantKind::Wind,
        x: 900.0,
        y: 900.0,
    }));
    let unpowered = w.power_stats().unpowered;
    assert!(unpowered > 0, "starter power covers only a hamlet");
    let first = w.advice()[0];
    assert_eq!((first.need, first.count), (Need::Power, unpowered));
    assert!(first.at.is_some());
}

#[test]
fn asking_changes_nothing_and_packs_five_floats_a_sign() {
    let w = town(3);
    let hash = w.state_hash();
    let mut out = Vec::new();
    w.write_advice(&mut out);
    assert_eq!(out.len(), w.advice().len() * ADVICE_STRIDE);
    assert_eq!(w.state_hash(), hash);
}
