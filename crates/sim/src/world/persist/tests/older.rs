//! Saves of older versions, made here by undoing what each version added.
use super::*;

/// Bytes at the end of a save for a city without buses, its empty lists and day 0, and with
/// nobody out by bike.
const NO_BUSES: usize = 15;
/// Bytes after those in a save for a flat map.
const NO_LAND: usize = 3;
/// Empty battery, via, line mode, five park, two design, two crosswalk and three stage lists at the
/// end of a save, then the fare, a council that decided nothing, no districts and 3 bytes of climate.
const NO_STORES: usize = 15 + 4 + 2 + 3;

#[test]
fn dense_owners_migrate_to_smaller_saves_without_changing_the_world() {
    let mut w = zoned_town();
    for c in 0..w.citizens.active.len() as u32 {
        w.cancel_citizen_trip(c); // Nobody is out by bike.
    }
    w.citizens.bike_out.fill(false);
    w.name = "Old Town".to_owned();
    w.treasury.carry = 0; // Valid in both dollar-minutes (v12) and cents (v13+).
    w.buildings.care.fill(Default::default());
    w.parking = Default::default();
    w.populate_legacy_stalls();
    w.sync_parking_curbs();
    let compact = w.save().unwrap();
    let cells = w.zones.cells.len();
    assert!(!w.lots.is_empty());
    w.lots.save_dense_owners(cells);
    let dense = w.save().unwrap();
    assert!(dense.len() >= compact.len() + cells);
    assert!(matches!(
        World::load(&dense),
        Err(SaveError::Invalid("cell owners"))
    ));
    // Version 14 ended with the name; three bytes of empty tracks,
    // one of no truck budgets, `NO_BUSES`, `NO_LAND` and `NO_STORES` follow it now.
    let care = postcard::experimental::serialized_size(&w.buildings.care).unwrap();
    let park = postcard::experimental::serialized_size(&w.parking).unwrap();
    let mut dense =
        signed(&dense[HEADER..dense.len() - park - care - 4 - NO_BUSES - NO_LAND - NO_STORES]);
    dense[8..12].copy_from_slice(&14u32.to_le_bytes());
    let loaded = World::load(&dense).unwrap();
    assert_eq!(loaded.save().unwrap(), compact);
    assert_eq!(loaded.state_hash(), w.state_hash());
    for i in 0..cells as u32 {
        assert_eq!(loaded.lots.owner(i), w.lots.owner(i));
    }
    let mut old = signed(&dense[HEADER..dense.len() - 1 - w.name.len()]);
    for version in [12u32, 13] {
        old[8..12].copy_from_slice(&version.to_le_bytes());
        let migrated = World::load(&old).unwrap();
        assert_eq!(
            migrated.lots.active_lots().count(),
            w.lots.active_lots().count()
        );
        assert!(migrated.name.is_empty());
    }
}

#[test]
fn older_versions_load_and_a_version_12_remainder_is_in_cents() {
    let mut w = World::empty(Config::default(), 10, 10);
    w.treasury.carry = 59;
    w.transit.fare = Default::default(); // Buses were free.
    // An empty town ends with one byte for its empty name, three for its empty tracks, one
    // for no truck budgets, `NO_BUSES`, `NO_LAND` and `NO_STORES`: version 20 lacks the last,
    // version 19 the last two, version 17 the last three, version 16 the last four, versions 14
    // and 15 have only the name, versions 12 and 13 none of them.
    let save = w.save().unwrap();
    let park = postcard::experimental::serialized_size(&w.parking).unwrap();
    let save = &save[..save.len() - park - 1 - NO_STORES]; // Empty home condition list.
    let mut old = signed(&save[HEADER..]);
    old[8..12].copy_from_slice(&20u32.to_le_bytes());
    assert_eq!(World::load(&old).unwrap().state_hash(), w.state_hash());
    let save = &save[..save.len() - NO_LAND];
    let mut old = signed(&save[HEADER..]);
    old[8..12].copy_from_slice(&19u32.to_le_bytes());
    assert_eq!(World::load(&old).unwrap().state_hash(), w.state_hash());
    let mut old = signed(&save[HEADER..save.len() - 1]); // Nobody out by bike.
    old[8..12].copy_from_slice(&18u32.to_le_bytes());
    assert_eq!(World::load(&old).unwrap().state_hash(), w.state_hash());
    let save = &save[..save.len() - NO_BUSES];
    let mut old = signed(&save[HEADER..]);
    old[8..12].copy_from_slice(&17u32.to_le_bytes());
    assert_eq!(World::load(&old).unwrap().state_hash(), w.state_hash());
    let mut old = signed(&save[HEADER..save.len() - 1]);
    old[8..12].copy_from_slice(&16u32.to_le_bytes());
    assert_eq!(World::load(&old).unwrap().state_hash(), w.state_hash());
    let mut old = signed(&save[HEADER..save.len() - 4]);
    for version in [14u32, 15] {
        old[8..12].copy_from_slice(&version.to_le_bytes());
        assert_eq!(World::load(&old).unwrap().state_hash(), w.state_hash());
    }
    let mut old = signed(&save[HEADER..save.len() - 5]);
    old[8..12].copy_from_slice(&13u32.to_le_bytes());
    assert_eq!(World::load(&old).unwrap().treasury.carry, 59);
    old[8..12].copy_from_slice(&12u32.to_le_bytes());
    assert_eq!(World::load(&old).unwrap().treasury.carry, 5_900);
    assert_eq!(World::load(&w.save().unwrap()).unwrap().treasury.carry, 59);
}
