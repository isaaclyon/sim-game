//! No road may cross a placed piece (ADR 0085), and everything beside one still builds.
mod designs;
mod history;
mod random;
mod zoning;
use super::*;
use crate::geometry::{Point, Shape};
use crate::guide::CONTINUE;
use crate::power::{Footprint, PlantKind};
use crate::water::WaterKind;
use crate::world::sites::Ground;

const STREET: RoadClass = RoadClass::Street;

/// Empty land with every road, piece and plant unlocked and paid for.
fn land() -> World {
    let mut w = World::empty(Config::default(), 30, 30);
    assert!(w.apply(Command::UnlockAll));
    w
}

fn road(a: Point, b: Point, class: RoadClass) -> Command {
    Command::BuildRoad {
        ax: a.0,
        ay: a.1,
        bx: b.0,
        by: b.1,
        class,
    }
}

/// Every kind of piece, asked for at a point, with the code that names it.
fn pieces((x, y): Point) -> Vec<(Command, f32)> {
    use PlantKind::{Battery, Coal, Gas, Geothermal, Nuclear, Solar, Wind};
    let mut all: Vec<_> = [Coal, Solar, Wind, Gas, Geothermal, Nuclear, Battery]
        .map(|kind| (Command::PlacePlant { x, y, kind }, -1.))
        .into();
    all.extend(
        [WaterKind::Pump, WaterKind::Tower].map(|kind| (Command::PlaceWater { x, y, kind }, -2.)),
    );
    all.push((Command::PlaceStation { x, y }, -3.));
    all.extend(
        [SchoolKind::Primary, SchoolKind::High]
            .map(|kind| (Command::PlaceSchool { x, y, kind }, -4.)),
    );
    all.extend(
        [
            ParkKind::Pocket,
            ParkKind::Park,
            ParkKind::Plaza,
            ParkKind::Playground,
        ]
        .map(|kind| (Command::PlacePark { x, y, kind }, -5.)),
    );
    all
}

/// Where the city's only piece stands.
fn site(w: &World) -> Footprint {
    let mut at = Vec::new();
    w.sites().write(&mut at);
    assert_eq!(at.len(), 10, "one piece");
    let [_, _, ax, ay, _, _, cx, cy, dx, dy] = at[..] else {
        unreachable!()
    };
    let side = (cx - dx).hypot(cy - dy);
    let deep = (dx - ax, dy - ay);
    Footprint {
        centre: ((ax + cx) / 2., (ay + cy) / 2.),
        front: (deep.0 / side, deep.1 / side),
        half: side / 2.,
    }
}

/// The point `u` metres right of the site's middle, `v` in front of it.
fn from(at: Footprint, u: f32, v: f32) -> Point {
    let (x, y) = at.front;
    (at.centre.0 + u * y + v * x, at.centre.1 - u * x + v * y)
}

/// What the preview says of the road through these points; the click must agree, and change
/// nothing when it is refused.
fn draw(w: &mut World, raw: &[f32], class: RoadClass) -> Vec<f32> {
    let hash = w.state_hash();
    let mut said = Vec::new();
    w.write_clearance(raw, class, &mut said);
    assert_eq!(hash, w.state_hash());
    let cmd = w.draft_command(raw, class).expect("a draft");
    let mut stops = Vec::new();
    w.write_road_draft(raw, true, class, &mut stops);
    assert!(
        w.draft_cost(raw, class).is_some(),
        "refused anyway: {raw:?}"
    );
    let refused = said.first().is_some_and(|&code| code < 0.);
    let before = refused.then(|| w.save().unwrap());
    assert_eq!(w.apply(cmd), !refused);
    if let Some(before) = before {
        assert!(before == w.save().unwrap());
    }
    said
}

fn straight(w: &mut World, a: Point, b: Point, class: RoadClass) -> bool {
    draw(w, &[a.0, a.1, 0., b.0, b.1, 0.], class)
        .first()
        .is_none_or(|&code| code >= 0.)
}

