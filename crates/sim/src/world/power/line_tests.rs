//! What power lines cost (ADR 0073).

use super::super::World;
use super::super::money::LINE_RATES;
use crate::power::PlantKind;
use crate::road::RoadClass;
use crate::{Command, Config, Era};

fn world() -> World {
    World::empty(Config::default(), 40, 40)
}

fn line(w: &mut World, a: (f32, f32), b: (f32, f32)) -> bool {
    w.apply(Command::BuildLine {
        ax: a.0,
        ay: a.1,
        bx: b.0,
        by: b.1,
    })
}

const A: (f32, f32) = (0.0, 0.0);
const B: (f32, f32) = (300.0, 400.0);

#[test]
fn the_preview_says_how_long_a_line_is_and_what_it_costs() {
    let mut w = world();
    let mut out = Vec::new();
    w.write_line_preview(A.0, A.1, B.0, B.1, &mut out);
    assert_eq!(out[6..], [500.0, 2_000.0, 1.0]);
    let before = w.money().balance;
    assert!(line(&mut w, A, B));
    assert_eq!(before - w.money().balance, 2_000);
    assert_eq!(w.money().utilities, 20);
    w.write_line_preview(A.0, A.1, B.0, B.1, &mut out);
    assert!(out.is_empty(), "the line stands already");
}

#[test]
fn a_line_the_city_cannot_pay_for_is_refused() {
    let mut w = world();
    w.treasury.balance = 1_999;
    let (hash, mut out) = (w.state_hash(), Vec::new());
    w.write_line_preview(A.0, A.1, B.0, B.1, &mut out);
    assert_eq!(out[6..], [500.0, 2_000.0, 0.0]);
    assert!(!line(&mut w, A, B));
    assert_eq!(w.state_hash(), hash);
    w.treasury.balance = 2_000;
    assert!(line(&mut w, A, B));
    assert_eq!(w.money().balance, 0);
}

#[test]
fn undo_refunds_a_line_and_redo_charges_it_again() {
    let mut w = world();
    let start = w.money().balance;
    assert!(line(&mut w, A, B));
    assert!(w.apply(Command::Undo));
    assert_eq!((w.money().balance, w.money().utilities), (start, 0));
    assert!(w.apply(Command::Redo));
    assert_eq!(
        (w.money().balance, w.money().utilities),
        (start - 2_000, 20)
    );
    // Bulldozing refunds nothing, as for a plant, and taking that back is free.
    assert!(w.apply(Command::DeleteRoad { x: 150.0, y: 200.0 }));
    assert_eq!((w.money().balance, w.money().utilities), (start - 2_000, 0));
    assert!(w.apply(Command::Undo));
    assert_eq!(w.money().balance, start - 2_000);
}

#[test]
fn a_line_is_cheaper_than_any_road_that_would_carry_the_power_in_either_era() {
    for era in [Era::Village, Era::Town] {
        let road = |class| {
            let mut w = world().with_era(era);
            let before = w.money();
            assert!(w.apply(Command::BuildRoad {
                ax: 0.0,
                ay: 0.0,
                bx: 1_000.0,
                by: 0.0,
                class,
            }));
            let after = w.money();
            (before.balance - after.balance, after.upkeep - before.upkeep)
        };
        let line = (
            (LINE_RATES.0 * 1_000.0) as i64,
            (LINE_RATES.1 * 1_000.0) as i64,
        );
        let street = road(RoadClass::Street);
        assert!(line.0 < street.0 && line.1 < street.1, "{era:?} {street:?}");
    }
}

/// A city saved before lines cost money keeps its lines. Their undo steps hold the nothing that
/// was paid, so taking one back gives nothing, and redo charges nothing.
#[test]
fn a_line_that_was_free_gives_nothing_back() {
    let mut w = world();
    let start = w.money().balance;
    assert!(line(&mut w, A, B));
    w.treasury.balance = start;
    w.history.newest_was_free();
    assert!(w.apply(Command::Undo));
    assert_eq!(w.money().balance, start);
    assert!(w.apply(Command::Redo));
    assert_eq!(w.money().balance, start);
}

/// A line may cross the river if both its ends stand on land (ADR 0074). The poles the game draws
/// between them may stand in the water. It is charged by its length like any other.
#[test]
fn a_line_over_the_river_is_charged_by_its_length() {
    let mut w = World::river(
        Config {
            seed: 1,
            ..Config::default()
        },
        20,
        20,
    );
    let wet = |w: &World, x: f32| w.land.in_river((x, 0.0));
    let first = (-1_200..1_200).map(|x| x as f32).find(|&x| wet(&w, x));
    let a = first.unwrap() - 20.0;
    let b = (0..)
        .map(|i| a + 30.0 + i as f32)
        .find(|&x| !wet(&w, x))
        .unwrap()
        + 20.0;
    let before = w.money().balance;
    assert!(line(&mut w, (a, 0.0), (b, 0.0)));
    let cost = (f64::from(b - a) * LINE_RATES.0).round() as i64;
    assert_eq!(before - w.money().balance, cost);
    assert!(
        !line(&mut w, (a, 200.0), (a + 40.0, 0.0)),
        "no pole in the water"
    );
}

#[test]
fn plants_and_lines_cost_money_and_upkeep_but_bulldozing_is_free() {
    use crate::world::plant_price;
    let mut w = World::new(
        Config::default(),
        crate::road::RoadNetwork::generate_lattice(4, 3, 120.0),
        crate::rng::Rng::new(1),
    );
    let start = w.money();
    let mut balance = start.balance;
    let mut utilities = 0;
    for (kind, x, y) in [
        (PlantKind::Coal, 391.0, 60.0),
        (PlantKind::Wind, 500.0, 60.0),
        (PlantKind::Solar, 500.0, 180.0),
    ] {
        assert!(w.apply(Command::PlacePlant { kind, x, y }));
        let (cost, upkeep) = plant_price(kind);
        balance -= cost;
        utilities += upkeep;
        assert_eq!(w.money().balance, balance, "{kind:?} costs {cost}");
        assert_eq!(w.money().utilities, utilities);
    }
    assert_eq!(w.money().upkeep, start.upkeep, "road upkeep is separate");
    assert!(line(&mut w, (500.0, 60.0), (362.0, 60.0)));
    // 87 m from the turbine's terminal to the coal plant's.
    balance -= 349;
    assert_eq!(w.money().balance, balance, "a line costs $4 a metre");
    assert_eq!(w.money().utilities, utilities + 3, "and $0.04 an hour");
    for (x, y) in [(450.0, 60.0), (500.0, 60.0), (500.0, 180.0), (391.0, 60.0)] {
        assert!(w.apply(Command::DeleteRoad { x, y }));
        assert_eq!(w.money().balance, balance, "power demolition is free");
    }
    assert_eq!(w.money().utilities, 0, "upkeep ends with the plant");
    assert_eq!(w.power.active_plants().count(), 0);
}
