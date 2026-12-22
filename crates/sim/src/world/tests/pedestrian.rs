//! Pedestrian streets (ADR 0068).
use super::*;
use crate::agents::AgentState;
use crate::world::SITE_ON_FOOT;
use crate::world::advice::Need;
use crate::world::pollution::PEDESTRIAN_BOOST;
use crate::zone::Zone;

/// `blocks` × `blocks` 120 m blocks of streets in a town that can pay for anything.
fn town(blocks: u32) -> World {
    let mut w = World::new(
        Config {
            ignore_demand: true,
            ..Config::default()
        },
        RoadNetwork::generate_lattice(blocks + 1, blocks + 1, 120.0),
        Rng::new(5),
    );
    w.treasury.balance = 10_000_000;
    w.sync_roads();
    w
}

fn close(x: f32, y: f32) -> Command {
    Command::SetRoadClass {
        x,
        y,
        class: RoadClass::Pedestrian,
    }
}

fn run(w: &mut World, ticks: u32) {
    for _ in 0..ticks {
        w.tick();
    }
}

fn road(w: &World, x: f32, y: f32) -> u32 {
    crate::snap::bulldoze_target(&w.roads, x, y).unwrap()
}

/// Agents in `state` on road `road`.
fn on(w: &World, road: u32, state: AgentState) -> usize {
    (0..w.agents.len())
        .filter(|&a| w.agents.state[a] == state && w.agents.lane[a] / 2 == road)
        .count()
}

fn homes_and_work(w: &mut World) {
    for (x, y, zone) in [
        (60.0, 60.0, Zone::ResidentialLow),
        (180.0, 60.0, Zone::CommercialLow),
        (60.0, 180.0, Zone::ResidentialLow),
        (180.0, 180.0, Zone::IndustrialLow),
    ] {
        assert!(w.apply(Command::FillBlock { x, y, zone }));
    }
}

#[test]
fn cars_leave_a_street_that_closes_and_people_walk_down_it() {
    let mut w = town(2);
    homes_and_work(&mut w);
    assert!(w.apply(Command::SpawnAgents { count: 60 }));
    run(&mut w, 6_000);
    let r = road(&w, 60.0, 120.0);
    for _ in 0..5_000 {
        if on(&w, r, AgentState::Driving) > 0 {
            break;
        }
        w.tick();
    }
    assert!(
        on(&w, r, AgentState::Driving) > 0,
        "a street with cars on it"
    );
    assert!(w.apply(close(60.0, 121.0)));
    let mut walkers = 0;
    let before = w.stats().trips_completed;
    for _ in 0..12_000 {
        assert_eq!(on(&w, r, AgentState::Driving), 0);
        walkers += on(&w, r, AgentState::Walking);
        w.tick();
    }
    assert!(walkers > 0);
    assert!(w.stats().trips_completed > before + 20, "life goes on");
    let copy = World::load(&w.save().unwrap()).unwrap();
    assert_eq!(copy.state_hash(), w.state_hash());

    // And it can open again.
    assert!(w.apply(Command::SetRoadClass {
        x: 60.0,
        y: 121.0,
        class: RoadClass::Street
    }));
    let mut cars = 0;
    for _ in 0..12_000 {
        w.tick();
        cars += on(&w, r, AgentState::Driving);
    }
    assert!(cars > 0);
}

#[test]
fn people_walk_half_as_far_again_and_homes_there_are_worth_more() {
    let mut w = town(2);
    homes_and_work(&mut w);
    run(&mut w, 6_000);
    let (home, land, _) = w
        .buildings
        .active_buildings()
        .filter(|&b| w.buildings.zone[b as usize] == Zone::ResidentialLow)
        .filter(|&b| w.building_access(b).unwrap().0 == road(&w, 60.0, 120.0))
        .map(|b| {
            let (land, site) = w.home_site(b).unwrap();
            (b, land, site)
        })
        .next()
        .unwrap();
    let shop = w
        .buildings
        .active_buildings()
        .find(|&b| w.buildings.zone[b as usize] == Zone::CommercialLow)
        .unwrap();
    let far = w.front_distance(home, shop);
    assert!(!w.walkable(home, shop, far / 1.4));
    assert!(w.apply(close(60.0, 121.0)));
    assert!(w.walkable(home, shop, far / 1.4) && w.walkable(shop, home, far / 1.4));
    assert!(!w.walkable(home, shop, far / 1.6));
    run(&mut w, 3_000);
    let (now, site) = w.home_site(home).unwrap();
    assert!(now > land, "{land} to {now}");
    assert_ne!(site & SITE_ON_FOOT, 0);
}

