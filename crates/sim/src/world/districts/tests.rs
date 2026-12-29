use super::*;
use crate::rng::Rng;
use crate::road::{ALLEY_SPEED, MAIN_SPEED, RoadClass, RoadNetwork, STREET_SPEED};
use crate::{Command, Config};

/// Five blocks by five, streets all round.
fn town() -> World {
    let cfg = Config::default();
    let roads = RoadNetwork::generate_lattice(6, 6, cfg.grid_spacing);
    World::new(cfg, roads, Rng::new(1))
}

/// The middle of block `(c, r)`.
fn block(w: &World, c: u32, r: u32) -> Point {
    let s = w.cfg.grid_spacing;
    ((c as f32 + 0.5) * s, (r as f32 + 0.5) * s)
}

fn draw(w: &mut World, path: &[Point], erase: bool) -> bool {
    let path = path.to_vec();
    w.apply(Command::DrawDistrict { erase, path })
}

fn calm(w: &mut World, district: u8, on: bool) -> bool {
    w.apply(Command::EnactIn {
        district,
        policy: DistrictPolicy::CalmStreets,
        level: u8::from(on),
    })
}

/// Goes to the first morning of `day`.
fn go_to(w: &mut World, day: u32) {
    let ticks = (0..).find(|&t| crate::clock::clock_at(t, w.cfg.dt).day == day);
    w.totals.tick = ticks.expect("the day comes");
}

