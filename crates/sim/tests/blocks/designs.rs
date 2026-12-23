//! Zoning beside roads of the city's own design (ADR 0083, 0084): every pick stops at the
//! pavement of the road beside it, however wide that road is and whichever way it was drawn.

use sim::frontage::kerb;
use sim::road::{CUSTOM_CODE, Layout, RoadClass};
use sim::{Command, Pick, World, Zone};

use super::sweep::{check_one_zone, sweep_as_shown};
use super::{check_lots, empty};

const SIZE: f32 = 140.0;

fn design(w: &mut World, main: bool, strips: &[[u8; 3]]) -> RoadClass {
    let layout = Layout::from_flat(main, strips.as_flattened()).unwrap();
    assert!(w.apply(Command::DefineRoad {
        layout: layout.clone()
    }));
    let number = w.design_number(&layout).unwrap();
    w.class_of(CUSTOM_CODE + 2 * u32::from(number)).unwrap()
}

/// One block between a wide 2+1 street, a narrow main road, a one-way road with a bus lane and
/// an ordinary street, drawn clockwise or the other way.
fn block(turned: bool) -> (World, [RoadClass; 4]) {
    let mut w = empty();
    let classes = [
        design(
            &mut w,
            false,
            &[[0, 1, 30], [4, 0, 10], [0, 0, 30], [0, 0, 30]],
        ),
        design(&mut w, true, &[[0, 1, 30], [0, 0, 30]]),
        design(&mut w, true, &[[3, 0, 20], [0, 0, 36], [1, 0, 34]]),
        RoadClass::Street,
    ];
    assert_eq!(classes.map(kerb), [8.0, 6.0, 8.0, 6.0]);
    let corners = [(0., 0.), (SIZE, 0.), (SIZE, SIZE), (0., SIZE)];
    for (k, class) in classes.into_iter().enumerate() {
        let (mut a, mut b) = (corners[k], corners[(k + 1) % 4]);
        if turned {
            std::mem::swap(&mut a, &mut b);
        }
        assert!(w.apply(Command::BuildRoad {
            ax: a.0,
            ay: a.1,
            bx: b.0,
            by: b.1,
            class
        }));
    }
    (w, classes)
}

#[test]
fn every_pick_stops_at_the_pavement_of_a_design() {
    for turned in [false, true] {
        // A click or drag of each kind beside every road in turn.
        for (pick, paths) in [
            (Pick::Block, vec![vec![(70., 70.)]]),
            (
                Pick::Side,
                vec![
                    vec![(40., 14.), (100., 14.)],
                    vec![(126., 70.)],
                    vec![(70., 126.)],
                    vec![(14., 70.)],
                ],
            ),
            (
                Pick::Lot,
                vec![
                    vec![(30., 14.), (110., 14.)],
                    vec![(126., 40.), (126., 100.)],
                    vec![(110., 126.), (30., 126.)],
                ],
            ),
            (Pick::Area, vec![vec![(-20., -20.), (160., 160.)]]),
        ] {
            let (mut w, classes) = block(turned);
            for path in &paths {
                let shown = sweep_as_shown(&mut w, pick, path, Zone::ResidentialLow);
                assert!(!shown[1].is_empty(), "{pick:?} {path:?}");
            }
            assert!(w.lots.active_lots().count() > 0, "{pick:?}");
            check_lots(&w);
            check_one_zone(&w, "designs");
            // Nothing coloured under a road, and no lot over its pavement.
            let outside = |(x, y): (f32, f32), slack: f32| {
                let deep = [y, SIZE - x, SIZE - y, x];
                // Past its ends a road takes nothing.
                let beside = |k: usize| (0.0..=SIZE).contains(&[x, y][k % 2]);
                let clear = |k: usize| !beside(k) || deep[k].abs() >= kerb(classes[k]) - slack;
                (0..4).all(clear)
            };
            for (c, &zone) in w.visible_zones().iter().enumerate() {
                let p = w.zones.centre(c as u32);
                assert!(zone == 0 || outside(p, 0.01), "{pick:?} {p:?}");
            }
            for lot in w.lots.active_lots() {
                for &p in w.lots.outline(lot) {
                    assert!(outside(p, 0.05), "{pick:?} lot {lot} at {p:?}");
                }
            }
        }
    }
}
