//! Integration tests for parking supply, requirements, garages, park-and-walk and cruising (ADR 0097).
use sim::rng::Rng;
use sim::road::{Layout, RoadClass, RoadNetwork, StripKind};
use sim::world::{GarageKind, ParkingPolicy};
use sim::{Command, Config, World, Zone};

fn advance(w: &mut World, secs: u32) {
    for _ in 0..secs * 10 {
        w.tick();
    }
}

#[test]
fn parking_strip_gives_curb_stalls_and_streets_have_defaults() {
    let mut w = World::empty(Config::default(), 10, 10);
    assert!(w.apply(Command::UnlockAll));
    assert!(w.apply(Command::BuildRoad {
        ax: 40.0,
        ay: 40.0,
        bx: 240.0,
        by: 40.0,
        class: RoadClass::Street,
    }));
    let street_curbs = w.parking_stats().curb_stalls;
    assert!(
        street_curbs > 20,
        "plain street should have curb stalls: {street_curbs}"
    );

    // Upgrading to a main road removes curb parking.
    assert!(w.apply(Command::SetRoadClass {
        x: 140.0,
        y: 40.0,
        class: RoadClass::Main,
    }));
    assert_eq!(w.parking_stats().curb_stalls, 0);

    // Custom design with StripKind::Parking restores curb parking.
    let p = StripKind::Parking as u8;
    let c = StripKind::Car as u8;
    let layout = Layout::from_flat(false, &[p, 0, 24, c, 1, 30, c, 0, 30, p, 0, 24]).unwrap();
    assert!(layout.check().is_ok());
    assert!(w.apply(Command::DefineRoad { layout }));
    assert!(w.apply(Command::SetRoadClass {
        x: 140.0,
        y: 40.0,
        class: w.class_of(16).unwrap(),
    }));
    assert!(w.parking_stats().curb_stalls > 20);
}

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
    // 220 m minus the two 8 m junction mouths: 34 stalls on each side.
    assert_eq!(w.parking.curb_stalls, [[34, 34]]);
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
    assert_eq!(w.parking.curb_stalls, [[0, 0], [34, 34]]);
    assert_eq!(w.parking_stats().curb_stalls, 68);
    let mut curbs = Vec::new();
    w.write_curb_parking_snapshot(&mut curbs);
    assert_eq!(curbs.len(), sim::world::CURB_STRIDE);
    assert_eq!(curbs[4], 1.0);
    assert_eq!(&curbs[7..], [34., 34.]);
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
            segment[0] > 0.0 && segment[2] < 200.0,
            "stop short of the junction"
        );
    }
    // A dozen cars on each side, not a dozen per chord.
    w.parking.curb_used[0] = [12; 2];
    let mut parked = Vec::new();
    w.write_parked_cars(&mut parked);
    let cars = parked.chunks_exact(sim::world::PARKED_STRIDE);
    assert_eq!(cars.len(), 24);
    for (i, car) in cars.enumerate() {
        let lane = (i / 12) as u32;
        let at = w.roads.mouth_before(lane) + (i % 12) as f32 * 6.0 + 3.0;
        let offset = w.roads.side(lane).parking_m().unwrap();
        let (x, y) = w.roads.lane_point(lane, at, offset);
        assert_eq!(&car[..3], [x, y, w.roads.lane_heading(lane, at)]);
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
    w.write_parked_cars(&mut parked);
    let cars = parked.chunks_exact(sim::world::PARKED_STRIDE);
    assert!(cars.len() >= 59);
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
    check_curbs(&w, [32, 32]);
    assert!(w.apply(Command::Undo));
    check_curbs(&w, [34, 34]);
    assert!(w.apply(Command::Redo));
    check_curbs(&w, [32, 32]);
    assert!(w.apply(Command::DeleteRoad { x: 160.0, y: 120.0 }));
    check_curbs(&w, [34, 34]);
}

#[test]
fn bus_stops_reserve_only_the_kerb_they_stand_on_not_the_opposite_one() {
    let mut w = street();
    assert!(w.apply(Command::StartLoop {
        line: 0,
        x: 80.0,
        y: 114.0
    }));
    check_curbs(&w, [31, 34]);
    assert!(w.apply(Command::PlaceCrosswalk { x: 160.0, y: 120.0 }));
    check_curbs(&w, [30, 32]);
    assert!(w.apply(Command::PlaceStop {
        line: 0,
        x: 210.0,
        y: 126.0
    }));
    check_curbs(&w, [30, 30]);
    assert!(w.apply(Command::Undo));
    check_curbs(&w, [30, 32]);
    assert!(w.apply(Command::Redo));
    check_curbs(&w, [30, 30]);
}

