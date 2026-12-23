//! Roads of the city's own design take their own width beside a piece (ADR 0084, 0085).
use super::*;
use crate::road::Layout;

fn design(w: &mut World, main: bool, strips: &[[u8; 3]]) -> RoadClass {
    let layout = Layout::from_flat(main, strips.as_flattened()).unwrap();
    let define = Command::DefineRoad {
        layout: layout.clone(),
    };
    assert!(w.apply(define));
    let number = w.design_number(&layout).unwrap();
    w.class_of(crate::road::CUSTOM_CODE + 2 * u32::from(number))
        .unwrap()
}

/// A main road as narrow as a street, then a local street as wide as a main road (2+1).
const NARROW_MAIN: (bool, &[[u8; 3]]) = (true, &[[0, 1, 30], [0, 0, 30]]);
const WIDE_LOCAL: (bool, &[[u8; 3]]) = (false, &[[0, 1, 30], [4, 0, 10], [0, 0, 30], [0, 0, 30]]);

#[test]
fn a_design_keeps_off_a_piece_by_its_own_width_not_its_kind() {
    for ((main, strips), kerb) in [(NARROW_MAIN, 6.), (WIDE_LOCAL, 8.)] {
        // Drawn either way, as an uneven design is not the same on both sides.
        for way in [1f32, -1.] {
            let beside = |gap: f32| {
                let mut w = land();
                let class = design(&mut w, main, strips);
                assert!(w.apply(road((-300., 0.), (300., 0.), STREET)));
                assert!(w.apply(Command::PlaceStation { x: 0., y: 30. }));
                let at = site(&w);
                let v = -at.half - gap;
                let (a, b) = (from(at, -90. * way, v), from(at, 90. * way, v));
                straight(&mut w, a, b, class)
            };
            assert!(beside(kerb), "{kerb} {way}");
            assert!(!beside(kerb - 0.2), "{kerb} {way}");
        }
    }
}

#[test]
fn a_built_road_takes_a_design_only_if_the_piece_beside_it_leaves_room() {
    let mut w = land();
    let narrow = design(&mut w, NARROW_MAIN.0, NARROW_MAIN.1);
    let wide = design(&mut w, WIDE_LOCAL.0, WIDE_LOCAL.1);
    assert!(w.apply(road((-300., 0.), (300., 0.), STREET)));
    assert!(w.apply(Command::PlaceStation { x: 0., y: 30. }));
    let at = site(&w);
    let v = -at.half - 6.;
    let (a, b) = (from(at, -90., v), from(at, 90., v));
    assert!(w.apply(road(a, b, STREET)));
    let (x, y) = from(at, 0., v);
    assert!(!w.apply(Command::SetRoadClass { x, y, class: wide }));
    assert!(w.apply(Command::SetRoadClass {
        x,
        y,
        class: narrow
    }));
    assert!(w.apply(Command::Undo) && w.apply(Command::Redo));
}
