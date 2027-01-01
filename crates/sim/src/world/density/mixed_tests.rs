//! Mixed use (ADR 0111): homes and shops in one building, where the land allows it and the place asks for it.
use super::outlook::Hold;
use super::tests::{count, run, town};
use super::*;
use crate::Command;
use crate::era::Era;
use crate::zone::Pick;

fn sweep(w: &mut World, block: usize, zone: Zone) -> bool {
    w.apply(Command::ZoneSweep {
        pick: Pick::Block,
        path: vec![(655.0 + block as f32 * 110.0, 655.0)],
        zone,
    })
}

/// The town with its homes and shops open to any size and mixed use, all short of everything.
fn mixed_town() -> World {
    let mut w = town(3, Zone::Homes);
    assert!(sweep(&mut w, 3, Zone::Shops));
    for block in 0..4 {
        assert!(sweep(&mut w, block, Zone::HomesMixed));
    }
    w.cfg.ignore_demand = true;
    w
}

/// Runs as if every place had `jobs` in reach.
fn run_at(w: &mut World, jobs: f32, secs: u32) {
    for _ in 0..secs / 10 {
        w.density.shortage = 10_000.0;
        w.density.access.fill(jobs);
        w.density.find_peak();
        run(w, 10);
    }
}

fn floors(w: &World) -> Vec<u32> {
    (w.buildings.active_buildings())
        .filter(|&b| w.buildings.zone[b as usize] == Zone::Mixed)
        .map(|b| ((w.buildings.height[b as usize] - 4.0) / 3.0) as u32)
        .collect()
}

#[test]
fn the_brush_adds_to_homes_and_shops_of_any_size_and_leaves_the_rest() {
    let mut w = town(3, Zone::Homes);
    assert!(sweep(&mut w, 1, Zone::ResidentialLow));
    assert!(sweep(&mut w, 2, Zone::Shops));
    let zone =
        |w: &World, block: usize| (w.zones.zone_at(615.0 + block as f32 * 110.0, 655.0)).unwrap();
    assert!(sweep(&mut w, 0, Zone::HomesMixed));
    assert_eq!(zone(&w, 0), Zone::HomesMixed);
    assert!(!sweep(&mut w, 0, Zone::HomesMixed), "already allowed");
    assert!(!sweep(&mut w, 1, Zone::HomesMixed), "houses stay houses");
    assert!(sweep(&mut w, 2, Zone::HomesMixed));
    assert_eq!(zone(&w, 2), Zone::ShopsMixed);
    assert!(!sweep(&mut w, 4, Zone::HomesMixed), "not among workshops");
    assert!(w.apply(Command::Undo));
    assert_eq!(zone(&w, 2), Zone::Shops);
    assert!(
        sweep(&mut w, 0, Zone::Homes),
        "and the plain brush takes it back"
    );
    assert_eq!(zone(&w, 0), Zone::Homes);
}

#[test]
fn out_of_the_way_shops_get_one_flat_at_most_and_the_middle_fills_in_step_by_step() {
    let mut w = mixed_town();
    run_at(&mut w, 0.0, 1_500);
    // Good land may be worth one flat over the shop.
    assert!(floors(&w).iter().all(|&n| n == 1), "{:?}", floors(&w));
    assert!(count(&w, Zone::CommercialLow) > 5 && count(&w, Zone::ResidentialLow) > 20);
    let mut tallest = 0;
    for _ in 0..25 {
        run_at(&mut w, 50_000.0, 400);
        tallest = tallest.max(floors(&w).into_iter().max().unwrap_or(0));
    }
    assert!(floors(&w).len() > 3 && tallest >= 2, "{:?}", floors(&w));
    assert!(w.supply_holds());
}

#[test]
fn without_leave_to_mix_no_shop_gets_flats() {
    let mut w = mixed_town();
    for block in 0..3 {
        assert!(sweep(&mut w, block, Zone::Homes));
    }
    assert!(sweep(&mut w, 3, Zone::Shops));
    run_at(&mut w, 50_000.0, 6_000);
    assert_eq!(count(&w, Zone::Mixed), 0);
}

