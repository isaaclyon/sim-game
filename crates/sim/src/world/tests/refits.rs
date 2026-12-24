//! Changing every road built to one class at once (ADR 0096).

use super::avenues::define;
use super::*;
use crate::road::{Layout, RoadClass};

/// A street with sidewalks this wide, decimetres; the side with the wider one is the right.
fn walks(left: u8, right: u8) -> [[u8; 3]; 4] {
    [[6, 0, left], [0, 1, 30], [0, 0, 30], [6, 0, right]]
}

fn layout(strips: &[[u8; 3]]) -> Layout {
    Layout::from_flat(true, strips.as_flattened()).unwrap()
}

/// A lattice of roads built to a design, with houses along them, and that design.
fn town() -> (World, RoadClass) {
    let net = RoadNetwork::generate_lattice(4, 4, 120.0);
    let mut w = World::new(Config::default(), net, Rng::new(3));
    let from = define(&mut w, &walks(20, 20));
    w.treasury.balance = 1_000_000_000;
    for road in 0..w.roads.lane_count() as u32 / 2 {
        if road % 3 != 0 {
            let (x, y) = w.roads.lane_point(2 * road, 60.0, 0.0);
            assert!(w.apply(Command::SetRoadClass { x, y, class: from }));
        }
    }
    for k in 0..9 {
        let (x, y) = (60.0 + 120.0 * (k % 3) as f32, 60.0 + 120.0 * (k / 3) as f32);
        let zone = [Zone::ResidentialLow, Zone::CommercialLow][k % 2];
        w.apply(Command::FillBlock { x, y, zone });
    }
    for _ in 0..12_000 {
        w.tick();
    }
    assert!(w.buildings.active_buildings().count() > 20);
    (w, from)
}

fn of(w: &World, class: RoadClass) -> Vec<u32> {
    (w.roads.active_roads())
        .filter(|&r| [class, class.flipped()].contains(&w.roads.road_class(r)))
        .collect()
}

#[test]
fn every_road_of_a_design_changes_as_the_preview_said_and_undo_puts_all_back() {
    let (mut w, from) = town();
    let wider = walks(50, 50);
    let old = of(&w, from);
    let seen = w.refit_preview(from, &layout(&wider)).unwrap();
    assert_eq!((seen.roads, seen.kept.len()), (old.len(), 0));
    assert!(seen.cost > 0 && seen.affordable && seen.lost[0] > 0.0);
    assert!(seen.cut_off.is_empty());
    let (hash, before) = (w.state_hash(), w.treasury.balance);
    w.refit_preview(from, &layout(&wider));
    assert_eq!(w.state_hash(), hash, "a preview changes nothing");
    let stood = w.buildings.active_buildings().count();
    let to = define(&mut w, &wider);
    let refit = Command::RefitRoads { from, to };
    assert!(w.apply(refit.clone()));
    assert_eq!((of(&w, from).len(), of(&w, to)), (0, old.clone()));
    assert_eq!(w.treasury.balance, before - seen.cost);
    let gone = stood - w.buildings.active_buildings().count();
    assert_eq!(gone, seen.lost[0] as usize);
    assert!(!w.apply(refit), "none is left to change");
    for _ in 0..500 {
        w.tick();
    }
    let mut loaded = World::load(&w.save().unwrap()).unwrap();
    assert_eq!(loaded.state_hash(), w.state_hash());
    for w in [&mut w, &mut loaded] {
        assert!(w.apply(Command::Undo));
        assert_eq!(of(w, from), old, "one step");
        assert!(w.apply(Command::Redo));
        assert_eq!(of(w, to), old);
        for _ in 0..500 {
            w.tick();
        }
    }
    assert_eq!(loaded.state_hash(), w.state_hash());
}

#[test]
fn a_road_with_a_piece_in_the_way_keeps_its_width_and_is_listed() {
    let (mut w, from) = town();
    let road = of(&w, from)[0];
    let (x, y) = w.roads.lane_point(2 * road, 60.0, 8.0);
    assert!(w.apply(Command::PlaceSchool {
        kind: SchoolKind::Primary,
        x,
        y,
    }));
    let count = of(&w, from).len();
    let seen = w.refit_preview(from, &layout(&walks(50, 50))).unwrap();
    let (kept, _) = seen.kept.as_chunks::<3>();
    assert_eq!(kept.len(), 1, "{kept:?}");
    assert_eq!(kept[0][0], -4.0, "for the school");
    assert_eq!(seen.roads, count - 1);
    let to = define(&mut w, &walks(50, 50));
    assert!(w.apply(Command::RefitRoads { from, to }));
    assert_eq!(of(&w, from), [road]);
    assert_eq!(w.schools.active_schools().count(), 1);
}