/// The road between two points, by their middle.
fn road(w: &World, a: Point, b: Point) -> RoadId {
    crate::snap::bulldoze_target(&w.roads, (a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0).expect("a road")
}

fn speed(w: &World, r: RoadId) -> f32 {
    w.roads.lane_speed[2 * r as usize]
}

/// A district over the two by two blocks from `(1, 1)`, and the road between the upper two.
fn quarter(w: &mut World) -> RoadId {
    let at = |c, r| block(w, c, r);
    let (a, b, c, d) = (at(1, 1), at(2, 1), at(2, 2), at(1, 2));
    assert!(draw(w, &[a, b, c, d], false));
    road(w, a, b)
}

#[test]
fn a_drag_adds_blocks_to_the_district_it_starts_in() {
    let mut w = town();
    let (a, b, c) = (block(&w, 0, 0), block(&w, 1, 0), block(&w, 3, 3));
    assert!(draw(&mut w, &[a], false));
    assert_eq!([w.district_at(a), w.district_at(b)], [1, 0]);
    assert!(!draw(&mut w, &[a], false), "it has that block");
    assert!(draw(&mut w, &[a, b], false));
    assert_eq!(w.district_at(b), 1);
    assert!(draw(&mut w, &[c], false));
    assert_eq!(w.district_at(c), 2, "started elsewhere: a new one");
    // It leaves another's ground alone, and only a drag that adds nothing is refused.
    assert!(!draw(&mut w, &[c, b], false) || w.district_at(b) == 1);
    assert_ne!(w.district_name(1), w.district_name(2));
    // Without ground a district is gone, and its number is free again.
    assert!(draw(&mut w, &[a, b], true));
    let ids: Vec<u8> = w.districts().iter().map(|d| d.id).collect();
    assert_eq!(ids, [2]);
    let plan = w.plan_district(&[a], false);
    assert_eq!((plan.id, plan.new, plan.outlines.len()), (1, true, 1));
}

#[test]
fn only_so_many_districts() {
    let mut w = town();
    for k in 0..MOST_DISTRICTS as u32 {
        let at = block(&w, k % 5, k / 5);
        assert!(draw(&mut w, &[at], false));
    }
    let at = block(&w, 4, 4);
    let plan = w.plan_district(&[at], false);
    assert_eq!(plan.refusal, DistrictRefusal::TooMany);
    let off = w.plan_district(&[(-5000.0, 0.0)], true);
    assert_eq!(off.refusal, DistrictRefusal::Nothing);
    assert!(!draw(&mut w, &[(f32::NAN, 0.0)], false));
}

#[test]
fn calm_streets_slow_the_streets_inside_and_no_others() {
    let mut w = town();
    let inside = quarter(&mut w);
    let edge = road(&w, block(&w, 0, 1), block(&w, 1, 1));
    assert_eq!(speed(&w, inside), STREET_SPEED);
    assert!(calm(&mut w, 1, true));
    assert_eq!(speed(&w, inside), ALLEY_SPEED);
    assert_eq!(speed(&w, edge), STREET_SPEED, "the way round");
    assert!(w.roads.is_calm(inside) && !w.roads.is_calm(edge));
    assert_eq!(w.districts()[0].streets, 4);
    // A main road keeps its speed, and is calm again once it is a street again.
    let (x, y) = w.roads.lane_point(2 * inside, 50.0, 0.0);
    let class = |class| Command::SetRoadClass { x, y, class };
    assert!(w.apply(class(RoadClass::Main)));
    assert_eq!(speed(&w, inside), MAIN_SPEED);
    assert!(w.apply(class(RoadClass::TreeLined)));
    assert_eq!(speed(&w, inside), ALLEY_SPEED);
}

#[test]
fn a_street_built_or_split_in_a_calm_district_is_calm() {
    let mut w = town();
    quarter(&mut w);
    assert!(calm(&mut w, 1, true));
    let s = w.cfg.grid_spacing;
    let before = w.roads.lane_count();
    assert!(w.apply(Command::BuildRoad {
        ax: s,
        ay: 1.5 * s,
        bx: 3.0 * s,
        by: 1.5 * s,
        class: RoadClass::Street,
    }));
    let new: Vec<RoadId> = (before as RoadId / 2..w.roads.lane_count() as RoadId / 2)
        .filter(|&r| w.district_of(r) == 1)
        .collect();
    assert!(new.len() >= 3, "both blocks' halves and the split street");
    assert!(new.iter().all(|&r| speed(&w, r) == ALLEY_SPEED));
}

#[test]
fn a_decision_fixes_the_district_until_its_term_ends() {
    let mut w = town();
    let inside = quarter(&mut w);
    let (at, next) = (block(&w, 1, 1), block(&w, 0, 1));
    assert!(calm(&mut w, 1, true));
    assert_eq!(w.decisions_left(), 1);
    assert_eq!(
        w.plan_district(&[at, next], false).refusal,
        DistrictRefusal::Held
    );
    assert!(!draw(&mut w, &[at], true));
    // Nor by a drag that starts elsewhere.
    assert!(!draw(&mut w, &[next, at], true));
    assert!(!calm(&mut w, 1, false) && !calm(&mut w, 2, true));
    go_to(&mut w, 5);
    assert_eq!(w.districts()[0].held_until, None);
    assert_eq!(speed(&w, inside), ALLEY_SPEED, "it goes on until changed");
    assert!(draw(&mut w, &[at, next], false));
    assert!(calm(&mut w, 1, false));
    assert_eq!(speed(&w, inside), STREET_SPEED);
}

#[test]
fn taking_a_calm_districts_ground_lifts_the_rule() {
    let mut w = town();
    let inside = quarter(&mut w);
    assert!(calm(&mut w, 1, true));
    go_to(&mut w, 5);
    let all = [(1, 1), (2, 1), (2, 2), (1, 2)].map(|(c, r)| block(&w, c, r));
    assert!(draw(&mut w, &all, true));
    assert_eq!(speed(&w, inside), STREET_SPEED);
    assert!(draw(&mut w, &all, false));
    assert_eq!(speed(&w, inside), STREET_SPEED, "the new one starts afresh");
}

#[test]
fn districts_are_saved_and_impossible_ones_refused() {
    let mut w = town();
    let inside = quarter(&mut w);
    let plain = w.state_hash();
    assert!(calm(&mut w, 1, true));
    assert_ne!(w.state_hash(), plain);
    let mut loaded = World::load(&w.save().unwrap()).unwrap();
    assert_eq!(loaded.state_hash(), w.state_hash());
    assert_eq!(loaded.roads.version, w.roads.version, "nothing to redo");
    assert!(loaded.roads.is_calm(inside));
    assert_eq!(loaded.districts(), w.districts());
    for _ in 0..300 {
        w.tick();
        loaded.tick();
    }
    assert_eq!(loaded.state_hash(), w.state_hash());
    let bad = |change: fn(&mut Districts)| {
        let mut w = World::load(&w.save().unwrap()).unwrap();
        change(&mut w.districts);
        World::load(&w.save().unwrap()).is_err()
    };
    assert!(bad(|d| d.cells[0] = 13), "a district past the last");
    assert!(bad(|d| d.cells.truncate(9)), "half a map");
    assert!(bad(|d| d.rules[0].free_from[0] = 99), "held for ever");
    assert!(bad(|d| d.cells.fill(0)), "rules without ground");
    assert!(bad(|d| d.rules[0].free_from.clear()), "calm by nobody");
    assert!(bad(|d| d.rules[0].free_from.push(0)), "a rule unknown");
    assert!(
        bad(|d| {
            d.cells[0] = 2;
            d.rules.push(d.rules[0].clone());
        }),
        "two decided with one decision"
    );
}

#[test]
fn ground_left_without_a_block_can_still_be_taken_out() {
    let mut w = town();
    let (a, b) = (block(&w, 0, 0), block(&w, 1, 0));
    assert!(draw(&mut w, &[a, b], false));
    assert!(w.apply(Command::DeleteRoad { x: 0.0, y: a.1 }));
    assert!(w.blocks.at(a).is_none(), "its block is open now");
    let plan = w.plan_district(&[a], true);
    assert_eq!(
        (plan.refusal, plan.outlines.len()),
        (DistrictRefusal::None, 1)
    );
    // Not while a decision holds the borders.
    assert!(calm(&mut w, 1, true));
    assert!(!draw(&mut w, &[a], true));
    go_to(&mut w, 5);
    assert!(draw(&mut w, &[a, a], true));
    assert_eq!([w.district_at(a), w.district_at(b)], [0, 1]);
}

#[test]
fn the_hash_tells_which_streets_are_calm() {
    let mut w = town();
    let inside = quarter(&mut w);
    assert!(calm(&mut w, 1, true));
    let hash = w.state_hash();
    let mut calm = w.calm_roads();
    calm[inside as usize] = false;
    w.roads.set_limits(calm, Vec::new());
    assert_ne!(w.state_hash(), hash);
}
