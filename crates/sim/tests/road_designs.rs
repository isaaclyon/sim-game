//! Roads built to the player's own designs (ADR 0084), through commands and saves.

use sim::road::{Layout, RoadClass, StripKind};
use sim::{Command, Config, World, Zone};

/// `[kind, back, width]` per strip.
fn layout(main: bool, strips: &[[u8; 3]]) -> Layout {
    Layout::from_flat(main, strips.as_flattened()).expect("known kinds")
}

/// One lane back, a median, a car lane and a bus lane on.
fn uneven() -> Layout {
    layout(true, &[[0, 1, 30], [4, 0, 10], [0, 0, 30], [1, 0, 30]])
}

fn town() -> World {
    let mut w = World::empty(Config::default(), 12, 12);
    assert!(w.apply(Command::UnlockAll));
    w
}

fn define(w: &mut World, layout: Layout) -> RoadClass {
    assert!(w.apply(Command::DefineRoad {
        layout: layout.clone()
    }));
    let number = w.design_number(&layout).expect("just defined");
    w.class_of(16 + 2 * u32::from(number)).expect("known")
}

fn road(a: (f32, f32), b: (f32, f32), class: RoadClass) -> Command {
    Command::BuildRoad {
        ax: a.0,
        ay: a.1,
        bx: b.0,
        by: b.1,
        class,
    }
}

#[test]
fn designs_wait_for_the_town_and_are_kept_once() {
    let mut village = World::empty(Config::default(), 12, 12);
    let cmd = Command::DefineRoad { layout: uneven() };
    assert!(!village.apply(cmd.clone()));
    let mut w = town();
    let hash = w.state_hash();
    let class = define(&mut w, uneven());
    assert_ne!(w.state_hash(), hash, "designs are state");
    assert!(!w.apply(cmd), "the city has it already");
    assert_eq!(w.designs().count(), 1);
    let village_road = road((0.0, 0.0), (200.0, 0.0), class);
    assert!(!village.apply(village_road), "that city has no such design");
    // A design is no edit to undo.
    assert!(!w.apply(Command::Undo));
}

#[test]
fn a_design_draws_costs_reclasses_turns_round_and_undoes() {
    let mut w = town();
    let class = define(&mut w, uneven());
    // 1 + 1 cars, a bus lane, a median and main road behaviour: $23.50 a metre.
    assert_eq!(w.road_cost(0.0, 0.0, 200.0, 0.0, class), Some(4700));
    assert!(w.apply(road((0.0, 0.0), (200.0, 0.0), class)));
    assert_eq!(w.roads.road_class(0), class);
    assert!(w.roads.tracks(0) == 2 && w.roads.tracks(1) == 1);
    assert!(w.roads.keeps_kerb(0) && !w.roads.keeps_kerb(1));
    // The same design again turns it round.
    let again = Command::SetRoadClass {
        x: 100.0,
        y: 0.0,
        class,
    };
    assert_eq!(w.class_cost(100.0, 0.0, class), Some(0));
    assert!(w.apply(again.clone()));
    assert_eq!(w.roads.road_class(0), class.flipped());
    assert!(w.apply(Command::Undo));
    assert_eq!(w.roads.road_class(0), class);
    assert!(w.apply(Command::Redo));
    assert_eq!(w.roads.road_class(0), class.flipped());
    // Drawing over it the other way round leaves it be; along it, turns it back.
    assert_eq!(w.road_cost(200.0, 0.0, 0.0, 0.0, class), None);
    assert!(w.apply(road((0.0, 0.0), (200.0, 0.0), class)));
    assert_eq!(w.roads.road_class(0), class);
    // A longer road of the same design in line joins it (ADR 0040), but not one turned round.
    assert!(w.apply(road((200.0, 0.0), (400.0, 0.0), class)));
    assert_eq!(w.roads.road_count(), 1);
    assert!(w.apply(road((600.0, 0.0), (400.0, 0.0), class)));
    assert_eq!(w.roads.road_count(), 2);
    // Grids and curves take designs too.
    let grid = Command::BuildGrid {
        ox: 0.0,
        oy: 300.0,
        ux: 1.0,
        uy: 0.0,
        cell: 80.0,
        cols: 2,
        rows: 2,
        class,
        bend: false,
    };
    assert!(w.apply(grid));
    assert!(w.apply(Command::BuildCurve {
        ax: 0.0,
        ay: 0.0,
        cx: -100.0,
        cy: 0.0,
        bx: -100.0,
        by: -100.0,
        class,
        chain: false,
    }));
    assert!(w.apply(Command::Undo) && w.apply(Command::Redo));
}