#[test]
fn roads_keep_the_way_they_run() {
    let (mut w, _) = town();
    let from = define(&mut w, &walks(20, 40));
    let roads: Vec<_> = w.roads.active_roads().take(4).collect();
    for (k, &r) in roads.iter().enumerate() {
        let (x, y) = w.roads.lane_point(2 * r, 60.0, 0.0);
        for _ in 0..=k % 2 {
            assert!(w.apply(Command::SetRoadClass { x, y, class: from }));
        }
    }
    let to = define(&mut w, &walks(20, 50));
    assert!(w.apply(Command::RefitRoads { from, to }));
    for (k, &r) in roads.iter().enumerate() {
        let want = if k % 2 == 0 { to } else { to.flipped() };
        assert_eq!(w.roads.road_class(r), want);
    }
}

#[test]
fn blocks_too_short_for_an_avenue_keep_theirs() {
    let mut net = RoadNetwork::default();
    // A long road with two crossings 30 m apart in its middle.
    let xs = [0.0, 200.0, 230.0, 430.0];
    let nodes = xs.map(|x| net.add_node(x, 0.0));
    for pair in nodes.windows(2) {
        net.add_road(pair[0], pair[1], RoadClass::Street);
    }
    for (x, node) in [(200.0, nodes[1]), (230.0, nodes[2])] {
        for y in [-200.0, 200.0] {
            let end = net.add_node(x, y);
            net.add_road(node, end, RoadClass::Street);
        }
    }
    let mut w = World::new(Config::default(), net, Rng::new(1));
    let avenue = [[0, 1, 30], [0, 1, 30], [4, 0, 20], [0, 0, 30], [0, 0, 30]];
    let to = define(&mut w, &avenue);
    w.treasury.balance = 1_000_000_000;
    let from = RoadClass::Street;
    let seen = w.refit_preview(from, &layout(&avenue)).unwrap();
    let (kept, _) = seen.kept.as_chunks::<3>();
    assert!(!kept.is_empty() && kept.iter().all(|k| k[0] == -6.0));
    assert!(seen.roads > 0, "the rest still change");
    assert!(w.apply(Command::RefitRoads { from, to }));
    assert_eq!(of(&w, to).len(), seen.roads);
    assert!((w.roads.active_roads()).all(|r| !w.roads.is_cramped(r)));
}

#[test]
fn nothing_changes_without_the_money_for_all_of_it() {
    let (mut w, from) = town();
    let to = define(&mut w, &walks(50, 50));
    let cost = w.refit_preview(from, &layout(&walks(50, 50))).unwrap().cost;
    w.treasury.balance = cost - 1;
    let seen = w.refit_preview(from, &layout(&walks(50, 50))).unwrap();
    assert!(!seen.affordable);
    assert!(!w.apply(Command::RefitRoads { from, to }));
    assert_eq!(of(&w, to).len(), 0);
}

#[test]
fn undo_puts_the_old_design_back_on_the_road_board() {
    let (mut w, from) = town();
    let to = define(&mut w, &walks(50, 50));
    let listed = |w: &World| -> Vec<bool> { w.designs().map(|(_, l)| !l.hidden).collect() };
    w.label_design(0, "Elm", false);
    w.label_design(1, "Elm", false);
    assert!(w.apply(Command::RefitRoads { from, to }));
    w.label_design(0, "Elm", true);
    // A road back to the old design by hand, and undone, is no reason to.
    let road = of(&w, to)[0];
    let (x, y) = w.roads.lane_point(2 * road, 60.0, 0.0);
    assert!(w.apply(Command::SetRoadClass { x, y, class: from }));
    assert!(w.apply(Command::Undo));
    assert_eq!(listed(&w), [false, true]);
    let mut w = World::load(&w.save().unwrap()).unwrap();
    assert!(w.apply(Command::Undo));
    assert_eq!(listed(&w), [true, false]);
    assert!(w.apply(Command::Redo));
    assert_eq!(listed(&w), [false, true]);
    // Under names of their own both stay as they are.
    w.label_design(0, "Oak", true);
    assert!(w.apply(Command::Undo));
    assert_eq!(listed(&w), [false, true]);
}
