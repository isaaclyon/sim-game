//! Areas that go on by themselves (ADR 0121).

use super::steady::RESERVE;
use super::tests::{M, answer, grow, outline, town, view};
use super::*;
use crate::power::PlantKind;
use crate::rng::Rng;
use crate::road::RoadClass;
use crate::world::{Era, SchoolKind};
use crate::{Command, World};

const STREET: RoadClass = RoadClass::Street;

fn road(w: &mut World, a: Point, b: Point) -> bool {
    w.apply(Command::BuildRoad {
        ax: a.0,
        ay: a.1,
        bx: b.0,
        by: b.1,
        class: STREET,
    })
}

fn served() -> World {
    steady_town(true)
}

/// A town with power, maybe a school, and one steady area.
fn steady_town(school: bool) -> World {
    let mut w = town(Era::Town).with_construction();
    // Well away, for the air.
    let y = M - 240.0;
    assert!(road(
        &mut w,
        (M - 1100.0, M - 200.0),
        (M - 300.0, M - 200.0)
    ));
    let (kind, x) = (PlantKind::Coal, M - 1050.0);
    assert!(w.apply(Command::PlacePlant { kind, x, y }));
    let (kind, x) = (SchoolKind::Primary, M + 200.0);
    assert!(!school || w.apply(Command::PlaceSchool { kind, x, y }));
    assert!(grow(&mut w, QuarterKind::Neighborhood, 2));
    steady(&mut w, true);
    w
}

fn steady(w: &mut World, steady: bool) {
    let area = view(w).id;
    assert!(w.apply(Command::LetGrow { area, steady }));
}

fn hours(w: &mut World, hours: u64) {
    for _ in 0..w.minutes_to_ticks(60) * hours {
        w.tick();
    }
}

#[test]
fn a_steady_area_builds_without_asking_and_makes_no_step() {
    let mut w = served();
    assert!(road(&mut w, (M - 290.0, M - 200.0), (M - 290.0, M - 300.0)));
    assert!(w.apply(Command::Undo));
    let (steps, done) = (w.history().len(), view(&w).done);
    hours(&mut w, 8);
    let v = view(&w);
    let [today, _] = v.steady.expect("still steady");
    assert!(v.done >= done + 2 && today.blocks == v.done && today.cost > 0);
    assert!(v.proposal.is_none(), "nothing to answer");
    assert_eq!(w.history().len(), steps, "and the redo is still there");
    assert!(w.apply(Command::Redo));
    hours(&mut w, 24);
    let [_, yesterday] = view(&w).steady.unwrap();
    assert!(yesterday.blocks >= today.blocks);
    let mut copy = World::load(&w.save().unwrap()).unwrap();
    hours(&mut w, 5);
    hours(&mut copy, 5);
    assert_eq!(copy.state_hash(), w.state_hash());
    steady(&mut w, false);
    assert!(view(&w).steady.is_none());
}

#[test]
fn it_asks_when_the_town_could_not_serve_or_pay_for_the_next_block() {
    let mut w = served();
    w.treasury.balance = RESERVE;
    hours(&mut w, 1);
    w.treasury.balance = RESERVE;
    let v = view(&w);
    let p = v.proposal.expect("it asks");
    assert!(v.done == 0 && !p.leaves_reserve && p.affordable && p.strain == 0);
    assert!(answer(&mut w, Answer::Yes), "the player may still say yes");
    w.treasury.balance = 1_000_000;
    assert!(w.apply(Command::KeepReserve { dollars: 0 }));
    assert!(!w.apply(Command::KeepReserve { dollars: -1 }));
    hours(&mut w, 30);
    assert!(view(&w).done > 2, "it goes on once there is money");

    // Without a school it stops before there are many children nobody can teach.
    let mut w = steady_town(false);
    for _ in 0..48 {
        hours(&mut w, 1);
        if view(&w).proposal.is_some() {
            break;
        }
    }
    let p = view(&w).proposal.expect("it asks");
    assert!(p.strain & Strain::Seats as u8 != 0);
}

