use sim::road::RoadClass;
use sim::world::CURB_CAR_STRIDE;
use sim::{Command, Config, World};

fn street() -> World {
    let mut w = World::empty(Config::default(), 10, 10);
    assert!(w.apply(Command::UnlockAll));
    assert!(w.apply(Command::BuildRoad {
        ax: 40.0,
        ay: 120.0,
        bx: 260.0,
        by: 120.0,
        class: RoadClass::Street,
    }));
    // 220 m minus 8 m of junction and 2 m of clearance at each end: 33 whole stalls.
    assert_eq!(w.parking.curb_stalls, [[33, 33]]);
    w
}

fn check_curbs(w: &World, expected: [u16; 2]) {
    assert_eq!(w.parking.curb_stalls, [expected]);
    let loaded = World::load(&w.save().unwrap()).unwrap();
    assert_eq!(loaded.parking_stats(), w.parking_stats());
    assert_eq!(loaded.parking.curb_stalls, w.parking.curb_stalls);
    assert_eq!(loaded.state_hash(), w.state_hash());
}

#[test]
fn removing_an_earlier_road_keeps_parking_on_the_last_live_id() {
    let mut w = street();
    assert!(w.apply(Command::BuildRoad {
        ax: 40.0,
        ay: 240.0,
        bx: 260.0,
        by: 240.0,
        class: RoadClass::Street,
    }));
    assert!(w.apply(Command::DeleteRoad { x: 100.0, y: 120.0 }));
    assert_eq!(w.roads.road_count(), 1);
    assert_eq!(w.parking.curb_stalls, [[0, 0], [33, 33]]);
    assert_eq!(w.parking_stats().curb_stalls, 66);
    let mut curbs = Vec::new();
    w.write_curb_parking_snapshot(&mut curbs);
    assert_eq!(curbs.len(), 2 * sim::world::CURB_STRIDE);
    for (i, segment) in curbs.chunks_exact(sim::world::CURB_STRIDE).enumerate() {
        assert_eq!(&segment[4..], [(2 + i) as f32, 33.0]);
    }
    let loaded = World::load(&w.save().unwrap()).unwrap();
    assert_eq!(loaded.parking_stats(), w.parking_stats());
}

#[test]
fn parking_ribbons_follow_the_bend_instead_of_cutting_across_the_block() {
    let mut w = World::empty(Config::default(), 10, 10);
    assert!(w.apply(Command::UnlockAll));
    assert!(w.apply(Command::BuildCurve {
        ax: 0.0,
        ay: 0.0,
        cx: 100.0,
        cy: 100.0,
        bx: 200.0,
        by: 0.0,
        class: RoadClass::Street,
        chain: false,
    }));
    let mut curbs = Vec::new();
    w.write_curb_parking_snapshot(&mut curbs);
    let samples = curbs.chunks_exact(sim::world::CURB_STRIDE);
    assert!(samples.len() > 2);
    assert!(samples.clone().any(|s| s[1] > 49.0));
    for segment in samples {
        assert!(
            (0.0..200.0).contains(&segment[0]) && (0.0..200.0).contains(&segment[2]),
            "stop short of the junction"
        );
        assert!((segment[2] - segment[0]).hypot(segment[3] - segment[1]) < 7.0);
    }
    // A dozen cars on each side, not a dozen per chord.
    w.parking.curb_used[0] = [12; 2];
    let mut parked = Vec::new();
    w.write_curb_cars(&mut parked);
    let cars = parked.chunks_exact(CURB_CAR_STRIDE);
    assert_eq!(cars.len(), 24);
    for (i, car) in cars.enumerate() {
        let lane = (i / 12) as u32;
        // The order is seeded, but every car has to be centred in a real stall.
        let start = w.roads.mouth_before(lane) + 2.0;
        let room = w.roads.lane_len[lane as usize] - w.roads.mouth(lane) - 2.0 - start;
        let first = start + (room % 6.0) / 2.0 + 3.0;
        let offset = w.roads.side(lane).parking_m().unwrap();
        assert!((0..w.parking.curb_stalls[0][lane as usize]).any(|k| {
            let at = first + f32::from(k) * 6.0;
            let (x, y) = w.roads.lane_point(lane, at, offset);
            car[..3] == [x, y, w.roads.lane_heading(lane, at)]
        }));
    }
}

