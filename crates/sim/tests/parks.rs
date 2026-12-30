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
    // A beach goes on a shore, not beside a road.
    for kind in ParkKind::ALL.into_iter().filter(|&k| k != ParkKind::Beach) {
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

#[test]
fn preview_and_placement_agree_when_refused() {
    let mut w = street();
    let mut out = vec![];
    w.write_park_preview(ParkKind::Park, 60., 200., &mut out);
    assert_eq!(out, [1.]);
    assert!(w.apply(park(ParkKind::Park, 100.)));
    w.write_park_preview(ParkKind::Park, 90., 10., &mut out);
    assert_eq!(out[0], 6.);
    w.add_funds_for_bench(-w.money().balance);
    w.write_park_preview(ParkKind::Pocket, 320., 10., &mut out);
    assert_eq!(out[0], 5.);
    let before = w.state_hash();
    assert!(!w.apply(park(ParkKind::Pocket, 320.)));
    assert_eq!(before, w.state_hash());
}

#[test]
fn an_entrance_follows_road_removal_and_undo() {
    let mut w = street();
    assert!(w.apply(park(ParkKind::Plaza, 90.)));
    let b = w.parks.building[0];
    assert!(w.building_accepts_assignments(b));
    assert!(w.apply(Command::DeleteRoad { x: 160., y: 0. }));
    assert!(!w.building_accepts_assignments(b));
    assert!(w.apply(Command::Undo));
    assert!(w.building_accepts_assignments(b));
}

#[test]
fn a_park_clears_buildings_and_holds_its_site_when_rezoned() {
    let mut w = World::new(
        Config {
            ignore_demand: true,
            ..Config::default()
        },
        sim::road::RoadNetwork::generate_lattice(5, 3, 120.),
        sim::rng::Rng::new(3),
    );
    assert!(w.apply(Command::UnlockAll));
    assert!(w.apply(Command::FillBlock {
        x: 50.,
        y: 50.,
        zone: Zone::ResidentialLow
    }));
    for _ in 0..3000 {
        w.tick();
    }
    let standing = |w: &World| w.buildings.active_buildings().count();
    let before = standing(&w);
    assert!(w.apply(park(ParkKind::Park, 60.)));
    let at = w.parks.footprint(0);
    assert!(standing(&w) < before);
    assert!(w.apply(Command::FillBlock {
        x: 50.,
        y: 50.,
        zone: Zone::ResidentialLow
    }));
    for _ in 0..1500 {
        w.tick();
    }
    for b in w.buildings.active_buildings() {
        if b != w.parks.building[0] {
            assert!(!at.hits_ring(w.buildings.footprint(b)));
        }
    }
}

#[test]
fn a_save_with_a_dangling_park_building_is_refused() {
    let mut w = street();
    assert!(w.apply(park(ParkKind::Pocket, 90.)));
    w.parks.building[0] = u32::MAX;
    assert!(World::load(&w.save().unwrap()).is_err());
}

#[test]
fn a_shelter_on_the_sidewalk_and_a_park_behind_it_fit_in_either_order() {
    for stop_first in [true, false] {
        let mut w = street();
        assert!(w.apply(Command::UnlockAll));
        let mut commands = [
            Command::PlaceStop {
                x: 80.,
                y: 4.,
                line: 0,
            },
            park(ParkKind::Park, 80.),
        ];
        if !stop_first {
            commands.reverse();
        }
        for command in commands {
            assert!(w.apply(command));
        }
        let mut stops = vec![];
        w.write_bus_stops(&mut stops);
        assert_eq!(&stops[..2], &[80., 4.]);
        let site = w.parks.footprint(0);
        assert!(site.centre.1 - site.half > stops[1] + 2.);
    }
}