#[test]
fn two_areas_do_not_count_on_the_same_spare_power() {
    let mut w = town(Era::Village);
    assert!(grow(&mut w, QuarterKind::Neighborhood, 2));
    let strain = |w: &World| view(w).proposal.expect("it asks").strain;
    assert_eq!(strain(&w), 0);
    // No plant stands. Zoned lots that are still empty take all the starting power there is.
    let mut area = w.growth.areas.remove(0);
    for _ in 0..12 {
        area.proposal = w.next_phase(&area, |_| 1).ok();
        assert!(w.build_phase(&mut area));
    }
    area.proposal = w.next_phase(&area, |_| 1).ok();
    w.growth.areas.push(area);
    w.reconcile_buildings();
    assert!(strain(&w) & Strain::Power as u8 != 0);
}

#[test]
fn taking_a_street_away_makes_the_area_ask_again() {
    let mut w = served();
    hours(&mut w, 8);
    let inside = |w: &World| {
        w.roads
            .active_roads()
            .map(|r| w.roads.shape(r).point(0.5))
            .filter(|p| poly::contains(&outline(), *p))
            .collect::<Vec<_>>()
    };
    let streets = inside(&w);
    let (x, y) = streets[0];
    assert!(w.apply(Command::DeleteRoad { x, y }));
    assert!(w.growth_areas().iter().all(|a| a.steady.is_none()));
    hours(&mut w, 12);
    assert_eq!(inside(&w).len(), streets.len() - 1, "not put back unasked");
}

#[test]
fn every_step_of_the_player_can_be_undone_and_redone_among_what_developers_built() {
    for seed in 0..12 {
        let mut rng = Rng::new(seed);
        let mut w = served();
        let mut steps = 0;
        for _ in 0..14 {
            let at = |rng: &mut Rng| {
                let p = |rng: &mut Rng| M - 260.0 + rng.unit() * 480.0;
                (p(rng), p(rng))
            };
            let (a, b) = (at(&mut rng), at(&mut rng));
            match rng.below(5) {
                0 => drop(w.apply(Command::DeleteRoad { x: a.0, y: a.1 })),
                1 => drop(w.apply(Command::PlaceStation { x: a.0, y: a.1 })),
                2 => drop(w.apply(Command::Undo)),
                _ => drop(road(&mut w, a, b)),
            }
            if let Some(v) = w.growth_areas().pop()
                && v.steady.is_none()
            {
                steady(&mut w, true);
            }
            hours(&mut w, 3);
            steps = steps.max(w.history().len().0);
        }
        assert!(steps > 2, "seed {seed}");
        while w.history().len().0 > 0 {
            assert!(w.apply(Command::Undo), "seed {seed}: {:?}", w.history());
            if rng.unit() < 0.5 {
                hours(&mut w, 2);
            }
        }
        while w.history().len().1 > 0 {
            assert!(w.apply(Command::Redo), "seed {seed}: {:?}", w.history());
        }
    }
}

#[test]
fn lots_nothing_fits_on_do_not_hold_up_an_area() {
    let log = "sim-game command log 1\nseed 22\nmap 30 30\n0 unlock\n0 road 700 700 1500 700 street\n\
               0 plant 690 690 coal\n0 school 1450 690 primary\n\
               0 grow neighborhood 3 760 706 1240 706 1260 1060 1000 1120 760 1040\n\
               0 grow industrial-park 9 1300 706 1490 706 1490 1000 1300 1000\n\
               0 let-grow 0 steady\n0 let-grow 1 steady\nend 10\n";
    let mut w = crate::replay::CommandLog::parse(log).unwrap().replay();
    hours(&mut w, 60);
    let never = (w.lots.active_lots())
        .filter(|&l| w.buildings.on_lot(l).is_none() && !w.buildings.to_come(l));
    assert!(never.count() > 3);
    assert!(w.growth_areas().is_empty(), "both are built");
}
