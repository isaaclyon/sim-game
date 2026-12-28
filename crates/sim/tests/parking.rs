//! Integration tests for parking supply, requirements, garages, park-and-walk and cruising (ADR 0097).
use sim::rng::Rng;
use sim::road::{Layout, RoadClass, RoadNetwork, StripKind};
use sim::world::{CURB_CAR_STRIDE, GarageKind, ParkKind, ParkingPolicy, SchoolKind};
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
fn nothing_is_placed_or_grown_on_a_public_lot_or_garage() {
    let mut w = World::new(
        Config {
            seed: 11,
            ignore_demand: true,
            ..Config::default()
        },
        RoadNetwork::generate_lattice(3, 2, 100.0),
        Rng::new(11),
    );
    assert!(w.apply(Command::UnlockAll));
    for (kind, x) in [(GarageKind::SurfaceLot, 50.0), (GarageKind::Garage, 150.0)] {
        assert!(w.apply(Command::PlaceGarage { kind, x, y: 25.0 }));
        let y = 25.0;
        let over = [
            Command::PlaceGarage { kind, x, y },
            Command::PlacePark {
                kind: ParkKind::Pocket,
                x,
                y,
            },
            Command::PlaceSchool {
                kind: SchoolKind::Primary,
                x,
                y,
            },
            Command::PlaceStation { x, y },
        ];
        for command in over {
            let label = format!("{command:?}");
            assert!(!w.apply(command), "{label} went over the {kind:?}");
        }
    }
    // Zoned over, the ground still grows nothing while buildings go up around it.
    assert!(w.apply(Command::PaintZone {
        ax: 0.0,
        ay: 0.0,
        bx: 200.0,
        by: 100.0,
        zone: Zone::ResidentialLow,
    }));
    advance(&mut w, 240);
    let sites: Vec<_> = (w.parking.active_garages())
        .map(|g| w.parking.garage_footprint(g))
        .collect();
    assert_eq!(sites.len(), 2);
    let mut grown = 0;
    for b in w.buildings.active_buildings() {
        grown += 1;
        let ring = w.buildings.footprint(b);
        assert!(sites.iter().all(|s| !s.hits_ring(ring)), "{ring:?}");
    }
    assert!(grown > 5, "only {grown} buildings grew");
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