#[test]
fn every_piece_refuses_a_road_curve_and_chain_and_says_which() {
    // The street it was placed beside goes, so nothing else can refuse the road.
    for k in 0..pieces((0., 0.)).len() {
        let mut w = land();
        assert!(w.apply(road((-300., 0.), (300., 0.), STREET)));
        let (place, code) = pieces((0., 30.))[k].clone();
        assert!(w.apply(place));
        assert!(w.apply(Command::DeleteRoad { x: -200., y: 0. }));
        let at = site(&w);
        let (x, y) = at.centre;
        let far = 2. * at.half + 60.;
        let mut names = vec![code, 4.];
        names.extend(at.ring().iter().flat_map(|p| [p.0, p.1]));
        for raw in [
            // Through it, out of its front road, stopping inside it, and clipping a corner.
            vec![x - 100., y, 0., x + 100., y, 0.],
            vec![x, 0., 0., x, far, 0.],
            vec![x - 150., y, 0., x, y, 0.],
            vec![
                x - at.half - 90.,
                y + 90.,
                0.,
                x + 90.,
                y + at.half - 90.,
                0.,
            ],
            // A curve across it.
            vec![x - 100., y + 20., 0., x, y - 20., 0., x + 100., y + 20., 0.],
        ] {
            assert_eq!(draw(&mut w, &raw, STREET), names, "{raw:?} {at:?}");
        }
        // A continuous curve whose second piece would cross it.
        let start = (x - 260., far);
        let first = [
            start.0,
            start.1,
            0.,
            x - 200.,
            far,
            0.,
            x - 150.,
            far - 10.,
            0.,
        ];
        assert!(draw(&mut w, &first, STREET).is_empty());
        let next = [
            x - 150.,
            far - 10.,
            f32::from(CONTINUE),
            x,
            y,
            0.,
            x - 200.,
            far,
            0.,
        ];
        assert_eq!(draw(&mut w, &next, STREET), names);
    }
}

#[test]
fn a_draw_over_that_runs_on_into_a_piece_changes_nothing() {
    let mut w = land();
    assert!(w.apply(road((0., 0.), (200., 0.), STREET)));
    assert!(w.apply(road((300., -200.), (300., 200.), STREET)));
    assert!(w.apply(Command::PlaceStation { x: 285., y: 0. }));
    let (from, to) = ((0., 0.), (290., 0.));
    assert!(!straight(&mut w, from, to, RoadClass::TreeLined));
    assert!(!straight(&mut w, from, to, STREET));
    // Up to the station it goes, and changes the class of the road it follows.
    let back = site(&w).centre.0 - site(&w).half;
    assert!(straight(
        &mut w,
        from,
        (back - 0.5, 0.),
        RoadClass::TreeLined
    ));
}

#[test]
fn roads_beside_a_piece_build_right_up_to_it() {
    // Streets at two angles: rounding must not tell them apart.
    for (dx, dy) in [(1f32, 0f32), (0.8, 0.6)] {
        let along = |s: f32| (dx * s, dy * s);
        for k in 0..pieces((0., 0.)).len() {
            for class in [STREET, RoadClass::Main] {
                let build = |line: &dyn Fn(Footprint) -> (Point, Point)| {
                    let mut w = land();
                    assert!(w.apply(road(along(-300.), along(300.), STREET)));
                    // Off the street, plants that need none keep their distance from it.
                    let far = [1, 2, 4].contains(&k);
                    let out = if far { 200. } else { 30. };
                    assert!(w.apply(pieces((-dy * out, dx * out))[k].0.clone()));
                    let (a, b) = line(site(&w));
                    straight(&mut w, a, b, class)
                };
                let wide = crate::frontage::kerb(class);
                // Joining the street it faces right in front of it, from the other side.
                assert!(build(&|at| (
                    from(at, 0., at.half + 90.),
                    from(at, 0., at.half + 7.)
                )));
                for side in [1f32, -1.] {
                    // Along its side out of the street it faces, sidewalk against the site.
                    let beside = |gap: f32| {
                        build(&|at| {
                            let u = side * (at.half + gap);
                            (from(at, u, at.half + 7.), from(at, u, -at.half - 60.))
                        })
                    };
                    assert!(beside(wide), "{k} {class:?} {side}");
                    assert!(!beside(wide - 0.2), "{k} {class:?} {side}");
                }
                // Behind it, and ending at its back wall.
                let behind = |gap: f32| {
                    build(&|at| {
                        let v = -at.half - gap;
                        (from(at, -90., v), from(at, 90., v))
                    })
                };
                assert!(behind(wide) && !behind(wide - 0.2));
                let ending = |gap: f32| {
                    build(&|at| (from(at, 0., -at.half - 90.), from(at, 0., -at.half - gap)))
                };
                assert!(ending(0.) && !ending(-0.2));
            }
        }
    }
}

