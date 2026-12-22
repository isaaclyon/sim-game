//! Tree-lined streets (ADR 0062): quieter than a street with the same traffic, worth more to
//! the lots on them, and a little dearer.
use sim::rng::Rng;
use sim::road::{RoadClass, RoadNetwork, STREET_SPEED};
use sim::world::{SITE_TREES, START_FUNDS};
use sim::{Command, Config, Era, World, Zone};

fn lattice(seed: u64) -> World {
    World::new(
        Config {
            ignore_demand: true,
            ..Config::default()
        },
        RoadNetwork::generate_lattice(4, 3, 120.0),
        Rng::new(seed),
    )
}

fn advance(w: &mut World, seconds: u32) {
    for _ in 0..seconds * 10 {
        w.tick();
    }
}

/// Gives every road of the lattice the class, one click each.
fn plant_trees(w: &mut World) {
    w.add_funds_for_bench(1_000_000);
    let roads: Vec<_> = w.roads.active_roads().collect();
    for r in roads {
        let mid = w.roads.lane_len[2 * r as usize] / 2.0;
        let (x, y) = w.roads.lane_point(2 * r, mid, 0.0);
        w.apply(Command::SetRoadClass {
            x,
            y,
            class: RoadClass::TreeLined,
        });
    }
    let all = |r| w.roads.road_class(r) == RoadClass::TreeLined;
    assert!(w.roads.active_roads().all(all));
}

#[test]
fn a_village_can_build_one_at_street_speed_for_more_than_a_street() {
    let mut w = World::empty(Config::default(), 20, 20);
    assert_eq!(w.era(), Era::Village);
    let road = |class| Command::BuildRoad {
        ax: 0.0,
        ay: 0.0,
        bx: 200.0,
        by: 0.0,
        class,
    };
    let quote = |class| w.road_cost(0.0, 0.0, 200.0, 0.0, class);
    // Half the town's $10 and $16 a metre.
    assert_eq!(quote(RoadClass::Street), Some(1000));
    assert_eq!(quote(RoadClass::TreeLined), Some(1600));
    assert!(w.apply(road(RoadClass::Street)));
    assert!(w.apply(road(RoadClass::TreeLined)), "planting along it");
    assert_eq!(w.money().balance, START_FUNDS - 1600, "pays the difference");
    assert_eq!(w.money().upkeep, 16);
    let r = w.roads.active_roads().next().unwrap();
    assert_eq!(w.roads.road_class(r), RoadClass::TreeLined);
    assert_eq!(w.roads.lane_speed[2 * r as usize], STREET_SPEED);
}

#[test]
fn trees_halve_the_noise_of_the_same_traffic() {
    let noise = |trees: bool, seed: u64| {
        let mut w = lattice(seed);
        if trees {
            plant_trees(&mut w);
        }
        w.apply(Command::SpawnAgents { count: 60 });
        advance(&mut w, 600);
        let s = w.pollution_at(120.0, 120.0).unwrap();
        (s.noise, s.air)
    };
    // Speeds are the same, so both towns drive much the same trips. Calm streets feel longer, so
    // turns weigh less there and some drivers go another way (ADR 0071): hence several towns.
    let mean = |trees| {
        (1..=8).fold((0.0, 0.0), |sum, seed| {
            let (noise, air) = noise(trees, seed);
            (sum.0 + noise / 8.0, sum.1 + air / 8.0)
        })
    };
    let (plain, plain_air) = mean(false);
    let (quiet, quiet_air) = mean(true);
    assert!(plain > 0.05 && plain < 1.0, "{plain}");
    // Exhaust follows the traffic alone, so noise against it is what the trees change.
    let halved = (quiet / quiet_air) / (plain / plain_air);
    assert!((halved - 0.5).abs() < 0.05, "{halved}");
}

#[test]
fn lots_on_one_are_worth_more_and_the_home_says_why() {
    let homes = |trees: bool| {
        let mut w = lattice(7);
        if trees {
            plant_trees(&mut w);
        }
        assert!(w.apply(Command::FillBlock {
            x: 60.0,
            y: 60.0,
            zone: Zone::ResidentialLow,
        }));
        advance(&mut w, 300);
        let b = w.buildings.active_buildings().next().expect("a home grew");
        let info = w.building_info(b).unwrap();
        info.land.unwrap()
    };
    let (plain, plain_site) = homes(false);
    let (leafy, leafy_site) = homes(true);
    assert_eq!(plain_site & SITE_TREES, 0);
    assert_eq!(leafy_site & SITE_TREES, SITE_TREES);
    // 5% of full value, plus whatever noise the trees keep out.
    assert!((12..=20).contains(&(leafy - plain)), "{plain} to {leafy}");
}

#[test]
fn a_city_with_one_saves_and_loads() {
    let mut w = lattice(3);
    plant_trees(&mut w);
    advance(&mut w, 30);
    let back = World::load(&w.save().unwrap()).unwrap();
    assert_eq!(back.state_hash(), w.state_hash());
}
