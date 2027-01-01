//! Roads keep off placed pieces (ADR 0085), beside a bridge too.
use crate::Site;
use sim::Command;
use sim::power::PlantKind;
use sim::road::RoadClass::Street;

/// A wind turbine on the near bank, 60 m from the water and right on the way across.
fn turbine(seed: u64) -> Site {
    let mut s = Site::rich(seed);
    let (x, y) = s.at(-60.0, 0.0);
    let kind = PlantKind::Wind;
    assert!(s.w.apply(Command::PlacePlant { x, y, kind }));
    s
}

#[test]
fn a_bridge_road_through_a_piece_is_refused_and_one_beside_it_builds() {
    for seed in [1, 2] {
        let mut s = turbine(seed);
        let far = s.width + 60.0;
        for (along, clear) in [(0.0, false), (30.0, true)] {
            let (a, b) = (s.at(-160.0, along), s.at(far, along));
            let mut said = Vec::new();
            s.w.write_clearance(&[a.0, a.1, 0.0, b.0, b.1, 0.0], Street, &mut said);
            assert_eq!(said.first(), (!clear).then_some(&-1.0));
            assert_eq!(s.road((-160.0, along), (far, along), Street), clear);
            assert_eq!(s.bridges().1, usize::from(clear));
        }
    }
}

#[test]
fn a_grid_by_the_river_leaves_out_bridges_and_blocked_streets_and_names_the_piece() {
    let mut s = turbine(1);
    let grid = |s: &Site| {
        let o = s.at(-180.0, -80.0);
        Command::BuildGrid {
            ox: o.0,
            oy: o.1,
            ux: s.way.0,
            uy: s.way.1,
            cell: 80.0,
            cols: 5,
            rows: 2,
            class: Street,
            bend: false,
        }
    };
    let plan = s.w.grid_preview(&grid(&s)).unwrap();
    // The same grid without the turbine is only stopped by the water.
    let bare = Site::rich(1);
    let free = bare.w.grid_preview(&grid(&bare)).unwrap();
    assert!(!free.dropped.is_empty() && free.clearance.is_empty());
    assert_eq!(plan.dropped.len(), free.dropped.len() + 1);
    assert_eq!(plan.roads.len(), free.roads.len() - 1);
    assert_eq!((plan.clearance[0], plan.clearance.len()), (-1.0, 10));
    assert!(s.w.apply(grid(&s)));
    assert_eq!(s.bridges().1, 0);
}