#[test]
fn parking_requirements_shrink_footprints_and_add_off_street_stalls() {
    let build_with = |policy: ParkingPolicy| -> (f32, u32) {
        let mut w = World::new(
            Config {
                seed: 11,
                ignore_demand: true,
                ..Config::default()
            },
            RoadNetwork::generate_lattice(3, 2, 100.0),
            Rng::new(11),
        );
        w.apply(Command::SetParkingPolicy(policy));
        assert!(w.apply(Command::FillBlock {
            x: 50.0,
            y: 50.0,
            zone: Zone::CommercialLow,
        }));
        advance(&mut w, 120);
        let mut total_area = 0.0;
        for b in w.buildings.active_buildings() {
            let ring = w.buildings.footprint(b);
            let mut a = 0.0;
            for k in 0..ring.len() {
                let (x0, y0) = ring[k];
                let (x1, y1) = ring[(k + 1) % ring.len()];
                a += x0 * y1 - x1 * y0;
            }
            total_area += (a * 0.5).abs();
        }
        (total_area, w.parking_stats().off_street_stalls)
    };

    let (area_zero, stalls_zero) = build_with(ParkingPolicy {
        res: 0,
        com: 0,
        off: 0,
        ind: 0,
        curb_fee: 0,
        garage_fee: 0,
    });
    let (area_high, stalls_high) = build_with(ParkingPolicy {
        res: 20,
        com: 20,
        off: 20,
        ind: 20,
        curb_fee: 0,
        garage_fee: 0,
    });
    assert_eq!(stalls_zero, 0);
    assert!(
        stalls_high > 0,
        "high minimums must grant off-street stalls"
    );
    assert!(
        area_high < area_zero,
        "high minimums should shrink commercial footprints: {area_high} vs {area_zero}"
    );
}

#[test]
fn garages_place_undo_redo_bulldoze_and_round_trip_save() {
    let mut w = World::empty(Config::default(), 10, 10);
    assert!(w.apply(Command::BuildRoad {
        ax: 40.0,
        ay: 100.0,
        bx: 240.0,
        by: 100.0,
        class: RoadClass::Street,
    }));
    // Surface lot works in Village era; multi-storey garage waits for Town.
    assert!(!w.apply(Command::PlaceGarage {
        kind: GarageKind::Garage,
        x: 160.0,
        y: 75.0,
    }));
    assert!(w.apply(Command::PlaceGarage {
        kind: GarageKind::SurfaceLot,
        x: 100.0,
        y: 75.0,
    }));
    assert_eq!(w.parking_stats().garage_stalls, 36);

    // Undo and redo.
    assert!(w.apply(Command::Undo));
    assert_eq!(w.parking_stats().garage_stalls, 0);
    assert!(w.apply(Command::Redo));
    assert_eq!(w.parking_stats().garage_stalls, 36);

    // Unlock town and add multi-storey garage.
    assert!(w.apply(Command::UnlockAll));
    assert!(w.apply(Command::PlaceGarage {
        kind: GarageKind::Garage,
        x: 180.0,
        y: 75.0,
    }));
    assert_eq!(w.parking_stats().garage_stalls, 36 + 180);

    // Save/load round trip.
    let bytes = w.save().unwrap();
    let loaded = World::load(&bytes).unwrap();
    assert_eq!(loaded.state_hash(), w.state_hash());
    assert_eq!(loaded.parking_stats(), w.parking_stats());

    // Bulldoze surface lot.
    assert!(w.apply(Command::DeleteRoad { x: 100.0, y: 75.0 }));
    assert_eq!(w.parking_stats().garage_stalls, 180);
}

#[test]
fn cars_park_on_curbs_and_garages_and_collect_fees() {
    let mut w = World::new(
        Config {
            seed: 9,
            ignore_demand: true,
            ..Config::default()
        },
        RoadNetwork::generate_lattice(8, 3, 100.0),
        Rng::new(9),
    );
    // Zero off-street minimums + $2 curb fee so drivers must use street curbs and pay fees.
    assert!(w.apply(Command::SetParkingPolicy(ParkingPolicy {
        res: 0,
        com: 0,
        off: 0,
        ind: 0,
        curb_fee: 2,
        garage_fee: 3,
    })));
    assert!(w.apply(Command::FillBlock {
        x: 50.0,
        y: 50.0,
        zone: Zone::ResidentialLow,
    }));
    assert!(w.apply(Command::FillBlock {
        x: 650.0,
        y: 50.0,
        zone: Zone::CommercialLow,
    }));
    advance(&mut w, 700);
    let ps = w.parking_stats();
    assert_eq!(ps.off_street_stalls, 0);
    assert!(ps.curb_stalls > 0);
    assert!(
        ps.curb_used > 0,
        "drivers should park on curbs during trips: {ps:?}"
    );
}

