use super::*;
use crate::agents::AgentState;
use crate::world::ParkingSpot;

fn collect_car() -> (World, u32, u32) {
    let mut w = town();
    isolate(&mut w);
    driver(&mut w, 0);
    let job = distant(&w, 0);
    assign_job(&mut w, 0, job);
    let home = w.building_node(w.home_building(0)).unwrap();
    let work = w.building_node(job).unwrap();
    let road = w
        .roads
        .active_roads()
        .find(|&r| {
            let (a, b) = w.roads.road_ends(r);
            a != home && a != work && b == home && w.parking.curb_stalls[r as usize][0] > 0
        })
        .unwrap();
    let node = w.roads.road_ends(road).0;
    w.park_car(0, ParkingSpot::Road(road, 0));
    journey(&mut w, 0, job, Activity::Work);
    w.tick();
    assert!(w.parking.walk_to_car[0]);
    (w, node, job)
}

#[test]
fn a_nearby_garage_needs_a_way_in_and_out_by_car() {
    use crate::road::RoadClass;
    use crate::world::GarageKind;

    let mut w = town();
    isolate(&mut w);
    let c = (0..w.citizens.active.len() as u32)
        .find(|&c| crate::citizen::Traits::of(w.cfg.seed, c).parking_walk_m() > 200.0)
        .unwrap();
    driver(&mut w, c);
    let home = w.home_building(c);
    w.parking.building_stalls[home as usize] = 0;
    let a = w.roads.add_node(0.0, -72.0);
    let b = w.roads.add_node(120.0, -72.0);
    assert!(w.roads.add_road(a, b, RoadClass::Main));
    w.sync_roads();
    assert!(w.apply(Command::PlaceGarage {
        kind: GarageKind::SurfaceLot,
        x: 60.0,
        y: -51.0,
    }));

    let try_parking = |w: &mut World| {
        w.unpark_car(c);
        w.parking.curb_stalls.fill([0; 2]);
        w.park_at_home(c, home);
        w.parking.parked_at[c as usize]
    };
    assert_eq!(try_parking(&mut w), None, "garage on an island");
    let origin = w.roads.nearest_node(0.0, 0.0, 1.0).unwrap();
    assert!(w.roads.add_road(origin, a, RoadClass::Pedestrian));
    let link = w.roads.road_slots() as u32 - 1;
    w.sync_roads();
    w.sync_roadside();
    assert_eq!(try_parking(&mut w), None, "only a footpath to the garage");
    w.roads.set_class(link, RoadClass::Main);
    w.sync_roads();
    w.sync_roadside();
    assert_eq!(try_parking(&mut w), Some(ParkingSpot::Garage(0)));
    let mut loaded = World::load(&w.save().unwrap()).unwrap();
    assert_eq!(try_parking(&mut loaded), Some(ParkingSpot::Garage(0)));
}

#[test]
fn an_isolated_stall_does_not_erase_the_driving_route_when_the_walk_fails() {
    let mut w = town();
    isolate(&mut w);
    driver(&mut w, 0);
    let job = distant(&w, 0);
    let a = w.roads.add_node(410.0, 0.0);
    let b = w.roads.add_node(530.0, 0.0);
    assert!(w.roads.add_road(a, b, crate::road::RoadClass::Street));
    w.sync_roads();
    w.sync_roadside();
    let island = w.roads.out_lanes(a)[0] / 2;
    w.park_car(0, ParkingSpot::Road(island, 0));
    journey(&mut w, 0, job, Activity::Work);
    w.plan_paths();
    let agent = w.citizens.agent[0].unwrap() as usize;
    assert_eq!(w.agents.state[agent], AgentState::Entering);
    assert!(!w.agents.path[agent].is_empty());
    w.enter_lanes();
    assert_eq!(w.agents.state[agent], AgentState::Driving);
}

#[test]
fn a_pedestrian_link_to_the_parked_car_does_not_trap_its_owner() {
    use crate::road::RoadClass;
    let mut w = town();
    isolate(&mut w);
    driver(&mut w, 0);
    let job = distant(&w, 0);
    assign_job(&mut w, 0, job);
    let origin = w.roads.nearest_node(0.0, 0.0, 1.0).unwrap();
    let a = w.roads.add_node(0.0, -72.0);
    let b = w.roads.add_node(120.0, -72.0);
    assert!(w.roads.add_road(origin, a, RoadClass::Street));
    let link = w.roads.road_slots() as u32 - 1;
    assert!(w.roads.add_road(a, b, RoadClass::Street));
    w.sync_roads();
    w.sync_roadside();
    let stall = ParkingSpot::Road(link + 1, 0);
    w.park_car(0, stall);
    w.roads.set_class(link, RoadClass::Pedestrian);
    w.sync_roads();
    w.sync_roadside();
    assert_eq!(w.parking.parked_at[0], Some(stall));
    journey(&mut w, 0, job, Activity::Work);
    w.tick();
    assert!(!w.parking.walk_to_car[0]);
    assert_ne!(w.parking.parked_at[0], Some(stall));
    for _ in 0..3000 {
        if w.citizens.destination[0].is_none() {
            break;
        }
        w.tick();
    }
    assert_eq!(w.citizens.location[0], job);
}

