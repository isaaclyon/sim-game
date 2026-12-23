//! Bike lanes inside the road and sidewalks with a width of their own (ADR 0089).
use super::crossings::run_over;
use super::*;
use crate::junction::Along;
use crate::road::Layout;

const CAR: u8 = 0;
const BIKE: u8 = 2;
const MEDIAN: u8 = 4;
const WALK: u8 = 6;

/// `cycling::town` with every road built to these `[kind, back, decimetres]`.
fn town(main: bool, strips: &[[u8; 3]]) -> World {
    let layout = Layout::from_flat(main, strips.as_flattened()).unwrap();
    assert_eq!(layout.check(), Ok(()));
    cycling::town_of(3, |w| {
        assert!(w.apply(Command::DefineRoad { layout }));
        w.class_of(crate::road::CUSTOM_CODE).unwrap()
    })
}

#[test]
fn cars_do_not_drive_over_riders_on_bike_lanes_inside_the_road() {
    let by_median: &[_] = &[
        [CAR, 1, 30],
        [BIKE, 1, 14],
        [MEDIAN, 0, 10],
        [BIKE, 0, 14],
        [CAR, 0, 30],
    ];
    let between: &[_] = &[[CAR, 1, 28], [CAR, 0, 28], [BIKE, 0, 14], [CAR, 0, 28]];
    for (main, strips) in [(true, by_median), (false, by_median), (true, between)] {
        let (hits, crossed, stuck, trips) = run_over(town(main, strips));
        // Going by the roads crossed alone, as from the kerb, it was 57 to 79.
        assert!(hits <= 5, "{main} {strips:?}: {hits}");
        assert_eq!(stuck, 0, "{main} {strips:?}");
        assert!(
            trips > 10_000 && crossed > 30_000,
            "{main} {strips:?}: {trips} {crossed}"
        );
    }
}

#[test]
fn people_spread_over_a_wide_sidewalk_and_not_a_usual_one() {
    let w = town(
        false,
        &[[WALK, 0, 20], [CAR, 1, 28], [CAR, 0, 28], [WALK, 0, 50]],
    );
    let sides = |lane| {
        (0..7)
            .map(|who| Along::walking(&w.roads, lane, who).side)
            .collect::<Vec<_>>()
    };
    // A metre clear of either edge.
    let wide = sides(0);
    assert!(
        (wide[0] - 3.8).abs() < 1e-4 && (wide[6] - 6.8).abs() < 1e-4,
        "{wide:?}"
    );
    assert!(sides(1).iter().all(|&s| (s - 3.8).abs() < 1e-4));
}