#[test]
fn a_one_way_design_warns_about_who_it_cuts_off() {
    let mut w = town();
    let one_way = define(&mut w, layout(false, &[[2, 1, 14], [0, 0, 40]]));
    assert!(one_way.is_one_way());
    // A loop of houses at the end of the road that is to close one way.
    let corners = [
        (120.0, 0.0),
        (240.0, 0.0),
        (240.0, 120.0),
        (120.0, 120.0),
        (120.0, 0.0),
    ];
    assert!(w.apply(road((0.0, 0.0), corners[0], RoadClass::Street)));
    for ends in corners.windows(2) {
        assert!(w.apply(road(ends[0], ends[1], RoadClass::Street)));
    }
    assert!(w.apply(road((0.0, 0.0), (0.0, -500.0), RoadClass::Main)));
    assert!(w.apply(road((0.0, -500.0), (500.0, -500.0), RoadClass::Main)));
    assert!(w.apply(road((0.0, 0.0), (-500.0, 0.0), RoadClass::Main)));
    assert!(w.apply(Command::FillBlock {
        x: 180.0,
        y: 60.0,
        zone: Zone::ResidentialLow,
    }));
    for _ in 0..3000 {
        w.tick();
    }
    assert!(w.buildings.active_buildings().count() > 0);
    let mut out = Vec::new();
    w.write_class_cut_off(60.0, 0.0, one_way, &mut out);
    assert!(out.first().is_some_and(|&n| n > 0.0), "{out:?}");
}

#[test]
fn designs_names_and_undo_survive_a_save() {
    let mut w = town();
    let class = define(&mut w, uneven());
    assert!(w.label_design(0, "  Elm \n Avenue ", false));
    assert!(!w.label_design(1, "Nothing", false));
    assert!(w.apply(road((0.0, 0.0), (200.0, 0.0), class)));
    assert!(w.apply(road((200.0, 0.0), (0.0, 0.0), class))); // Turned round.
    let mut back = World::load(&w.save().unwrap()).unwrap();
    assert_eq!(back.state_hash(), w.state_hash());
    assert_eq!(back.designs().next().unwrap().1.name, "Elm Avenue");
    assert_eq!(back.roads.road_class(0), class.flipped());
    assert!(back.apply(Command::Undo));
    assert_eq!(back.roads.road_class(0), class);
}

/// Traffic crosses from two lanes to one and back, uses every kind of lane, and keeps moving.
#[test]
fn a_town_on_designed_roads_keeps_moving() {
    let mut w = town();
    let avenue = define(&mut w, uneven());
    let local = define(
        &mut w,
        layout(false, &[[2, 1, 14], [0, 1, 30], [3, 0, 14], [0, 0, 30]]),
    );
    let one_way = define(&mut w, layout(false, &[[0, 0, 36], [5, 0, 4], [2, 0, 14]]));
    let classes = [avenue, local, RoadClass::Main, one_way, RoadClass::Street];
    for i in 0..5 {
        let at = i as f32 * 100.0;
        assert!(w.apply(road((-60.0, at), (460.0, at), classes[i])));
        assert!(w.apply(road((at, -60.0), (at, 460.0), classes[(i + 2) % 5])));
    }
    assert!(w.apply(Command::SpawnAgents { count: 400 }));
    for t in 0..24_000 {
        w.tick();
        if t == 12_000 {
            let mut back = World::load(&w.save().unwrap()).unwrap();
            let mut same = World::load(&w.save().unwrap()).unwrap();
            for _ in 0..200 {
                back.tick();
                same.tick();
            }
            assert_eq!(back.state_hash(), same.state_hash());
        }
    }
    let s = w.stats();
    assert!(s.trips_completed > 1000, "{} trips", s.trips_completed);
    assert!(
        s.despawned_stuck * 50 < s.trips_completed,
        "{} of {} gave up",
        s.despawned_stuck,
        s.trips_completed
    );
}

#[test]
fn unknown_strips_are_no_layout() {
    assert!(Layout::from_flat(false, &[9, 0, 30]).is_none());
    assert!(Layout::from_flat(false, &[0, 0]).is_none());
    assert_eq!(StripKind::from_u8(5), Some(StripKind::Barrier));
}