#[test]
fn a_corner_without_cars_is_warned_about_and_its_people_walk() {
    let mut w = town(2);
    homes_and_work(&mut w);
    run(&mut w, 6_000);
    let mut out = Vec::new();
    // Three of the four streets at the middle: cars still reach it along the last.
    for (x, y) in [(60.0, 121.0), (180.0, 121.0), (121.0, 60.0)] {
        w.write_class_cut_off(x, y, RoadClass::Pedestrian, &mut out);
        assert!(out.is_empty(), "{out:?}");
        assert!(w.apply(close(x, y)));
    }
    w.write_class_cut_off(121.0, 180.0, RoadClass::Pedestrian, &mut out);
    assert!(out[0] > 0.0);
    assert!(w.apply(close(121.0, 180.0)));
    assert!(w.advice().iter().any(|a| a.need == Need::CarAccess));
    let before = w.stats().trips_completed;
    run(&mut w, 15_000);
    assert!(w.stats().trips_completed > before + 20);
}

#[test]
fn a_village_has_none() {
    let mut w = World::empty(Config::default(), 10, 10);
    assert!(!w.apply(Command::BuildRoad {
        ax: 0.0,
        ay: 0.0,
        bx: 100.0,
        by: 0.0,
        class: RoadClass::Pedestrian
    }));
}

#[test]
fn where_lots_share_a_cell_the_better_street_counts_whichever_came_first() {
    // Off the origin, so lots on both streets of the crossing share pollution cells.
    let build = |first: RoadClass, second: RoadClass| {
        let mut w = World::empty(Config::default(), 40, 40);
        assert!(w.apply(Command::UnlockAll));
        for (ax, ay, bx, by, class) in [
            (-140.0, 10.0, 160.0, 10.0, first),
            (10.0, -140.0, 10.0, 160.0, second),
            (-140.0, -140.0, 160.0, -140.0, RoadClass::Street),
            (160.0, -140.0, 160.0, 160.0, RoadClass::Street),
            (160.0, 160.0, -140.0, 160.0, RoadClass::Street),
            (-140.0, 160.0, -140.0, -140.0, RoadClass::Street),
        ] {
            assert!(w.apply(Command::BuildRoad {
                ax,
                ay,
                bx,
                by,
                class
            }));
        }
        for (x, y) in [(40.0, 40.0), (-20.0, 40.0), (40.0, -20.0), (-20.0, -20.0)] {
            w.apply(Command::FillBlock {
                x,
                y,
                zone: Zone::ResidentialLow,
            });
        }
        w.tick();
        w
    };
    for (a, b) in [
        (RoadClass::TreeLined, RoadClass::Pedestrian),
        (RoadClass::Pedestrian, RoadClass::TreeLined),
    ] {
        let w = build(a, b);
        let boost = w.street_boosts();
        let cells = |class| -> Vec<usize> {
            w.lots
                .active_lots()
                .filter(|&l| w.lot_street(l) == class)
                .flat_map(|l| w.lots.cells(l))
                .map(|&cell| w.pollution.cell_of_zone_cell(cell, w.zones.cols))
                .collect()
        };
        let trees = cells(RoadClass::TreeLined);
        let paved = cells(RoadClass::Pedestrian);
        assert!(paved.iter().any(|c| trees.contains(c)), "a shared cell");
        assert!(paved.iter().all(|&c| boost[c] == PEDESTRIAN_BOOST));
    }
}
