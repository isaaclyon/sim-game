//! Store towers from before offices had a zone of their own (ADR 0075).
use super::offices::{fill, of, town};
use super::*;
use crate::power::PlantKind;
use crate::water::WaterKind;
use crate::world::SchoolKind;
use crate::zone::Zone;

/// A grown town whose first store is the tower an older build would have put there.
fn town_with_tower() -> (World, u32) {
    let mut w = town(&[Zone::CommercialHigh], 8_000);
    let tower = of(&w, Zone::CommercialHigh)[0];
    w.buildings.height[tower as usize] = 20.0;
    (w, tower)
}

fn burn(w: &mut World, b: u32) {
    w.start_fire(b, w.totals.tick);
    w.tick();
    assert!(!w.buildings.active[b as usize]);
}

/// Runs until the lot of `gone` is built on again.
fn regrown(w: &mut World, gone: u32) -> u32 {
    let lot = w.buildings.lot[gone as usize];
    for _ in 0..120_000 {
        w.tick();
        let on = |&b: &u32| w.buildings.lot[b as usize] == lot;
        if let Some(b) = w.buildings.active_buildings().find(on) {
            return b;
        }
    }
    panic!("nothing grew back");
}

fn footprint_area(w: &World, b: u32) -> f32 {
    residents::ring_area(w.buildings.footprint(b))
}

#[test]
fn a_burnt_store_tower_grows_back_as_a_tower_each_time() {
    let (mut w, tower) = town_with_tower();
    let small = footprint_area(&w, tower);
    burn(&mut w, tower);
    // The lot remembers across a save.
    let mut w = World::load(&w.save().unwrap()).unwrap();
    let again = regrown(&mut w, tower);
    assert_eq!(w.buildings.zone[again as usize], Zone::CommercialHigh);
    assert_eq!(w.buildings.height[again as usize], 20.0);
    assert!(
        footprint_area(&w, again) > small * 1.2,
        "a tower fills its lot"
    );
    assert!(w.supply_holds());
    burn(&mut w, again);
    let third = regrown(&mut w, again);
    assert_eq!(w.buildings.height[third as usize], 20.0);
}

#[test]
fn a_bulldozed_store_tower_grows_back_as_a_store_of_today() {
    let (mut w, tower) = town_with_tower();
    let ring = w.buildings.footprint(tower);
    let n = ring.len() as f32;
    let (x, y) = (ring.iter()).fold((0.0, 0.0), |s, p| (s.0 + p.0 / n, s.1 + p.1 / n));
    assert!(w.apply(Command::DeleteRoad { x, y }));
    assert!(!w.buildings.active[tower as usize]);
    let again = regrown(&mut w, tower);
    assert!(w.buildings.height[again as usize] <= 9.0);
}

#[test]
fn a_repainted_store_tower_grows_back_as_a_store_of_today() {
    // Repainted while it stands: it closes, and the lot is painted back once it is gone.
    let (mut w, tower) = town_with_tower();
    fill(&mut w, 180.0, Zone::IndustrialLow);
    while w.buildings.active[tower as usize] {
        w.tick();
    }
    fill(&mut w, 180.0, Zone::CommercialHigh);
    let again = regrown(&mut w, tower);
    assert_eq!(w.buildings.zone[again as usize], Zone::CommercialHigh);
    assert!(w.buildings.height[again as usize] <= 9.0);

    // Repainted while it lies in ruins.
    let (mut w, tower) = town_with_tower();
    burn(&mut w, tower);
    fill(&mut w, 180.0, Zone::IndustrialLow);
    fill(&mut w, 180.0, Zone::CommercialHigh);
    let again = regrown(&mut w, tower);
    assert!(w.buildings.height[again as usize] <= 9.0);
}

fn middle(w: &World, b: u32) -> (f32, f32) {
    let ring = w.buildings.footprint(b);
    let n = ring.len() as f32;
    (ring.iter()).fold((0.0, 0.0), |s, p| (s.0 + p.0 / n, s.1 + p.1 / n))
}

#[test]
fn a_tower_painted_as_offices_and_back_is_the_tower_it_was() {
    let (mut w, _) = town_with_tower();
    let staffed = |&b: &u32| w.residents.workers[b as usize] > 0;
    let tower = (of(&w, Zone::CommercialHigh).into_iter().find(staffed)).unwrap();
    w.buildings.height[tower as usize] = 20.0;
    let staff = w.residents.workers[tower as usize];
    let ring = w.buildings.footprint(tower).to_vec();
    fill(&mut w, 180.0, Zone::Office);
    assert_eq!(w.buildings.zone[tower as usize], Zone::Office);
    let mut drawn = Vec::new();
    w.buildings.write_snapshot(&w.lots, &mut drawn);
    let mut at = 0;
    while at < drawn.len() {
        assert!(
            drawn[at] != 10.0 || drawn[at + 2] == 0.0,
            "the mark is drawn"
        );
        at += 6 + 2 * drawn[at + 5] as usize;
    }
    // It remembers across a save.
    let mut w = World::load(&w.save().unwrap()).unwrap();
    fill(&mut w, 180.0, Zone::CommercialHigh);
    let b = tower as usize;
    assert_eq!(w.buildings.zone[b], Zone::CommercialHigh);
    assert_eq!((w.buildings.height[b], w.buildings.roof[b]), (20.0, 0));
    assert_eq!(w.buildings.footprint(tower), ring);
    assert_eq!(w.residents.workers[b], staff);
    assert!(!w.building_closing(tower));
    assert!(w.supply_holds());
}

