//! A freshly drawn line calls in one direction only. Lines begun without a loop, as in command logs, go out and back.
use super::*;

fn draw(w: &mut World, x: f32, y: f32) {
    assert!(w.apply(w.stop_command(0, x, y)));
}

#[test]
fn a_new_line_loops_and_riders_wait_for_the_round() {
    let mut w = town();
    for (x, y) in [(60., 115.), (180., 115.), (420., 115.)] {
        draw(&mut w, x, y);
    }
    let mut preview = Vec::new();
    w.write_stop_preview(0, 300., 235., false, &mut preview);
    assert_eq!(preview[0], 1.);
    draw(&mut w, 300., 235.);
    let mut route = Vec::new();
    w.write_bus_routes(&mut route);
    assert_eq!(&preview[7 + preview[3] as usize..], &route[2..]);
    let trip = w.transit.loops[0].as_ref().unwrap();
    assert_eq!(
        trip.visits.iter().map(|v| v.stop).collect::<Vec<_>>(),
        [0, 1, 2, 3]
    );
    assert_eq!(trip.ahead(1, 0), Some(3));
    assert!(trip.visits.iter().all(|v| !v.back));
    run(&mut w, 6000);
    w.time_line(0, true);
    let (wait, there) = w.wait_and_ride_s(0, 0, 1).unwrap();
    let (_, back) = w.wait_and_ride_s(0, 1, 0).unwrap();
    let round = w.transit.live[0].round;
    assert!(there < back && (there + back - round).abs() < 0.01);
    let (ahead, behind) = w.bus_gaps(0).unwrap();
    assert!(ahead > 0. && behind > 0.);
    let total = ahead + behind;
    let expected = round * (ahead * ahead + behind * behind) / (2. * total * total);
    assert!((wait - expected).abs() < 0.01);
    let mut loaded = assert_saves(&w);
    assert!(loaded.line_info(0).unwrap().looping);
    run(&mut w, 500);
    run(&mut loaded, 500);
    assert_eq!(w.state_hash(), loaded.state_hash());
}

#[test]
fn undo_restores_both_modes_even_after_slot_reuse() {
    let mut w = town();
    assert!(stop(&mut w, 0, 60., 115.));
    let remove = Command::DeleteRoad { x: 60., y: 116. };
    assert!(w.apply(remove.clone()));
    assert_eq!(w.free_line(), 0);
    draw(&mut w, 60., 115.);
    assert!(w.line_info(0).unwrap().looping);
    assert!(w.apply(remove));
    assert!(w.line_info(0).is_none());
    // Three undos step through a new loop, a vacant slot, then the old shuttle.
    w = assert_saves(&w);
    let mode = |w: &World| w.line_info(0).map(|l| l.looping);
    for expected in [Some(true), None, Some(false)] {
        assert!(w.apply(Command::Undo));
        assert_eq!(mode(&w), expected);
    }
    w = assert_saves(&w);
    for expected in [None, Some(true), None] {
        assert!(w.apply(Command::Redo));
        assert_eq!(mode(&w), expected);
    }
    assert!(stop(&mut w, 0, 180., 115.));
    assert_eq!(mode(&w), Some(false));
}

#[test]
fn line_modes_are_hashed_and_validated() {
    let mut w = town();
    draw(&mut w, 60., 115.);
    let hash = w.state_hash();
    w.transit.looping[0] = false;
    assert_ne!(w.state_hash(), hash);
    w.transit.looping.clear();
    assert!(World::load(&w.save().unwrap()).is_err());
}

#[test]
fn an_out_and_back_line_still_calls_on_the_way_back_after_extension() {
    let mut w = town();
    for x in [60., 180., 420., 540.] {
        assert!(stop(&mut w, 0, x, 235.));
    }
    draw(&mut w, 660., 235.);
    let calls = |w: &World| {
        w.transit.loops[0]
            .as_ref()
            .unwrap()
            .visits
            .iter()
            .map(|v| v.stop)
            .collect::<Vec<_>>()
    };
    assert_eq!(calls(&w), [0, 1, 2, 3, 4, 3, 2, 1]);
    assert!(w.apply(Command::PlaceVia {
        line: 0,
        x: 300.,
        y: 240.
    }));
    assert_eq!(calls(&w), [0, 1, 2, 3, 4]);
    assert!(w.apply(Command::Undo));
    assert_eq!(calls(&w), [0, 1, 2, 3, 4, 3, 2, 1]);
}
