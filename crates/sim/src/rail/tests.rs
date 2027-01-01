use super::*;
use crate::geometry::Shape;

fn line() -> Rail {
    let points = (0..=100).map(|k| (k as f32 * 20.0, 0.0)).collect();
    let station = Station {
        at: 1000.0,
        left: true,
    };
    Rail::new(points, Some(station))
}

fn road(a: Point, b: Point) -> Shape {
    Shape {
        a,
        b,
        control: None,
    }
}

#[test]
fn a_road_crosses_squarely_and_away_from_its_ends_and_the_platforms() {
    let rail = line();
    assert!(!rail.bars(road((300.0, -100.0), (320.0, 100.0))));
    assert!(
        rail.bars(road((300.0, -100.0), (600.0, 100.0))),
        "too sharp"
    );
    assert!(rail.bars(road((300.0, -20.0), (300.0, 100.0))), "too near");
    assert!(
        rail.bars(road((1000.0, -100.0), (1000.0, 100.0))),
        "platform"
    );
    assert!(rail.bars(road((300.0, 5.0), (600.0, 5.0))), "along it");
    assert!(!rail.bars(road((300.0, 40.0), (600.0, 40.0))));
    assert!(rail.bars(road((300.0, 0.0), (300.0, 100.0))), "ends on it");
}

#[test]
fn it_knows_its_ground() {
    let rail = line();
    assert!(rail.gap((500.0, 3.0)).is_some_and(|g| g < 0.0));
    assert!(rail.gap((500.0, 9.0)).is_some_and(|g| g > 0.0));
    assert!(rail.gap((1000.0, 9.0)).is_some_and(|g| g < 0.0), "platform");
    assert!(rail.gap((500.0, 900.0)).is_none());
    let house = [(480.0, 2.0), (520.0, 2.0), (520.0, 30.0), (480.0, 30.0)];
    assert!(rail.touches(&house));
    assert!(!rail.touches(&house.map(|p| (p.0, p.1 + 10.0))));
}

#[test]
fn a_saved_line_comes_back_and_a_broken_one_does_not() {
    let bounds = [0.0, -500.0, 2000.0, 500.0];
    let rail = line();
    let back = rail.saved().restore(bounds).expect("it is sound");
    assert_eq!(back.length(), rail.length());
    let mut bad = rail.saved();
    bad.line[3] = bad.line[2];
    assert!(bad.restore(bounds).is_err());
    let mut bad = rail.saved();
    bad.station = Some(Station {
        at: 5.0,
        left: true,
    });
    assert!(bad.restore(bounds).is_err());
}
