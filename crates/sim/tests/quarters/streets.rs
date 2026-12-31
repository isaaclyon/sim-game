use super::*;

fn grid() -> World {
    let mut w = rich(MapKind::Flat);
    road(&mut w, (700., 1200.), (700., 1800.), RoadClass::Street);
    for y in [1350., 1470., 1610.] {
        road(&mut w, (450., y), (700., y), RoadClass::Street);
    }
    w
}

fn degree(w: &World, x: f32, y: f32) -> usize {
    let n = w
        .roads
        .nearest_node(x, y, 2.)
        .unwrap_or_else(|| panic!("no node at {x},{y}"));
    w.roads.out_lanes(n).len()
}

fn strip(x: f32, gap: f32) -> [Point; 4] {
    [
        (x + gap, 1200.),
        (x + 360., 1200.),
        (x + 360., 1800.),
        (x + gap, 1800.),
    ]
}

#[test]
fn five_quarters_carry_the_towns_streets_on() {
    let mut w = grid();
    for i in 0..5 {
        let x = 700. + 360. * i as f32;
        let outline = strip(x, if i == 0 { 45. } else { 0. });
        assert!(lay(&mut w, QuarterKind::Downtown, &outline, i + 1));
        for y in [1350., 1470., 1610.] {
            assert_eq!(degree(&w, x, y), 4, "{x}, {y}");
            assert_eq!(degree(&w, x + 360., y), 3);
        }
    }
}

#[test]
fn a_block_of_open_land_between_quarters_gets_cross_streets() {
    let mut w = grid();
    assert!(lay(&mut w, QuarterKind::Downtown, &strip(700., 90.), 7));
    for y in [1350., 1470., 1610.] {
        assert_eq!(degree(&w, 700., y), 4);
        assert_eq!(degree(&w, 790., y), 4);
        assert_eq!(degree(&w, 1060., y), 3);
    }
}

#[test]
fn the_players_avenue_crosses_the_inherited_streets() {
    let mut w = grid();
    road(&mut w, (880., 1050.), (880., 1950.), RoadClass::Main);
    assert!(lay(&mut w, QuarterKind::TownhouseRows, &strip(700., 0.), 5));
    for y in [1350., 1470., 1610.] {
        assert_eq!(degree(&w, 880., y), 4);
        assert_eq!(degree(&w, 1060., y), 3);
    }
}