#[test]
fn flats_over_shops_leave_the_demand_for_houses_and_wait_for_builders() {
    let mut w = mixed_town();
    run_at(&mut w, 0.0, 1_200);
    w.cfg.ignore_demand = false;
    w.density.since.clear();
    w.density.access.fill(50_000.0);
    w.density.find_peak();
    let shop = (w.buildings.active_buildings())
        .find(|&b| w.buildings.zone[b as usize] == Zone::CommercialLow)
        .unwrap();
    // Only families wanting a house are left to ask.
    w.density.shortage = 0.0;
    let of = |w: &World| w.home_outlook(shop).unwrap();
    assert_eq!(
        (of(&w).next, of(&w).hold),
        (Zone::Mixed, Some(Hold::Demand))
    );
    w.density.shortage = 10_000.0;
    w.density.families = -10_000;
    w.take_builders(Zone::Mixed, 100_000);
    assert_eq!(of(&w).hold, Some(Hold::Builders));
    w.density.access.fill(0.0);
    w.density.peak = 50_000.0;
    assert_eq!(of(&w).hold, Some(Hold::Place));
}

#[test]
fn mixed_use_waits_for_the_town() {
    let mut w = town(3, Zone::Homes);
    w.era = Era::Village;
    assert!(!sweep(&mut w, 0, Zone::HomesMixed));
}

#[test]
fn flats_over_shops_zoned_before_stay_and_their_land_allows_both() {
    let mut w = town(3, Zone::Homes);
    w.cfg.ignore_demand = true;
    assert!(sweep(&mut w, 0, Zone::Mixed));
    run(&mut w, 1_500);
    let before = count(&w, Zone::Mixed);
    assert!(before > 3);
    w.open_up_land();
    assert!(!w.zones.cells.contains(&(Zone::Mixed as u8)));
    assert!(w.zones.cells.contains(&(Zone::HomesMixed as u8)));
    w.cfg.ignore_demand = false;
    run(&mut w, 300);
    assert_eq!(count(&w, Zone::Mixed), before);
    assert!(sweep(&mut w, 0, Zone::Homes));
    run(&mut w, 300);
    assert_eq!(
        count(&w, Zone::Mixed),
        before,
        "also without leave for more"
    );
    let mut again = World::load(&w.save().unwrap()).unwrap();
    assert_eq!(again.state_hash(), w.state_hash());
    run(&mut w, 600);
    run(&mut again, 600);
    assert_eq!(again.state_hash(), w.state_hash());
}

#[test]
fn whatever_the_review_ranks_can_become_something() {
    let mut w = mixed_town();
    for _ in 0..20 {
        run_at(&mut w, 50_000.0, 300);
        for b in w.buildings.active_buildings() {
            let zone = w.buildings.zone[b as usize];
            assert!(
                w.home_strain(b).is_none() || w.building_closing(b) || w.home_outlook(b).is_some(),
                "{zone:?} takes a place in the review and never changes"
            );
        }
    }
    let done = [Zone::Townhouse, Zone::WalkUp, Zone::Plex, Zone::Mixed];
    assert!(done.iter().any(|&z| count(&w, z) > 0));
}

#[test]
fn nothing_goes_from_a_shop_or_bare_land_to_a_tall_block_at_once() {
    let mut w = mixed_town();
    let mut size = std::collections::BTreeMap::new();
    for _ in 0..1_500 {
        run_at(&mut w, 50_000.0, 10);
        for b in w.buildings.active_buildings() {
            if w.buildings.zone[b as usize] == Zone::Mixed {
                let flats = ((w.buildings.height[b as usize] - 4.0) / 3.0) as u32;
                let (at, was) = size.entry(w.buildings.lot[b as usize]).or_insert((b, 0));
                if *at != b {
                    assert!(
                        *was > 0 && flats < 4 || *was > 1,
                        "{was} floors, then {flats}"
                    );
                }
                (*at, *was) = (b, flats);
            }
        }
    }
    assert!(size.values().any(|s| s.1 > 1));
}

#[test]
fn a_school_or_park_someone_placed_has_nothing_to_become() {
    let mut w = mixed_town();
    for (k, x) in [660.0, 770.0, 880.0].into_iter().enumerate() {
        w.apply(Command::PlacePark {
            kind: crate::world::ParkKind::ALL[k],
            x,
            y: 597.0,
        });
    }
    let placed: Vec<_> = (w.buildings.active_buildings())
        .filter(|&b| w.buildings.zone[b as usize] == Zone::PublicSpace)
        .collect();
    assert!(!placed.is_empty());
    assert!(
        placed
            .iter()
            .all(|&b| w.outlook(b).is_none() && w.home_strain(b).is_none())
    );
}
