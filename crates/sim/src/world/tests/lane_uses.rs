//! What the roads keep per lane for the tick loop never goes stale, whatever edits them.

use crate::road::{CUSTOM_CODE, LaneId, Layout, RoadClass};
use crate::{Command, Config, World};

/// Every lane answers as its road's class does, worked out here from the class alone.
fn check(w: &World, after: &str) {
    assert!(w.roads.lane_uses_fresh(), "{after}");
    for lane in 0..w.roads.lane_count() as LaneId {
        let back = lane % 2 == 1;
        let class = w.roads.lane_class(lane);
        let wrong_way = if back {
            RoadClass::OneWay
        } else {
            RoadClass::OneWayBack
        };
        let expect = match class {
            // A car and a bus lane one way, a lane the other.
            RoadClass::Custom(_) => {
                let two = back == class.runs_back();
                (true, 1 + u8::from(two), two, true)
            }
            RoadClass::Main => (true, 2, false, false),
            RoadClass::BusLanes => (true, 2, true, false),
            RoadClass::Pedestrian => (false, 1, false, false),
            RoadClass::OneWay | RoadClass::OneWayBack => (
                class != wrong_way,
                1 + u8::from(class != wrong_way),
                false,
                false,
            ),
            _ => (true, 1, false, false),
        };
        let r = &w.roads;
        let kept = (
            r.drives(lane),
            r.tracks(lane),
            r.keeps_kerb(lane),
            r.is_design(lane),
        );
        assert_eq!(kept, expect, "{after}: lane {lane}, {class:?}");
    }
}

/// Applies `cmd`, then takes it back, does it again and loads the city, checking each time.
fn edit(w: &mut World, cmd: Command, what: &str) {
    assert!(w.apply(cmd), "{what}");
    check(w, what);
    let class = |w: &World| -> Vec<_> {
        let roads = w.roads.active_roads();
        roads.map(|r| w.roads.road_class(r)).collect()
    };
    let built = class(w);
    assert!(w.apply(Command::Undo), "undo {what}");
    check(w, &format!("undo {what}"));
    assert!(w.apply(Command::Redo), "redo {what}");
    check(w, &format!("redo {what}"));
    let loaded = World::load(&w.save().unwrap()).unwrap();
    check(&loaded, &format!("load after {what}"));
    assert_eq!(class(&loaded), built, "{what}");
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
fn what_each_lane_is_for_follows_every_edit() {
    let mut w = World::empty(Config::default(), 12, 12);
    assert!(w.apply(Command::UnlockAll));
    // A lane one way, a car lane and a bus lane the other.
    let strips = [[0, 1, 30], [4, 0, 10], [0, 0, 30], [1, 0, 30]];
    let layout = Layout::from_flat(true, strips.as_flattened()).unwrap();
    assert!(w.apply(Command::DefineRoad {
        layout: layout.clone()
    }));
    let number = w.design_number(&layout).unwrap();
    let own = w.class_of(CUSTOM_CODE + 2 * u32::from(number)).unwrap();
    // `OneWayBack` is the sim's own pick, never asked for.
    let presets = (0..9).filter_map(RoadClass::from_u8);
    let all: Vec<_> = presets
        .filter(|&c| c != RoadClass::OneWayBack)
        .chain([own])
        .collect();

    for &class in &all {
        let name = format!("{class:?}");
        let mut w = World::load(&w.save().unwrap()).unwrap();
        edit(
            &mut w,
            road((0., 0.), (400., 0.), class),
            &format!("build {name}"),
        );
        // A crossing splits it in two, and joins it again once both its arms are gone.
        let cross = road((200., -150.), (200., 150.), RoadClass::Street);
        edit(&mut w, cross, &format!("split {name}"));
        assert_eq!(w.roads.road_count(), 4);
        for y in [-90., 90.] {
            let clear = Command::DeleteRoad { x: 200., y };
            edit(&mut w, clear, &format!("bulldoze beside {name}"));
        }
        assert_eq!(w.roads.road_count(), 1, "{name}: joined");
        // Every other class, and the same again where that turns it round.
        for &to in &all {
            for _ in 0..2 {
                let (x, y, was) = (100., 0., w.roads.active_roads().next().unwrap());
                let was = w.roads.road_class(was);
                if was == to && was.flipped() == was {
                    continue;
                }
                let set = Command::SetRoadClass { x, y, class: to };
                edit(&mut w, set, &format!("{was:?} to {to:?}"));
            }
        }
        // Drawn over the other way.
        let over = if class == RoadClass::Street {
            own
        } else {
            class
        };
        w.apply(road((400., 0.), (0., 0.), over));
        check(&w, "drawn over");
        let grid = Command::BuildGrid {
            ox: 0.,
            oy: 200.,
            ux: 1.,
            uy: 0.,
            cell: 80.,
            cols: 2,
            rows: 2,
            class,
            bend: false,
        };
        if class == RoadClass::Alley {
            assert!(!w.apply(grid), "no grids of alleys");
        } else {
            edit(&mut w, grid, &format!("grid of {name}"));
        }
        edit(
            &mut w,
            Command::BuildCurve {
                ax: 0.,
                ay: -100.,
                cx: 100.,
                cy: -200.,
                bx: 200.,
                by: -100.,
                class,
                chain: false,
            },
            &format!("curve of {name}"),
        );
    }
}