#[test]
fn parked_car_models_stay_clear_of_stops_crossings_and_junctions() {
    let mut w = street();
    assert!(w.apply(Command::StartLoop {
        line: 0,
        x: 80.0,
        y: 114.0
    }));
    assert!(w.apply(Command::PlaceCrosswalk { x: 160.0, y: 120.0 }));
    w.parking.curb_used[0] = w.parking.curb_stalls[0];
    let mut parked = Vec::new();
    w.write_curb_cars(&mut parked);
    let cars = parked.chunks_exact(CURB_CAR_STRIDE);
    assert_eq!(cars.len(), 59);
    assert_eq!(cars.len(), w.parking_stats().curb_used as usize);
    let mut opposite = false;
    for car in cars {
        assert!((51.0..=249.0).contains(&car[0]));
        assert!((car[0] - 160.0).abs() >= 7.0);
        if (car[0] - 80.0).abs() < 10.0 {
            assert!(car[1] > 120.0);
            opposite = true;
        }
    }
    assert!(opposite);
}

#[test]
fn crossing_reserves_both_kerbs_while_paused_and_through_history() {
    let mut w = street();
    assert!(w.apply(Command::PlaceCrosswalk { x: 160.0, y: 120.0 }));
    check_curbs(&w, [31, 31]);
    assert!(w.apply(Command::Undo));
    check_curbs(&w, [33, 33]);
    assert!(w.apply(Command::Redo));
    check_curbs(&w, [31, 31]);
    assert!(w.apply(Command::DeleteRoad { x: 160.0, y: 120.0 }));
    check_curbs(&w, [33, 33]);
}

#[test]
fn bus_stops_reserve_only_the_kerb_they_stand_on_not_the_opposite_one() {
    let mut w = street();
    assert!(w.apply(Command::StartLoop {
        line: 0,
        x: 80.0,
        y: 114.0
    }));
    check_curbs(&w, [30, 33]);
    assert!(w.apply(Command::PlaceCrosswalk { x: 160.0, y: 120.0 }));
    check_curbs(&w, [28, 31]);
    assert!(w.apply(Command::PlaceStop {
        line: 0,
        x: 210.0,
        y: 126.0
    }));
    check_curbs(&w, [28, 28]);
    assert!(w.apply(Command::Undo));
    check_curbs(&w, [28, 31]);
    assert!(w.apply(Command::Redo));
    check_curbs(&w, [28, 28]);
}

#[test]
fn kerb_cars_follow_curves_and_leave_crosswalks_and_stops_clear() {
    let mut w = World::empty(Config::default(), 10, 10);
    assert!(w.apply(Command::UnlockAll));
    assert!(w.apply(Command::BuildCurve {
        ax: 40.0,
        ay: 40.0,
        cx: 240.0,
        cy: 40.0,
        bx: 240.0,
        by: 240.0,
        class: RoadClass::Street,
        chain: false,
    }));
    let before = w.parking_stats().curb_stalls;
    let (lane, mid) = (0, w.roads.lane_len[0] / 2.0);
    let (x, y) = w.roads.lane_point(lane, mid, 0.0);
    assert!(w.apply(Command::PlaceCrosswalk { x, y }));
    let crossed = w.parking_stats().curb_stalls;
    assert!(crossed < before, "{crossed} of {before} with a crosswalk");
    let stop = w.roads.lane_point(lane, mid + 50.0, 6.0);
    assert!(w.apply(Command::StartLoop {
        line: 0,
        x: stop.0,
        y: stop.1,
    }));
    let stalls = w.parking_stats().curb_stalls;
    assert!(stalls < crossed, "{stalls} of {crossed} with a stop");
    // A loaded city has the same kerbs as the one that was saved.
    let loaded = World::load(&w.save().unwrap()).unwrap();
    assert_eq!(loaded.parking_stats(), w.parking_stats());

    // Fill the kerbs: every car drawn is beside the road, clear of the crosswalk.
    w.parking.curb_used = w.parking.curb_stalls.clone();
    let mut cars = Vec::new();
    w.write_curb_cars(&mut cars);
    assert_eq!(cars.len(), stalls as usize * CURB_CAR_STRIDE);
    let len = w.roads.lane_len[0] as usize;
    for car in cars.chunks(CURB_CAR_STRIDE) {
        let away = |p: (f32, f32)| (p.0 - car[0]).hypot(p.1 - car[1]);
        let road = (0..len).map(|d| away(w.roads.lane_point(lane, d as f32, 0.0)));
        let off = road.fold(f32::INFINITY, f32::min);
        assert!((1.0..5.0).contains(&off), "{off} m from the middle");
        assert!(away((x, y)) > 6.0, "on the crosswalk");
    }
}