#[test]
fn a_block_builds_round_a_corner_site() {
    // The station stands at the corner of two streets; the rest of its block follows, close.
    let mut w = land();
    assert!(w.apply(road((0., 0.), (200., 0.), STREET)));
    assert!(w.apply(road((0., 0.), (0., 200.), STREET)));
    assert!(w.apply(Command::PlaceStation { x: 20., y: 18. }));
    let at = site(&w);
    let (x, y) = (at.centre.0 + at.half + 6., at.centre.1 + at.half + 6.);
    assert!(straight(&mut w, (x, 0.), (x, y), STREET));
    assert!(straight(&mut w, (x, y), (0., y), STREET));
    assert_eq!(w.roads.road_count(), 6);

    // The round outside of a corner is part of the road: this one would lie under the pad.
    let mut w = land();
    assert!(w.apply(Command::PlacePlant {
        x: 0.,
        y: 0.,
        kind: PlantKind::Wind
    }));
    assert!(straight(&mut w, (-100., -8.), (-8., -8.), STREET));
    assert!(!straight(&mut w, (-8., -8.), (-8., -100.), STREET));
}

fn grid(cols: i32, rows: i32, class: RoadClass) -> Command {
    Command::BuildGrid {
        ox: 0.,
        oy: 0.,
        ux: 1.,
        uy: 0.,
        cell: 80.,
        cols,
        rows,
        class,
        bend: false,
    }
}

#[test]
fn a_grid_leaves_out_the_streets_a_piece_blocks_and_builds_the_rest() {
    let mut w = land();
    for (x, y) in [(120., 80.), (240., 205.)] {
        let kind = PlantKind::Solar;
        assert!(w.apply(Command::PlacePlant { x, y, kind }));
    }
    let plan = w.grid_preview(&grid(3, 3, STREET)).unwrap();
    assert_eq!(
        plan.dropped,
        [[80., 80., 160., 80.], [240., 160., 240., 240.]]
    );
    assert_eq!(plan.roads.len(), 24 - 2);
    // Both are named and shown.
    assert_eq!((plan.clearance[0], plan.clearance.len()), (-1., 1 + 2 * 9));
    let funds = w.treasury.balance;
    assert!(w.apply(grid(3, 3, STREET)));
    assert_eq!(w.treasury.balance, funds - plan.cost.unwrap());
    assert!(w.apply(Command::Undo) && w.apply(Command::Redo));
    let again = w.grid_preview(&grid(3, 3, STREET)).unwrap();
    assert_eq!((again.roads.len(), again.cost), (0, None));
    assert_eq!(again.clearance, plan.clearance);
    assert!(!w.apply(grid(3, 3, STREET)));

    let mut clear = land();
    let kind = PlantKind::Solar;
    assert!(clear.apply(Command::PlacePlant {
        x: 40.,
        y: 40.,
        kind
    }));
    let plan = clear.grid_preview(&grid(3, 3, RoadClass::Main)).unwrap();
    assert!(plan.clearance.is_empty() && plan.dropped.is_empty());
}

#[test]
fn zoning_cuts_no_alley_through_a_piece() {
    let mut w = land();
    let corners = [(0., 0.), (300., 0.), (300., 300.), (0., 300.)];
    for (k, &a) in corners.iter().enumerate() {
        assert!(w.apply(road(a, corners[(k + 1) % 4], STREET)));
    }
    let mut open = World::load(&w.save().unwrap()).unwrap();
    for (x, y) in [
        (150., 150.),
        (110., 150.),
        (190., 150.),
        (150., 110.),
        (150., 190.),
    ] {
        let kind = PlantKind::Solar;
        assert!(w.apply(Command::PlacePlant { x, y, kind }));
    }
    let zone = Zone::ResidentialLow;
    for w in [&mut open, &mut w] {
        assert!(w.apply(Command::FillBlock {
            x: 60.,
            y: 60.,
            zone
        }));
    }
    assert!(
        !all_clear(&open, &w),
        "cut through the middle where it was open"
    );
    assert!(all_clear(&w, &w));
}

/// Whether none of `roads`' roads cross a piece of `pieces`.
fn all_clear(roads: &World, pieces: &World) -> bool {
    let mut ground = Ground::default();
    for r in roads.roads.active_roads() {
        ground.road(roads.roads.shape(r), roads.roads.road_class(r));
    }
    pieces.sites().under(&ground).is_empty()
}

/// A curve or a straight line, for the tests that measure roads themselves.
fn shape(a: Point, control: Option<Point>, b: Point) -> Shape {
    Shape { a, control, b }
}
