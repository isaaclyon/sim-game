//! Drawn bus lines (ADR 0078).
use super::*;

fn via(w: &mut World, x: f32, y: f32) -> bool {
    w.apply(Command::PlaceVia { line: 0, x, y })
}
fn points(w: &World) -> Vec<f32> {
    let mut out = Vec::new();
    w.write_bus_vias(&mut out);
    out
}

#[test]
fn a_bus_drives_through_the_points_in_order_and_closes_the_loop() {
    let mut w = town();
    assert!(w.apply(Command::SetRoadClass {
        x: 180.,
        y: 240.,
        class: RoadClass::OneWay
    }));
    assert!(w.apply(Command::SetRoadClass {
        x: 420.,
        y: 0.,
        class: RoadClass::BusLanes
    }));
    assert!(!via(&mut w, 180., 240.));
    assert!(stop(&mut w, 0, 60., 115.));
    let (balance, upkeep) = (w.money().balance, w.money().upkeep);
    assert!(via(&mut w, 180., 240.));
    assert!(via(&mut w, 420., 0.));
    assert_eq!((balance, upkeep), (w.money().balance, w.money().upkeep));
    assert!(!w.line_info(0).unwrap().runs);
    let mut draft = Vec::new();
    w.write_bus_routes(&mut draft);
    assert!(!draft.is_empty());
    assert!(stop(&mut w, 0, 660., 115.));
    assert!(stop(&mut w, 0, 900., 115.));
    assert!(via(&mut w, 540., 240.));
    let t = &w.transit;
    let trip = t.loops[0].as_ref().unwrap();
    assert_eq!(
        trip.visits.iter().map(|v| v.stop).collect::<Vec<_>>(),
        [0, 3, 4]
    );
    assert_eq!(w.line_info(0).unwrap().stops, 3);
    let road = |s: usize| t.at[s].unwrap().0;
    let index = |k: usize, s| {
        trip.legs[k]
            .iter()
            .position(|&lane| lane / 2 == road(s))
            .unwrap()
    };
    assert!(index(0, 1) < index(0, 2));
    assert!(index(2, 5) > 0);
    assert_eq!(trip.legs[2].last(), Some(&trip.visits[0].lane));
    assert!(trip.legs.iter().flatten().all(|&l| w.roads.drives(l)));
    let a = t.buses[0].agent;
    assert_eq!(t.detour_prefix(a, &trip.legs[0]).len(), index(0, 1));
    let vias = [road(1), road(2), road(5)];
    let mut seen = Vec::new();
    let mut started = false;
    for _ in 0..12000 {
        w.tick();
        let b = &w.transit.buses[0];
        if b.task == Task::Stopped {
            assert!(!w.transit.via[b.stop as usize]);
            if b.stop == 0 {
                if !seen.is_empty() {
                    break;
                }
                started = true;
            }
        }
        if started && b.task == Task::Driving {
            let r = w.agents.lane[a as usize] / 2;
            if vias.contains(&r) && seen.last() != Some(&r) {
                seen.push(r);
            }
        }
    }
    assert_eq!(seen, vias);
    let mut loaded = assert_saves(&w);
    run(&mut w, 1000);
    run(&mut loaded, 1000);
    assert_eq!(w.state_hash(), loaded.state_hash());
}

#[test]
fn via_points_bulldoze_restore_and_go_with_their_road() {
    let mut w = town();
    assert!(stop(&mut w, 0, 60., 115.));
    assert!(via(&mut w, 180., 240.));
    let original = points(&w);
    assert_eq!(original, [0., 180., 240.]);
    assert!(w.apply(Command::Undo));
    assert!(points(&w).is_empty());
    w = assert_saves(&w);
    assert!(w.apply(Command::Redo));
    assert_eq!(points(&w), original);
    assert!(stop(&mut w, 0, 420., 115.));
    for edit in [
        Command::DeleteRoad { x: 180., y: 240. },
        Command::DeleteRoad { x: 150., y: 240. },
        Command::SetRoadClass {
            x: 180.,
            y: 240.,
            class: RoadClass::Pedestrian,
        },
    ] {
        assert!(w.apply(edit));
        assert!(points(&w).is_empty());
        assert!(w.line_info(0).unwrap().runs);
        assert!(w.apply(Command::Undo));
        assert_eq!(points(&w), original);
        assert!(w.transit.via[w.transit.lines[0][1] as usize]);
    }
}

#[test]
fn split_keeps_a_via_and_last_stop_removal_cleans_it_up() {
    let mut w = town();
    assert!(stop(&mut w, 0, 60., 115.));
    assert!(via(&mut w, 180., 240.));
    let before = points(&w);
    assert!(w.apply(Command::BuildRoad {
        ax: 160.,
        ay: 240.,
        bx: 160.,
        by: 360.,
        class: RoadClass::Street
    }));
    assert_eq!(points(&w), before);
    assert!(w.apply(Command::DeleteRoad { x: 60., y: 116. }));
    assert!(points(&w).is_empty());
    assert!(w.line_info(0).is_none());
    assert!(w.apply(Command::Undo));
    assert_eq!(points(&w), before);
}

#[test]
fn refused_extensions_never_charge_or_mutate() {
    let mut w = town();
    assert!(stop(&mut w, 0, 60., 115.));
    assert!(w.apply(Command::BuildRoad {
        ax: 0.,
        ay: 400.,
        bx: 120.,
        by: 400.,
        class: RoadClass::Street
    }));
    assert!(w.apply(Command::SetRoadClass {
        x: 180.,
        y: 240.,
        class: RoadClass::Pedestrian
    }));
    let hash = w.state_hash();
    for via in [false, true] {
        let mut out = Vec::new();
        w.write_stop_preview(0, 60., 400., via, &mut out);
        assert_eq!(out[..3], [0., 1., 1.]);
    }
    assert!(!via(&mut w, 180., 240.));
    assert!(!via(&mut w, 60., 400.));
    assert!(!stop(&mut w, 0, 60., 400.));
    assert_eq!(w.state_hash(), hash);
}
