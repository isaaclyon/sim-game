//! A class change must not move a wall by replacing a pair of roads with one chord.
use super::*;

fn road(w: &mut World, a: Point, b: Point, class: RoadClass) {
    assert!(w.apply(Command::BuildRoad {
        ax: a.0,
        ay: a.1,
        bx: b.0,
        by: b.1,
        class
    }));
}

fn pair(d: f32) -> World {
    let mut w = town(RoadNetwork::default());
    road(&mut w, (-360., 0.), (-240., d), RoadClass::Street);
    road(&mut w, (-240., d), (-120., 0.), RoadClass::Main);
    w
}

#[test]
fn width_only_keeps_the_parcel_cut_through_history_and_unrelated_edits() {
    let mut rng = Rng::new(42);
    let mut bends = vec![0., -0.05, 0.05];
    bends.extend((0..8).map(|_| rng.range(-0.06, 0.06)));
    for (i, d) in bends.into_iter().enumerate() {
        let mut w = pair(d);
        for (a, b) in [
            ((-120., 0.), (-120., 100.)),
            ((-120., 100.), (-360., 100.)),
            ((-360., 100.), (-360., 0.)),
        ] {
            road(&mut w, a, b, RoadClass::Street);
        }
        assert!(w.apply(Command::FillBlock {
            x: -280.,
            y: 50.,
            zone: Zone::ResidentialHigh
        }));
        grow(&mut w);
        let raw = &[-360., 0., 0., -240., d, 0.];
        let gone = upgrade(
            &mut w,
            if i % 2 == 0 { &[-300., 0.] } else { raw },
            RoadClass::Main,
        );
        assert!(gone > 0);
        let kept = standing(&w);
        assert!(!kept.is_empty());
        assert!(w.apply(Command::Undo));
        assert_eq!(standing(&w), kept);
        grow(&mut w);
        assert!(standing(&w).len() > kept.len());
        assert!(w.apply(Command::Redo));
        // Redo spares what the sidewalk reaches less than a metre into, also if it is new (ADR 0086).
        let grown = standing(&w);
        assert!(kept.iter().all(|b| grown.contains(b)));
        for b in grown.iter().filter(|b| !kept.contains(b)) {
            let line = ((-360., 0.), (-240., d));
            let wall = w.buildings.footprint(*b).iter();
            let near = wall.map(|&p| dist(p, lerp(line.0, line.1, project(line.0, line.1, p))));
            assert!(near.fold(f32::MAX, f32::min) >= taken(RoadClass::Main) - 0.05);
        }
        let kept = grown;
        check(&w, -300., 0.);
        check(&w, -180., 0.);
        let mut w = World::load(&w.save().unwrap()).unwrap();
        let lots: Vec<_> = w.lots.active_lots().collect();
        // This bounding box triggers a fresh cut of the block but misses the land itself.
        road(&mut w, (-320., 170.), (-430., 60.), RoadClass::Street);
        assert_eq!(standing(&w), kept);
        assert_eq!(w.lots.active_lots().collect::<Vec<_>>(), lots);
        assert_eq!(w.roads.road_count(), 6);
    }
}

#[test]
fn an_extension_still_joins_and_undo_restores_the_street() {
    let mut w = town(RoadNetwork::default());
    road(&mut w, (0., 0.), (120., 0.), RoadClass::Street);
    // A separate block just north of the dead end.
    for (a, b) in [
        ((0., 20.), (240., 20.)),
        ((240., 20.), (240., 120.)),
        ((240., 120.), (0., 120.)),
        ((0., 120.), (0., 20.)),
    ] {
        road(&mut w, a, b, RoadClass::Street);
    }
    assert!(w.apply(Command::FillBlock {
        x: 60.,
        y: 60.,
        zone: Zone::ResidentialHigh
    }));
    grow(&mut w);
    let kept = standing(&w);
    assert!(!kept.is_empty());
    assert_eq!(
        upgrade(&mut w, &[0., 0., 0., 240., 0., 0.], RoadClass::Main),
        0
    );
    assert_eq!(w.roads.road_count(), 5);
    check(&w, 180., 0.);
    assert!(w.apply(Command::Undo));
    assert_eq!(standing(&w), kept);
    assert!(w.apply(Command::Redo));
    assert_eq!(standing(&w), kept);
}

#[test]
fn a_kept_node_is_uncontrolled_and_survives_undo_of_a_side_street() {
    let mut w = pair(0.);
    road(&mut w, (-120., 0.), (-120., 120.), RoadClass::Street);
    road(&mut w, (-120., 120.), (-360., 120.), RoadClass::Street);
    road(&mut w, (-360., 120.), (-360., 0.), RoadClass::Street);
    assert!(w.apply(Command::PlaceStop {
        line: 0,
        x: -320.,
        y: 5.
    }));
    assert!(w.apply(Command::PlaceVia {
        line: 0,
        x: -260.,
        y: 0.
    }));
    assert!(w.apply(Command::PlaceStop {
        line: 0,
        x: -170.,
        y: 5.
    }));
    assert!(w.apply(change(-300., 0., RoadClass::Main)));
    let node = w.roads.road_ends(0).1;
    assert_eq!(w.junctions.control_at(node), crate::junction::Control::None);
    assert_eq!(w.junctions.stop[0], w.roads.lane_len[0]);
    assert!(w.line_info(0).unwrap().runs);
    road(&mut w, (-240., 0.), (-240., -100.), RoadClass::Street);
    assert!(w.apply(Command::Undo));
    assert_eq!(w.roads.road_count(), 5);
    assert!(w.apply(Command::Undo));
    assert_eq!(w.roads.road_class(0), RoadClass::Street);
    assert!(w.line_info(0).unwrap().runs);
    assert!(w.apply(change(-300., 0., RoadClass::OneWay)));
    assert!(w.apply(change(-180., 0., RoadClass::OneWay)));
    assert_eq!(w.roads.road_count(), 5);
    assert!(w.apply(change(-300., 0., RoadClass::OneWay)));
    assert!(!w.roads.drives(0) && w.roads.drives(1) && w.roads.drives(2));
}
