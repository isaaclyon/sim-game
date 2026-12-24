//! Undo, redo and cities from before the rule, which may have roads under pieces.
use super::*;

/// A street with the station it passes under, as an older version let it be built: the road
/// was drawn after the station. `History` holds only the road.
fn old_city() -> World {
    let mut w = land();
    assert!(w.apply(road((-300., 0.), (300., 0.), STREET)));
    w.add_station(Footprint {
        centre: (0., 0.),
        front: (0., -1.),
        half: 11.,
    });
    World::load(&w.save().unwrap()).unwrap()
}

/// Asks what a step would do, then takes it: both must agree. Returns what stood in the way.
fn step(w: &mut World, redo: bool) -> Vec<f32> {
    *w = World::load(&w.save().unwrap()).unwrap();
    let mut why = Vec::new();
    let ok = w.write_history_preview(redo, &mut Vec::new(), &mut Vec::new(), &mut why);
    let before = w.save().unwrap();
    let cmd = if redo { Command::Redo } else { Command::Undo };
    assert_eq!(w.apply(cmd), ok);
    if !ok {
        assert!(
            before == w.save().unwrap(),
            "a refused step changes nothing"
        );
        assert!(why[0] < 0., "and says why");
    }
    why
}

#[test]
fn a_redo_under_a_piece_is_refused_and_named() {
    for curved in [false, true] {
        let mut w = land();
        assert!(w.apply(road((-300., -100.), (300., -100.), STREET)));
        assert!(w.apply(if curved {
            Command::BuildCurve {
                ax: -100.,
                ay: 0.,
                cx: 0.,
                cy: 40.,
                bx: 100.,
                by: 0.,
                class: STREET,
                chain: false,
            }
        } else {
            road((-100., 0.), (100., 0.), STREET)
        }));
        assert!(step(&mut w, false).is_empty());
        let mut free = World::load(&w.save().unwrap()).unwrap();
        assert!(step(&mut free, true).is_empty());
        // Placing one would clear the redo list, so only a bug or an old save gets here.
        w.add_school(
            SchoolKind::Primary,
            Footprint {
                centre: (0., 10.),
                front: (0., -1.),
                half: 14.,
            },
        );
        assert_eq!(step(&mut w, true)[..2], [-4., 4.]);
        assert_eq!(w.history().len(), (1, 1));
    }
}

#[test]
fn an_old_road_under_a_piece_stays_and_either_can_go() {
    let old = old_city();
    let copy = || World::load(&old.save().unwrap()).unwrap();
    assert_eq!(copy().state_hash(), old.state_hash());
    assert!(!all_clear(&old, &old));

    // The bulldozer takes the station first, then the road.
    let mut w = copy();
    assert!(w.apply(Command::DeleteRoad { x: 0., y: 0. }));
    assert_eq!((w.sites().is_empty(), w.roads.road_count()), (true, 1));
    assert!(step(&mut w, false).is_empty(), "undo puts the station back");
    assert!(w.apply(Command::DeleteRoad { x: 200., y: 0. }));
    assert_eq!((w.sites().is_empty(), w.roads.road_count()), (false, 0));
    // The road stood there with the station, so it comes back under it, and goes again.
    for _ in 0..2 {
        assert!(step(&mut w, false).is_empty());
        assert_eq!((w.sites().is_empty(), w.roads.road_count()), (false, 1));
        assert!(step(&mut w, true).is_empty());
        assert_eq!((w.sites().is_empty(), w.roads.road_count()), (false, 0));
    }
    // A new road there is still refused.
    assert!(!straight(&mut w, (-300., 0.), (300., 0.), STREET));
}

#[test]
fn an_old_road_under_a_piece_does_not_stop_edits_beside_it() {
    let mut w = old_city();
    // A side street splits the old road; undo makes it whole again, and redo cuts it.
    assert!(straight(&mut w, (150., 0.), (150., 120.), STREET));
    assert_eq!(w.roads.road_count(), 3);
    assert!(step(&mut w, false).is_empty());
    assert_eq!(w.roads.road_count(), 1);
    assert!(step(&mut w, true).is_empty());
    // Its own class changes at the same width, and it may be drawn over and past its end.
    assert!(w.apply(Command::SetRoadClass {
        x: -100.,
        y: 0.,
        class: RoadClass::TreeLined
    }));
    assert!(step(&mut w, false).is_empty());
    assert!(straight(
        &mut w,
        (-300., 0.),
        (420., 0.),
        RoadClass::TreeLined
    ));
    assert!(step(&mut w, false).is_empty());
    // Wider it cannot be.
    assert!(!straight(&mut w, (-300., 0.), (420., 0.), RoadClass::Main));
}