#[test]
fn structured_parking_reduces_apartment_and_townhouse_human_capacity() {
    let build = |zone: Zone, res: u8| -> (usize, u32) {
        let mut w = World::new(
            Config {
                seed: 21,
                ignore_demand: true,
                ..Config::default()
            },
            RoadNetwork::generate_lattice(3, 2, 100.0),
            Rng::new(21),
        );
        assert!(w.apply(Command::UnlockAll));
        assert!(w.apply(Command::PlaceWater {
            kind: sim::water::WaterKind::Pump,
            x: 150.0,
            y: 12.0,
        }));
        assert!(w.apply(Command::SetParkingPolicy(ParkingPolicy {
            res,
            com: 0,
            off: 0,
            ind: 0,
            curb_fee: 0,
            garage_fee: 0,
        })));
        assert!(w.apply(Command::FillBlock {
            x: 50.0,
            y: 50.0,
            zone,
        }));
        advance(&mut w, 140);
        let people_cap: usize = w.homes.capacity.iter().map(|&c| usize::from(c)).sum();
        (people_cap, w.parking_stats().off_street_stalls)
    };

    let (apt_zero, apt_stalls_zero) = build(Zone::ResidentialHigh, 0);
    let (apt_high, apt_stalls_high) = build(Zone::ResidentialHigh, 20);
    assert_eq!(apt_stalls_zero, 0);
    assert!(apt_stalls_high > 0);
    assert!(
        apt_high < apt_zero,
        "required apartment parking should cut human capacity: {apt_high} vs {apt_zero}"
    );

    let (th_zero, th_stalls_zero) = build(Zone::Townhouse, 0);
    let (th_high, th_stalls_high) = build(Zone::Townhouse, 20);
    assert_eq!(th_stalls_zero, 0);
    assert!(th_stalls_high > 0);
    assert!(
        th_high < th_zero,
        "required townhouse parking should cut human capacity: {th_high} vs {th_zero}"
    );

    // Mixed-use ground-floor shop jobs also shrink when commercial parking is required.
    let mixed_jobs = |com: u8| -> u32 {
        let mut w = World::new(
            Config {
                seed: 22,
                ignore_demand: true,
                ..Config::default()
            },
            RoadNetwork::generate_lattice(3, 2, 100.0),
            Rng::new(22),
        );
        assert!(w.apply(Command::UnlockAll));
        assert!(w.apply(Command::PlaceWater {
            kind: sim::water::WaterKind::Pump,
            x: 150.0,
            y: 12.0,
        }));
        assert!(w.apply(Command::SetParkingPolicy(ParkingPolicy {
            res: 0,
            com,
            off: 0,
            ind: 0,
            curb_fee: 0,
            garage_fee: 0,
        })));
        assert!(w.apply(Command::FillBlock {
            x: 50.0,
            y: 50.0,
            zone: Zone::Mixed,
        }));
        advance(&mut w, 140);
        w.buildings
            .active_buildings()
            .filter_map(|b| w.building_info(b))
            .map(|info| info.jobs)
            .sum()
    };
    let jobs_zero = mixed_jobs(0);
    let jobs_high = mixed_jobs(20);
    assert!(
        jobs_high < jobs_zero,
        "required parking on flats-over-shops should cut shop jobs: {jobs_high} vs {jobs_zero}"
    );
}

#[test]
fn arriving_residents_park_overflow_cars_on_street_curbs() {
    let mut w = World::new(
        Config {
            seed: 7,
            ignore_demand: true,
            ..Config::default()
        },
        RoadNetwork::generate_lattice(3, 2, 100.0),
        Rng::new(7),
    );
    assert!(w.apply(Command::FillBlock {
        x: 50.0,
        y: 50.0,
        zone: Zone::Townhouse,
    }));
    advance(&mut w, 120);
    let ps = w.parking_stats();
    assert_eq!(
        ps.off_street_stalls, 0,
        "townhouses have no off-street stalls at default policy"
    );
    assert!(
        ps.curb_used > 0,
        "townhouse residents should immediately park on street curbs: {ps:?}"
    );
}
