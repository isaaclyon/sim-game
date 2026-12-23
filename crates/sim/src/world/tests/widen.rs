use super::*;

fn change(class: RoadClass) -> Command {
    Command::SetRoadClass {
        x: 120.,
        y: 60.,
        class,
    }
}

#[test]
fn wider_sidewalk_clears_both_sides() {
    let mut w = offices::town(&[Zone::CommercialLow], 8000);
    let hits = |w: &World| {
        w.buildings
            .active_buildings()
            .filter(|&b| {
                w.buildings
                    .footprint(b)
                    .iter()
                    .any(|&(x, y)| (x - 120.).abs() < 8. && (-8.0..128.).contains(&y))
            })
            .count()
    };
    assert!(hits(&w) > 0);
    assert!(w.apply(change(RoadClass::Main)));
    assert_eq!(hits(&w), 0);
}
