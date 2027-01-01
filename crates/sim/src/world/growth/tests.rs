use super::*;
use crate::land::MapKind;
use crate::road::RoadClass;
use crate::world::Era;
use crate::{Command, Config, World};

const M: f32 = 1500.0;

fn town(era: Era) -> World {
    let mut w = World::on_map(MapKind::Flat, Config::default(), 30, 30).with_era(era);
    w.treasury.balance = 100_000_000;
    assert!(w.apply(Command::BuildRoad {
        ax: M - 300.0,
        ay: M - 200.0,
        bx: M + 300.0,
        by: M - 200.0,
        class: RoadClass::Street,
    }));
    w
}

fn outline() -> Vec<Point> {
    vec![
        (M - 240.0, M - 195.0),
        (M + 200.0, M - 195.0),
        (M + 250.0, M + 100.0),
        (M, M + 220.0),
        (M - 250.0, M + 150.0),
    ]
}

fn kinds() -> impl Iterator<Item = QuarterKind> {
    (QuarterKind::ALL.into_iter()).filter(|&k| k != QuarterKind::Waterfront)
}

fn grow(w: &mut World, kind: QuarterKind, seed: u32) -> bool {
    w.apply(Command::GrowArea {
        kind,
        outline: outline(),
        seed,
    })
}

/// Metres of street, and the ground of each zone in cells.
fn made(w: &World) -> (f32, Vec<usize>) {
    let length = (w.roads.active_roads())
        .filter_map(|r| w.roads.shape(r).lengths().last().copied())
        .sum();
    let mut zones = vec![0; 32];
    for &z in &w.zones.cells {
        zones[usize::from(z)] += 1;
    }
    zones[0] = 0;
    (length, zones)
}

/// Says yes to everything, whether the town wants it or not.
fn build_all(w: &mut World) -> usize {
    let mut phases = 0;
    while let Some(mut area) = w.growth.areas.pop() {
        w.refresh_blocks();
        match w.next_phase(&area, |_| 1) {
            Ok(p) => {
                area.proposal = Some(p);
                assert!(w.build_phase(&mut area));
                phases += 1;
                if !area.finished() {
                    w.growth.areas.push(area);
                }
            }
            Err(why) => panic!("stuck after {phases} phases: {why:?}"),
        }
    }
    phases
}

#[test]
fn an_area_built_bit_by_bit_is_the_quarter_laid_out_at_once() {
    for (kind, seed) in kinds().zip(1..) {
        let mut whole = town(Era::Town);
        assert!(whole.apply(Command::LayOut {
            kind,
            outline: outline(),
            seed,
        }));
        let mut w = town(Era::Town);
        assert!(grow(&mut w, kind, seed), "{kind:?}");
        let phases = build_all(&mut w);
        let ((a, za), (b, zb)) = (made(&whole), made(&w));
        assert!((a - b).abs() < 2.0, "{kind:?}: {a} m, {b} m");
        assert_eq!(za, zb, "{kind:?}");
        assert!(phases >= 8, "{kind:?} in {phases}");
    }
}

fn view(w: &World) -> AreaView {
    w.growth_areas().pop().expect("an area")
}

fn answer(w: &mut World, answer: Answer) -> bool {
    let AreaView { id, phase, .. } = view(w);
    w.apply(Command::AnswerArea {
        area: id,
        phase,
        answer,
    })
}

#[test]
fn a_village_grows_as_the_player_says_yes() {
    let mut w = town(Era::Village).with_construction();
    assert!(grow(&mut w, QuarterKind::Neighborhood, 2));
    let first = view(&w).proposal.expect("asked at once");
    assert!(first.reason == phase::Reason::Homes && first.wanted > 0 && first.lots > 0);
    let (mut yes, mut most) = (0, 0);
    let hour = w.minutes_to_ticks(60);
    for h in 0..24 * 6 {
        if view(&w).proposal.is_some() {
            let money = w.money().balance;
            let cost = view(&w).proposal.unwrap().cost;
            assert!(answer(&mut w, Answer::Yes));
            assert_eq!(w.money().balance, money - cost);
            assert!(w.buildings.active_buildings().count() >= most, "took a house");
            yes += 1;
            println!("hour {h}: yes {yes}, population {}", w.stats().population);
        }
        for _ in 0..hour {
            w.tick();
        }
        most = w.buildings.active_buildings().count();
    }
    println!("{yes}, {most} buildings, {:?} {:?}", view(&w).wait, view(&w).done);
    assert!(yes >= 3 && most >= 20);
}

#[test]
fn the_plan_goes_round_what_the_player_builds() {
    let mut w = town(Era::Town);
    assert!(grow(&mut w, QuarterKind::TownhouseRows, 1));
    assert!(answer(&mut w, Answer::Yes));
    let (phase, before) = (view(&w).phase, view(&w).roads);
    assert!(w.apply(Command::BuildRoad {
        ax: M + 120.0,
        ay: M - 200.0,
        bx: M - 60.0,
        by: M + 260.0,
        class: RoadClass::Main,
    }));
    let after = view(&w);
    assert!(after.phase > phase && after.roads != before);
    assert!(w.apply(Command::PlaceStation {
        x: M - 200.0,
        y: M - 190.0
    }));
    build_all(&mut w);
    assert_eq!(w.fire.active_stations().count(), 1);
    let parts = w.roads.walk_components();
    let on: std::collections::BTreeSet<u32> = (w.roads.active_roads())
        .map(|r| parts[w.roads.road_ends(r).0 as usize])
        .collect();
    assert_eq!(on.len(), 1, "in one piece");
}

#[test]
fn a_proposal_can_wait_be_undone_or_be_given_up() {
    let mut w = town(Era::Town);
    assert!(grow(&mut w, QuarterKind::OldTown, 4));
    let asked = view(&w);
    assert!(answer(&mut w, Answer::Later));
    assert!(view(&w).proposal.is_none() && view(&w).wait == Wait::Pause);
    // The card on screen was about a proposal that is no longer made.
    assert!(!w.apply(Command::AnswerArea {
        area: asked.id,
        phase: asked.phase,
        answer: Answer::Yes
    }));
    for _ in 0..=w.minutes_to_ticks(AFTER_NO_MIN) {
        w.tick();
    }
    assert!(view(&w).proposal.is_some());
    let (roads, money) = (made(&w), w.money().balance);
    assert!(answer(&mut w, Answer::Yes));
    assert!(w.apply(Command::Undo));
    assert_eq!((made(&w), w.money().balance), (roads, money));
    let mut w = World::load(&w.save().unwrap()).unwrap();
    assert_eq!(view(&w).blocks, asked.blocks);
    assert!(answer(&mut w, Answer::Drop) && w.growth_areas().is_empty());
}

#[test]
fn an_area_needs_a_street_to_start_from_and_land_of_its_own() {
    let mut w = town(Era::Town);
    let far: Vec<Point> = outline().iter().map(|p| (p.0, p.1 + 700.0)).collect();
    let why = |w: &World, o: &[Point]| w.quarter_draft(QuarterKind::OldTown, o, 1).growth;
    assert_eq!(why(&w, &far), Some(QuarterRefusal::Apart));
    assert_eq!(why(&w, &outline()), None);
    assert!(grow(&mut w, QuarterKind::OldTown, 1));
    assert_eq!(why(&w, &outline()), Some(QuarterRefusal::Taken));
    assert!(!grow(&mut w, QuarterKind::OldTown, 1));
}
