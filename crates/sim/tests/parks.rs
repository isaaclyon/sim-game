//! Public spaces are service buildings with no jobs. Their sites survive road edits and saves.
use sim::{Command, CommandLog, Config, World, Zone, road::RoadClass, world::ParkKind};
fn street() -> World {
    let mut w = World::empty(Config::default(), 10, 10);
    assert!(w.apply(Command::BuildRoad {
        ax: 0.,
        ay: 0.,
        bx: 480.,
        by: 0.,
        class: RoadClass::Street
    }));
    w
}
fn park(kind: ParkKind, x: f32) -> Command {
    Command::PlacePark { kind, x, y: 10. }
}
#[test]
fn parks_log() {
    let log = CommandLog::parse(include_str!("replays/parks.cmdlog")).unwrap();
    let w = log.replay();
    assert_eq!(w.parks.ids().count(), 4);
    let loaded = World::load(&w.save().unwrap()).unwrap();
    assert_eq!(loaded.state_hash(), w.state_hash());
    assert_eq!(loaded.save().unwrap(), w.save().unwrap());
}
#[test]
fn price_site_and_history() {
    for kind in ParkKind::ALL {
        let mut w = street();
        let mut out = vec![];
        let start = w.money();
        w.write_park_preview(kind, 80., 10., &mut out);
        assert_eq!(out.len(), 11);
        assert_eq!(out[0], 0.);
        assert!(w.apply(park(kind, 80.)));
        let after = w.money();
        assert_eq!(start.balance - after.balance, kind.price().0);
        assert_eq!(after.upkeep - start.upkeep, kind.price().1);
        let b = w.parks.building[0];
        assert!(w.building_accepts_assignments(b));
        assert_eq!(w.park_kind(b), Some(kind));
        let info = w.building_info(b).unwrap();
        assert_eq!((info.zone, info.jobs), (Zone::PublicSpace, 0));
        assert!(!w.apply(park(kind, 80.)));
        assert!(!w.apply(Command::PlaceStation { x: 80., y: 10. }));
        assert!(w.apply(Command::Undo));
        assert_eq!(w.money(), start);
        assert_eq!(w.park_kind(b), None);
        assert!(w.apply(Command::Redo));
        assert_eq!(w.money(), after);
        let mut w = World::load(&w.save().unwrap()).unwrap();
        assert!(w.apply(Command::DeleteRoad { x: 80., y: 15. }));
        assert_eq!(w.parks.ids().count(), 0);
        assert!(w.apply(Command::Undo));
        assert_eq!(w.parks.ids().count(), 1);
    }
}
#[test]
fn value_fades_and_does_not_stack() {
    let mut w = street();
    let at = |w: &World, x| w.pollution_at(x, 14.).unwrap().land_value;
    let base = at(&w, 80.);
    assert!(w.apply(park(ParkKind::Pocket, 80.)));
    for _ in 0..100 {
        w.tick();
    }
    let near = at(&w, 80.);
    assert!(near > at(&w, 144.) && at(&w, 144.) > base);
    assert_eq!(base, at(&w, 240.));
    assert!(w.apply(park(ParkKind::Pocket, 98.)));
    for _ in 0..100 {
        w.tick();
    }
    assert_eq!(near, at(&w, 80.));
}
