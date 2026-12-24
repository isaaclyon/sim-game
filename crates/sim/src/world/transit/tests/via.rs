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
    assert_eq!(t.detour_prefix(a, true, &trip.legs[0]).len(), index(0, 1));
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

/// The via road bridges two one-way branches. Driving east reaches it sooner but
/// adding a one-way exit at its far end makes that arrival a dead end for this loop.
fn branch() -> World {
    let mut w = World::empty(Config::default(), 10, 10);
    w.apply(Command::UnlockAll);
    let cycle = [(0., 0.), (120., 0.), (120., -120.), (0., -120.), (0., 0.)];
    let bypass = [(120., 0.), (120., 120.), (240., 120.), (240., 0.)];
    for road in [cycle.as_slice(), bypass.as_slice()] {
        for pair in road.windows(2) {
            let ((ax, ay), (bx, by)) = (pair[0], pair[1]);
            assert!(w.apply(Command::BuildRoad {
                ax,
                ay,
                bx,
                by,
                class: RoadClass::OneWay
            }));
        }
    }
    assert!(w.apply(Command::BuildRoad {
        ax: 120.,
        ay: 0.,
        bx: 240.,
        by: 0.,
        class: RoadClass::Street
    }));
    assert!(stop(&mut w, 0, 60., 1.));
    assert!(stop(&mut w, 0, 60., -120.));
    w
}

const EXIT: Command = Command::BuildRoad {
    ax: 240.,
    ay: 0.,
    bx: 360.,
    by: 0.,
    class: RoadClass::OneWay,
};
fn assert_branch(w: &World) {
    let mut out = Vec::new();
    w.write_bus_routes(&mut out);
    assert!(
        out[2..].chunks_exact(2).any(|p| p[0] > 235. && p[1] > 115.),
        "the route goes round the branch"
    );
    assert!(
        out[2..]
            .chunks_exact(2)
            .any(|p| p[0] > 175. && p[0] < 185. && p[1] > 0. && p[1] < 3.),
        "west along the via road"
    );
}

#[test]
fn a_via_can_be_approached_from_the_far_side_to_close_the_loop() {
    let mut w = branch();
    assert!(w.apply(EXIT));
    let mut draft = Vec::new();
    w.write_stop_preview(0, 180., 0., true, &mut draft);
    assert_eq!(&draft[..3], &[1., 1., 0.]);
    assert!(via(&mut w, 180., 0.));
    assert_branch(&w);
}

#[test]
fn a_new_one_way_exit_replans_the_via_instead_of_skipping_it() {
    let mut w = branch();
    assert!(via(&mut w, 180., 0.));
    assert!(w.apply(EXIT));
    assert_branch(&w);
    assert!(w.apply(Command::Undo));
    assert_eq!(points(&w), [0., 180., 0.]);
    assert!(w.apply(Command::Redo));
    assert_branch(&w);
}
