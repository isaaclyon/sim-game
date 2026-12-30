//! What hills do to a town (ADR 0100): roads up them cost more, cars and walkers are slower uphill,
//! homes with a view are worth more, and all of it survives a save.
use sim::land::MapKind;
use sim::road::RoadClass::Street;
use sim::{Command, Config, World};

fn hilly() -> World {
    let cfg = Config {
        seed: 3,
        ..Config::default()
    };
    let mut w = World::on_map(MapKind::Hills, cfg, 60, 60);
    assert!(w.apply(Command::UnlockAll));
    w
}

/// Two points 300 m apart, the first well below the second, on dry land away from the edges.
fn slope(w: &World) -> [(f32, f32); 2] {
    let [x0, y0, x1, y1] = w.bounds();
    let mut best = (0.0, [(0.0, 0.0); 2]);
    let mut y = y0 + 1000.0;
    while y < y1 - 1000.0 {
        let mut x = x0 + 1000.0;
        while x < x1 - 1300.0 {
            let ends = [(x, y), (x + 300.0, y)];
            let rise = w.land.height(ends[1]) - w.land.height(ends[0]);
            if rise > best.0 && w.road_cost(x, y, x + 300.0, y, Street).is_some() {
                best = (rise, ends);
            }
            x += 100.0;
        }
        y += 100.0;
    }
    assert!(best.0 > 25.0, "no slope: {}", best.0);
    best.1
}

fn build(w: &mut World, [a, b]: [(f32, f32); 2]) {
    assert!(w.apply(Command::BuildRoad {
        ax: a.0,
        ay: a.1,
        bx: b.0,
        by: b.1,
        class: Street,
    }));
}

#[test]
fn a_street_uphill_costs_more_and_cars_climb_it_slowly() {
    let mut w = hilly();
    let ends = slope(&w);
    let cost = |w: &World| w.road_cost(ends[0].0, ends[0].1, ends[1].0, ends[1].1, Street);
    let level = World::empty(Config::default(), 60, 60);
    let (dear, plain) = (cost(&w).unwrap(), cost(&level).unwrap());
    // The empty map is a village, where roads cost half.
    assert!(dear * 2 > plain * 5, "{dear} against {plain}");
    let before = w.money().balance;
    build(&mut w, ends);
    assert_eq!(before - w.money().balance, dear);

    // The road was drawn uphill.
    let speed = |l: u32| w.roads.lane_speed[l as usize];
    assert!(speed(0) < 0.8 * speed(1));
    assert_eq!(speed(1), Street.speed());
}

#[test]
fn a_hilly_town_comes_back_from_a_save_as_it_was() {
    let mut w = hilly();
    let ends = slope(&w);
    build(&mut w, ends);
    let [(x0, y), (x1, _)] = ends;
    for leg in [
        [(x1, y), (x1, y + 90.0)],
        [(x1, y + 90.0), (x0, y + 90.0)],
        [(x0, y + 90.0), (x0, y)],
    ] {
        build(&mut w, leg);
    }
    assert!(w.apply(Command::FillBlock {
        x: x0 + 150.0,
        y: y + 45.0,
        zone: sim::Zone::ResidentialLow
    }));
    for _ in 0..3000 {
        w.tick();
    }
    let mut back = World::load(&w.save().unwrap()).unwrap();
    assert_eq!(back.state_hash(), w.state_hash());
    assert_eq!(back.land.heights(), w.land.heights());
    assert_eq!(back.roads.lane_speed, w.roads.lane_speed);
    for _ in 0..3000 {
        w.tick();
        back.tick();
    }
    assert_eq!(back.state_hash(), w.state_hash());
}

#[test]
fn a_home_with_a_view_is_worth_more() {
    let w = hilly();
    let land = |p: (f32, f32)| w.pollution_at(p.0, p.1).unwrap().land_value;
    // The town starts on the floor of the valley.
    let [x0, y0, x1, y1] = w.bounds();
    let low = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let [_, high] = slope(&w);
    assert!(land(high) > land(low));
}
