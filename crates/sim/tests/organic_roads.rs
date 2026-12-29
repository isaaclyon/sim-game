//! Tests for organic road drawing: free-axis snapping, parallel offsets, cul-de-sacs and crescents.

use sim::guide::{ALL, ANGLE, FREE_AXIS, draft};
use sim::rng::Rng;
use sim::road::{RoadClass, RoadNetwork};
use sim::{Command, Config, World};

fn flat_world() -> World {
    World::new(Config::default(), RoadNetwork::default(), Rng::new(1))
}

#[test]
fn free_axis_skips_map_axis_on_open_ground_but_snaps_to_joined_roads() {
    let mut w = flat_world();
    // On open ground, FREE_AXIS does not lock near-horizontal lines to y = 0.
    let free = draft(
        &w.roads,
        &[(0.0, 0.0, ALL | FREE_AXIS), (100.0, 5.0, ANGLE | FREE_AXIS)],
    );
    assert!((free.points[1].1 - 5.0).abs() < 1e-3);

    // Build a road along the x-axis, then branch off it with FREE_AXIS: relative snap still works.
    assert!(w.apply(Command::BuildRoad {
        ax: 0.0,
        ay: 0.0,
        bx: 120.0,
        by: 0.0,
        class: RoadClass::Street,
    }));
    let joined = draft(
        &w.roads,
        &[
            (60.0, 0.0, ALL | FREE_AXIS),
            (63.0, 80.0, ANGLE | FREE_AXIS),
        ],
    );
    assert!((joined.points[1].0 - 60.0).abs() < 0.5);
}

#[test]
fn parallel_offset_copies_straight_and_curved_roads_on_chosen_side() {
    let mut w = flat_world();
    assert!(w.parallel_draft_points(0.0, 0.0, 64.0).is_empty());

    assert!(w.apply(Command::BuildRoad {
        ax: 0.0,
        ay: 0.0,
        bx: 160.0,
        by: 0.0,
        class: RoadClass::Street,
    }));
    let left = w.parallel_draft_points(80.0, 40.0, 64.0);
    assert_eq!(left.len(), 6);
    assert!((left[1] - 64.0).abs() < 0.1);
    assert!((left[4] - 64.0).abs() < 0.1);

    let right = w.parallel_draft_points(80.0, -40.0, 64.0);
    assert_eq!(right.len(), 6);
    assert!((right[1] + 64.0).abs() < 0.1);
    assert!((right[4] + 64.0).abs() < 0.1);

    // Curved road produces a 3-point offset curve.
    assert!(w.apply(Command::BuildCurve {
        ax: 0.0,
        ay: 200.0,
        cx: 100.0,
        cy: 260.0,
        bx: 200.0,
        by: 200.0,
        class: RoadClass::Street,
        chain: false,
    }));
    let curved = w.parallel_draft_points(100.0, 290.0, 48.0);
    assert_eq!(curved.len(), 9);
    assert!(curved[4] > 260.0);
}

#[test]
fn culdesac_previews_builds_and_undoes_as_one_step() {
    let mut w = flat_world();
    assert!(w.apply(Command::BuildRoad {
        ax: -100.0,
        ay: 0.0,
        bx: 100.0,
        by: 0.0,
        class: RoadClass::Street,
    }));
    let before_roads = w.roads.active_roads().count();
    let raw = [0.0, 0.0, 0.0, 0.0, 90.0, 0.0];
    let mut preview = Vec::new();
    w.write_preset_draft(0, &raw, RoadClass::Street, &mut preview);
    assert!(preview[0].is_finite() && preview[0] > 0.0);
    assert!(preview[2] > 3.0);

    let cmds = w
        .preset_commands(0, &raw, RoadClass::Street)
        .expect("culdesac cmds");
    assert_eq!(cmds.len(), 4);
    for cmd in cmds {
        assert!(w.apply(cmd));
    }
    assert!(w.roads.active_roads().count() > before_roads);

    // Single undo removes the entire cul-de-sac.
    assert!(w.apply(Command::Undo));
    assert_eq!(w.roads.active_roads().count(), before_roads);
}

#[test]
fn crescent_previews_builds_off_a_road_and_undoes_as_one_step() {
    let mut w = flat_world();
    assert!(w.apply(Command::BuildRoad {
        ax: -150.0,
        ay: 0.0,
        bx: 150.0,
        by: 0.0,
        class: RoadClass::Street,
    }));
    let before_roads = w.roads.active_roads().count();
    let raw = [0.0, 0.0, 0.0, 0.0, 70.0, 0.0];
    let mut preview = Vec::new();
    w.write_preset_draft(1, &raw, RoadClass::Street, &mut preview);
    assert!(preview[0].is_finite() && preview[0] > 0.0);
    assert!(preview[2] > 2.0);

    let cmds = w
        .preset_commands(1, &raw, RoadClass::Street)
        .expect("crescent cmds");
    assert_eq!(cmds.len(), 2);
    for cmd in cmds {
        assert!(w.apply(cmd));
    }
    assert!(w.roads.active_roads().count() > before_roads);

    assert!(w.apply(Command::Undo));
    assert_eq!(w.roads.active_roads().count(), before_roads);
}
