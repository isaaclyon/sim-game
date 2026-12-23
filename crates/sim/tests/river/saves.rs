//! Land in saves, hashes and command logs.
use sim::land::MapKind;
use sim::replay::Start;
use sim::road::RoadClass::Street;
use sim::{Command, CommandLog, Config, World};

use crate::Site;

#[test]
fn a_saved_river_is_the_same_river() {
    let mut s = Site::new(4);
    let far = s.width + 60.0;
    assert!(s.road((-60.0, 0.0), (far, 0.0), Street));
    let bytes = s.w.save().unwrap();
    let mut back = World::load(&bytes).unwrap();
    let shape = |w: &World| {
        let (mut river, mut bridges) = (Vec::new(), Vec::new());
        w.land.write_river(&mut river);
        w.write_bridges(&mut bridges);
        (river, bridges)
    };
    assert!(shape(&back) == shape(&s.w) && !shape(&back).0.is_empty());
    assert_eq!(back.state_hash(), s.w.state_hash());
    assert_eq!(back.money(), s.w.money());
    // The land still has its say.
    assert!(!back.apply(s.line((-60.0, 90.0), (s.width / 2.0, 90.0), Street)));
    assert!(back.save().unwrap() == bytes);
}

#[test]
fn a_flat_map_costs_a_save_nothing_and_a_river_map_little() {
    let size = |w: World| w.save().unwrap().len();
    let flat = size(World::empty(Config::default(), 60, 60));
    let river = size(World::river(Config::default(), 60, 60));
    assert!(river - flat < 300_000, "{river} and {flat}");
}

#[test]
fn a_flat_map_has_no_edge_and_no_bridges() {
    let mut w = World::empty(Config::default(), 20, 20);
    assert!(w.land.is_flat());
    let b = w.bounds();
    let y = b[1] - 200.0;
    let cost = w.road_cost(0.0, y, 100.0, y, Street);
    assert_eq!(cost, Some(500));
    assert!(w.apply(Command::BuildRoad {
        ax: 0.0,
        ay: y,
        bx: 100.0,
        by: y,
        class: Street
    }));
}

#[test]
fn a_command_log_starts_on_the_same_river() {
    let mut log = CommandLog::on_map(MapKind::River, 4, 60, 60);
    let mut w = log.world();
    let s = Site::new(4);
    let road = s.line((-60.0, 0.0), (s.width + 60.0, 0.0), Street);
    assert!(log.apply(&mut w, road));
    let back = CommandLog::parse(&log.to_string()).unwrap();
    assert_eq!((back.start, &back), (Start::Map(MapKind::River), &log));
    let mut again = back.world();
    back.advance(&mut again, 0, back.end);
    assert_eq!(again.state_hash(), w.state_hash());
    assert_ne!(
        log.world().state_hash(),
        CommandLog::empty(4, 60, 60).world().state_hash()
    );
}