#[test]
fn changing_to_walking_during_pickup_does_not_repeat_the_walk() {
    let (mut w, _, job) = collect_car();
    let a = w.citizens.agent[0].unwrap() as usize;
    for _ in 0..3000 {
        if w.agents.state[a] == AgentState::AwaitingPath {
            break;
        }
        w.tick();
    }
    assert!(w.parking.walk_to_car[0]);
    assert_eq!(w.agents.state[a], AgentState::AwaitingPath);
    let spot = w.parking.parked_at[0];
    w.citizens.car_out[0] = false;
    w.plan_paths();
    assert!(!w.parking.walk_to_car[0]);
    assert_eq!(w.parking.parked_at[0], spot);
    for _ in 0..6000 {
        if w.citizens.destination[0].is_none() {
            break;
        }
        w.tick();
    }
    assert_eq!(w.citizens.location[0], job);
}

#[test]
fn drive_begins_where_the_car_was_collected_even_after_a_save() {
    let (mut w, parked, job) = collect_car();
    let a = w.citizens.agent[0].unwrap() as usize;
    for _ in 0..3000 {
        if w.agents.state[a] == AgentState::AwaitingPath {
            break;
        }
        w.tick();
    }
    assert_eq!(w.agents.state[a], AgentState::AwaitingPath);
    let mut loaded = World::load(&w.save().unwrap()).unwrap();
    for world in [&mut w, &mut loaded] {
        world.plan_paths();
        assert_eq!(world.agents.state[a], AgentState::Entering);
        let first = world.agents.path[a][0];
        assert_eq!(world.roads.lane_from[first as usize], parked);
        assert_eq!(world.citizens.destination[0], Some(job));
        assert!(!world.parking.walk_to_car[0]);
        assert!(world.parking.parked_at[0].is_none());
    }
    assert_eq!(w.state_hash(), loaded.state_hash());
}

#[test]
fn eviction_during_pickup_does_not_finish_the_journey_at_the_empty_stall() {
    let (mut w, _, job) = collect_car();
    let before = w.totals.trips_completed;
    let spot = w.parking.parked_at[0].unwrap();
    w.evict_spot(spot);
    for _ in 0..3000 {
        w.tick();
        if w.agents.state[w.citizens.agent[0].unwrap() as usize] == AgentState::Dormant {
            break;
        }
    }
    assert_eq!(w.citizens.destination[0], Some(job));
    assert_eq!(w.citizens.location[0], w.home_building(0));
    assert_eq!(w.totals.trips_completed, before);
    assert_eq!(
        w.agents.state[w.citizens.agent[0].unwrap() as usize],
        AgentState::Dormant
    );
    assert!(w.citizens.due[0] > w.totals.tick && w.citizens.due[0] < u64::MAX);
}

/// Set the driver off while work still has room; a full lot on arrival forces a parking search.
fn commute() -> (World, u32) {
    let mut w = town();
    isolate(&mut w);
    driver(&mut w, 0);
    let job = distant(&w, 0);
    assign_job(&mut w, 0, job);
    w.unpark_car(0);
    w.parking.building_stalls[job as usize] = 1;
    journey(&mut w, 0, job, Activity::Work);
    w.tick();
    let a = w.citizens.agent[0].unwrap() as usize;
    assert_eq!(w.agents.state[a], AgentState::Driving);
    w.parking.building_stalls[job as usize] = 0;
    (w, job)
}

#[test]
fn a_stall_change_invalidates_occupancy_but_not_the_layout_or_city_hash() {
    let mut w = town();
    isolate(&mut w);
    w.unpark_car(0);
    let home = w.home_building(0);
    let before = w.state_hash();
    let layout = w.parking.version;
    let empty = w.parking.activity_version;
    let used = w.parking.building_used[home as usize];
    w.park_car(0, ParkingSpot::Building(home));
    assert_eq!(w.parking.building_used[home as usize], used + 1);
    let occupied = w.parking.activity_version;
    assert_ne!(occupied, empty);
    w.unpark_car(0);
    assert_eq!(w.parking.building_used[home as usize], used);
    let free = w.parking.activity_version;
    assert_ne!(free, occupied);
    w.unpark_car(0);
    assert_eq!(w.parking.activity_version, free);
    assert_eq!(w.parking.version, layout);
    assert_eq!(w.state_hash(), before);
}

#[test]
fn driving_then_walking_counts_once_at_the_door() {
    let (mut w, job) = commute();
    let before = w.totals.trips_completed;
    let walks = w.totals.walks_completed;
    let mut parked = false;
    for _ in 0..3000 {
        w.tick();
        if w.citizens.destination[0].is_none() {
            break;
        }
        parked |= w.parking.walk_from_car[0];
        assert_eq!(w.totals.trips_completed, before);
    }
    assert!(parked);
    assert_eq!(w.citizens.location[0], job);
    assert_eq!(w.totals.trips_completed, before + 1);
    assert_eq!(w.totals.walks_completed, walks + 1);
}

#[test]
fn cruising_in_search_of_a_stall_is_not_an_arrival() {
    let (mut w, job) = commute();
    w.parking.curb_stalls.fill([0; 2]);
    let before = w.totals.trips_completed;
    let mut legs = 0;
    for _ in 0..3000 {
        w.tick();
        if w.citizens.destination[0].is_none() {
            break;
        }
        legs = legs.max(w.parking.cruising[0]);
        assert_eq!(w.totals.trips_completed, before);
    }
    assert_eq!(legs, 3);
    assert_eq!(w.citizens.location[0], job);
    assert_eq!(w.totals.trips_completed, before + 1);
    assert!(w.parking.citizen_struggled(0));
}