#[test]
fn a_tower_that_grew_as_offices_never_becomes_a_store() {
    let mut w = town(&[Zone::Office], 8_000);
    let offices = of(&w, Zone::Office);
    assert!(
        offices
            .iter()
            .any(|&b| w.buildings.height[b as usize] > 9.0)
    );
    fill(&mut w, 180.0, Zone::CommercialHigh);
    assert!(offices.iter().all(|&b| w.building_closing(b)));
    assert!(of(&w, Zone::CommercialHigh).is_empty());
}

/// A town that wants no offices, with an old tower painted as offices.
fn sated_town() -> (World, u32) {
    let (mut w, tower) = town_with_tower();
    fill(&mut w, 180.0, Zone::Office);
    for c in 0..w.citizens.active.len() {
        w.citizens.education[c] = crate::citizen::Education::Primary;
    }
    w.recount_offices();
    // Power and water to spare, so only demand can hold a lot back.
    w.treasury.balance = 100_000_000;
    for i in 0..3 {
        assert!(w.apply(Command::PlacePlant {
            kind: PlantKind::Coal,
            x: 60.0 + 150.0 * i as f32,
            y: -45.0
        }));
        assert!(w.apply(Command::PlaceWater {
            kind: WaterKind::Pump,
            x: -25.0,
            y: 30.0 + 70.0 * i as f32
        }));
    }
    w.cfg.ignore_demand = false;
    assert!(w.demand().offices < 0);
    (w, tower)
}

#[test]
fn an_old_tower_that_burns_as_offices_returns_without_demand() {
    let (mut w, tower) = sated_town();
    burn(&mut w, tower);
    let again = regrown(&mut w, tower);
    assert_eq!(w.buildings.zone[again as usize], Zone::Office);
    assert_eq!(w.buildings.height[again as usize], 20.0);
    // It is still the old tower: painted back, it is a store again.
    fill(&mut w, 180.0, Zone::CommercialHigh);
    assert_eq!(w.buildings.zone[again as usize], Zone::CommercialHigh);
    assert!(!w.building_closing(again));
}

#[test]
fn an_old_tower_bulldozed_as_offices_waits_for_demand() {
    let (mut w, tower) = sated_town();
    let (x, y) = middle(&w, tower);
    assert!(w.apply(Command::DeleteRoad { x, y }));
    assert!(!w.buildings.active[tower as usize]);
    let lot = w.buildings.lot[tower as usize];
    for _ in 0..30_000 {
        w.tick();
    }
    assert!(w.demand().offices <= 0);
    let waiting = (
        w.buildings.waiting_for_power(),
        w.buildings.waiting_for_water(),
    );
    assert_eq!(waiting, (0, 0), "only demand holds it back");
    assert!(!(w.buildings.active_buildings()).any(|b| w.buildings.lot[b as usize] == lot));
}

#[test]
fn clearing_a_burnt_towers_ruins_only_skips_the_wait() {
    let (mut w, tower) = town_with_tower();
    let (x, y) = middle(&w, tower);
    burn(&mut w, tower);
    assert!(w.apply(Command::DeleteRoad { x, y }));
    assert!(!w.fire.ruined(w.buildings.lot[tower as usize]));
    let burnt = w.totals.tick;
    let again = regrown(&mut w, tower);
    assert!(w.totals.tick - burnt < w.secs_to_ticks(120.0));
    assert_eq!(w.buildings.height[again as usize], 20.0);
}

#[test]
fn undoing_what_was_built_over_a_burnt_towers_ruins_lets_it_return() {
    const WIND: PlantKind = PlantKind::Wind;
    const PRIMARY: SchoolKind = SchoolKind::Primary;
    let pieces: [fn(f32, f32) -> Command; 4] = [
        |x, y| Command::PlacePlant { kind: WIND, x, y },
        |x, y| Command::PlaceStation { x, y },
        |x, y| Command::PlaceSchool {
            kind: PRIMARY,
            x,
            y,
        },
        |x, y| Command::BuildLine {
            ax: x,
            ay: y - 10.0,
            bx: x,
            by: y + 10.0,
        },
    ];
    for (i, piece) in pieces.iter().enumerate() {
        let (mut w, tower) = town_with_tower();
        let (x, y) = middle(&w, tower);
        burn(&mut w, tower);
        w.treasury.balance = 10_000_000;
        assert!(w.apply(piece(x, y)), "piece {i}");
        assert!(w.apply(Command::Undo));
        // Undo does not zone again what the piece unzoned (ADR 0051): if that was most of the
        // lot, the player has to. A line unzones nothing.
        let lot = w.buildings.lot[tower as usize];
        if w.lots.zone(lot, &w.zones) == Zone::None {
            assert!(i != 3, "a line unzoned the lot");
            fill(&mut w, 180.0, Zone::CommercialHigh);
        }
        let again = regrown(&mut w, tower);
        assert_eq!(w.buildings.height[again as usize], 20.0, "piece {i}");
    }
}

/// A piece may unzone most of a small lot, so unzoned land remembers; so does land painted as
/// offices, as it would under a standing tower.
#[test]
fn ruins_unzoned_or_painted_as_offices_and_back_let_the_tower_return() {
    for between in [Zone::None, Zone::Office] {
        let (mut w, tower) = town_with_tower();
        burn(&mut w, tower);
        fill(&mut w, 180.0, between);
        fill(&mut w, 180.0, Zone::CommercialHigh);
        let again = regrown(&mut w, tower);
        assert_eq!(w.buildings.height[again as usize], 20.0, "{between:?}");
    }
}
