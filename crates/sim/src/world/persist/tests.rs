//! Saves that pass the envelope checks but hold inconsistent state are refused.
use super::*;
use crate::agents::AgentState;
use crate::road::RoadClass;
use crate::water::WaterKind;
use crate::{Command, Config, Zone};
use std::cmp::Reverse;

fn town() -> World {
    let mut w = World::generate(Config::default(), 4, 4);
    w.apply(Command::SpawnAgents { count: 30 });
    for _ in 0..100 {
        w.tick();
    }
    w
}

/// Homes, shops and industry with residents, cars and walkers.
fn zoned_town() -> World {
    let mut w = World::new(
        Config {
            ignore_demand: true,
            ..Config::default()
        },
        crate::road::RoadNetwork::generate_lattice(5, 3, 120.0),
        crate::rng::Rng::new(3),
    );
    for (x, zone) in [
        (50.0, Zone::ResidentialLow),
        (170.0, Zone::CommercialLow),
        (290.0, Zone::IndustrialLow),
        (410.0, Zone::ResidentialHigh),
    ] {
        assert!(w.apply(Command::FillBlock { x, y: 50.0, zone }));
    }
    w.apply(Command::SpawnAgents { count: 100 });
    for _ in 0..1500 {
        w.tick();
    }
    assert!(w.residents.employed > 0);
    w
}

fn refused(w: &World) -> SaveError {
    World::load(&w.save().unwrap())
        .err()
        .expect("inconsistent save loaded")
}

/// Re-signs `payload` so only decoding and validation can reject it.
fn signed(payload: &[u8]) -> Vec<u8> {
    let mut out = MAGIC.to_vec();
    out.extend_from_slice(&SAVE_VERSION.to_le_bytes());
    out.extend_from_slice(&(payload.len() as u64).to_le_bytes());
    out.extend_from_slice(&checksum(payload).to_le_bytes());
    out.extend_from_slice(payload);
    out
}

#[test]
fn a_consistent_town_loads() {
    let w = town();
    assert!(w.validate().is_ok());
    assert!(World::load(&w.save().unwrap()).is_ok());
}

#[test]
fn dangling_ids_are_refused() {
    let mut w = town();
    w.agents.path[0].push(u32::MAX);
    assert_eq!(refused(&w), SaveError::Invalid("agent routes"));

    let mut w = town();
    w.traffic.queues[0].push_back(w.agents.len() as u32);
    assert_eq!(refused(&w), SaveError::Invalid("queued agents"));

    let mut w = town();
    w.wake.push(Reverse((0, 1_000_000)));
    assert_eq!(refused(&w), SaveError::Invalid("parked agents"));

    let mut w = town();
    w.roads.lane_to[0] = w.roads.node_count() as u32;
    assert_eq!(refused(&w), SaveError::Invalid("lane ends"));
}

#[test]
fn mismatched_lengths_are_refused() {
    let mut w = town();
    w.agents.pos.pop();
    assert_eq!(refused(&w), SaveError::Invalid("agent fields"));

    let mut w = town();
    w.zones.cells.pop();
    assert_eq!(refused(&w), SaveError::Invalid("zone grid size"));

    let mut w = town();
    w.cfg.dt = 0.0;
    assert_eq!(refused(&w), SaveError::Invalid("tick length"));
}

#[test]
fn a_signed_but_undecodable_payload_is_refused() {
    let save = town().save().unwrap();
    let payload = &save[HEADER..];
    assert!(World::load(&signed(payload)).is_ok());
    assert!(matches!(
        World::load(&signed(&payload[..payload.len() / 2])),
        Err(SaveError::Invalid(_))
    ));
    let mut longer = payload.to_vec();
    longer.push(0);
    assert_eq!(
        World::load(&signed(&longer)).err(),
        Some(SaveError::Invalid("payload has trailing bytes"))
    );
    // Arbitrary bytes do not decode as a world.
    assert!(World::load(&signed(&[0xff; 64])).is_err());
}

#[test]
fn length_and_checksum_mismatches_are_corrupt() {
    let save = town().save().unwrap();
    let mut flipped = save.clone();
    *flipped.last_mut().unwrap() ^= 1;
    assert_eq!(World::load(&flipped).err(), Some(SaveError::Corrupt));
    assert_eq!(
        World::load(&save[..save.len() - 1]).err(),
        Some(SaveError::Truncated)
    );
    assert_eq!(
        World::load(&save[..HEADER - 1]).err(),
        Some(SaveError::Truncated)
    );
}

#[test]
fn live_worlds_pass_validation_through_traffic_closures_and_edits() {
    let mut w = zoned_town();
    let edits = [
        Command::FillBlock {
            x: 170.0,
            y: 50.0,
            zone: Zone::ResidentialLow,
        },
        Command::BuildRoad {
            ax: 0.0,
            ay: 240.0,
            bx: 480.0,
            by: 360.0,
            class: RoadClass::Main,
        },
        Command::DeleteRoad { x: 360.0, y: 60.0 },
        Command::FillBlock {
            x: 290.0,
            y: 50.0,
            zone: Zone::None,
        },
    ];
    let mut seen = [false; 3];
    for cmd in edits {
        assert!(w.apply(cmd));
        assert_eq!(w.validate(), Ok(()), "right after an edit");
        for t in 0..1000 {
            w.tick();
            let s = w.stats();
            seen[0] |= s.driving > 0;
            seen[1] |= s.walking > 0;
            seen[2] |= s.entering > 0;
            if t % 5 == 0 {
                assert_eq!(w.validate(), Ok(()), "tick {}", w.tick_count());
            }
        }
    }
    assert_eq!(
        seen, [true; 3],
        "drivers, walkers and entering cars were checked"
    );
}

#[test]
fn non_finite_numbers_are_refused() {
    let mut w = town();
    w.cfg.dwell_max_s = f32::NAN;
    assert_eq!(refused(&w), SaveError::Invalid("dwell range"));

    let mut w = town();
    w.cfg.stuck_limit_s = f32::INFINITY;
    assert_eq!(refused(&w), SaveError::Invalid("config values"));

    let mut w = town();
    w.roads.node_x[0] = f32::NAN;
    assert_eq!(refused(&w), SaveError::Invalid("node positions"));

    let mut w = town();
    w.roads.lane_speed[0] = 0.0;
    assert_eq!(refused(&w), SaveError::Invalid("lane lengths and speeds"));

    let mut w = town();
    w.agents.pos[0] = f32::NAN;
    assert_eq!(refused(&w), SaveError::Invalid("agent motion"));

    let mut w = zoned_town();
    w.citizens.walk_speed[0] = f32::INFINITY;
    assert_eq!(refused(&w), SaveError::Invalid("citizen walking"));
}

#[test]
fn travelling_agents_need_a_current_lane() {
    let mut w = town();
    let a = w
        .agents
        .state
        .iter()
        .position(|&s| s == AgentState::Driving)
        .unwrap();
    w.agents.path_idx[a] = w.agents.path[a].len() as u32;
    assert_eq!(refused(&w), SaveError::Invalid("travelling agent routes"));

    let mut w = town();
    let a = w
        .agents
        .state
        .iter()
        .position(|&s| s == AgentState::Parked)
        .unwrap();
    w.agents.state[a] = AgentState::Entering;
    w.agents.path[a].clear();
    assert_eq!(refused(&w), SaveError::Invalid("travelling agent routes"));

    let mut w = town();
    let a = w
        .agents
        .state
        .iter()
        .position(|&s| s == AgentState::Parked)
        .unwrap();
    w.agents.state[a] = AgentState::Walking;
    w.agents.path[a] = vec![0];
    w.agents.path_idx[a] = 0;
    assert_eq!(refused(&w), SaveError::Invalid("walker citizens"));
}

#[test]
fn drivers_and_lane_queues_must_match() {
    let mut w = town();
    let a = w
        .agents
        .state
        .iter()
        .position(|&s| s == AgentState::Driving)
        .unwrap();
    let lane = w.agents.lane[a] as usize;
    w.traffic.queues[lane].retain(|&q| q as usize != a);
    w.traffic.inner[lane].retain(|&q| q as usize != a);
    assert_eq!(refused(&w), SaveError::Invalid("unqueued drivers"));

    let mut w = town();
    let a = w
        .agents
        .state
        .iter()
        .position(|&s| s == AgentState::Parked)
        .unwrap();
    w.traffic.queues[0].push_back(a as u32);
    assert_eq!(refused(&w), SaveError::Invalid("lane queue drivers"));
}

#[test]
fn counters_that_would_underflow_are_refused() {
    let mut w = zoned_town();
    w.residents.employed = w.residents.population + 1;
    assert_eq!(refused(&w), SaveError::Invalid("employment"));

    let mut w = zoned_town();
    w.residents.population -= 1;
    assert_eq!(refused(&w), SaveError::Invalid("population"));

    let mut w = zoned_town();
    let b = w.residents.workers.iter().position(|&n| n > 0).unwrap();
    w.residents.workers[b] -= 1;
    assert_eq!(refused(&w), SaveError::Invalid("worker counts"));

    let mut w = zoned_town();
    let b = w.residents.workers.iter().position(|&n| n > 0).unwrap();
    w.residents.jobs[b] = w.residents.workers[b] - 1;
    assert_eq!(refused(&w), SaveError::Invalid("workers within jobs"));

    let mut w = zoned_town();
    w.supply.commercial_jobs += 1;
    assert_eq!(refused(&w), SaveError::Invalid("job supply"));
}

#[test]
fn a_mismatched_pollution_grid_is_refused() {
    let mut w = zoned_town();
    w.pollution.cols += 1;
    assert_eq!(refused(&w), SaveError::Invalid("pollution grid"));
    let mut w = zoned_town();
    w.pollution.flow.push(f32::NAN);
    assert_eq!(refused(&w), SaveError::Invalid("traffic flow"));
}

/// All three systems have non-default saved state and derived caches.
fn combined_town() -> World {
    let mut w = zoned_town();
    assert!(w.apply(Command::PlacePlant {
        kind: crate::power::PlantKind::Coal,
        x: 510.0,
        y: 60.0,
    }));
    assert!(w.apply(Command::BuildLine {
        ax: 600.0,
        ay: 60.0,
        bx: 480.0,
        by: 60.0,
    }));
    for (kind, y) in [(WaterKind::Pump, 60.0), (WaterKind::Tower, 180.0)] {
        assert!(w.apply(Command::PlaceWater { kind, x: -20.0, y }));
    }
    w.cfg.ignore_demand = false;
    for _ in 0..1000 {
        w.tick();
    }
    assert!(w.power_stats().supply > 0);
    assert!(w.water_stats().stored > 0);
    assert!(w.money().upkeep > 0);
    assert_ne!(w.money().balance, crate::world::START_FUNDS);
    assert!(w.pollution.ground.iter().any(|&g| g > 0));
    w
}

#[test]
fn combined_save_restores_power_pollution_and_money_and_keeps_evolving() {
    let mut w = combined_town();
    let save = w.save().unwrap();
    assert_eq!(u32::from_le_bytes(le(&save, 8)), SAVE_VERSION);
    let mut loaded = World::load(&save).unwrap();
    assert_eq!(loaded.save().unwrap(), save);
    assert_eq!(loaded.state_hash(), w.state_hash());
    assert_eq!(loaded.money(), w.money());
    let (mut a, mut b) = (Vec::new(), Vec::new());
    w.write_power_buildings(&mut a);
    loaded.write_power_buildings(&mut b);
    assert_eq!(a, b, "power allocation is restored before ticking");
    assert_eq!(loaded.power_stats(), w.power_stats());
    assert_eq!(loaded.water_stats(), w.water_stats());
    let (mut a, mut b) = (Vec::new(), Vec::new());
    w.write_water_buildings(&mut a);
    loaded.write_water_buildings(&mut b);
    assert_eq!(a, b, "water allocation is restored before ticking");
    let (mut a, mut b) = (Vec::new(), Vec::new());
    w.pollution.write_snapshot(&mut a);
    loaded.pollution.write_snapshot(&mut b);
    assert_eq!(a, b);
    for _ in 0..1000 {
        w.tick();
        loaded.tick();
    }
    assert_eq!(loaded.money(), w.money());
    assert_eq!(loaded.state_hash(), w.state_hash());
}

#[test]
fn combined_save_validates_and_hashes_each_system() {
    let mut w = combined_town();
    let hash = w.state_hash();
    w.treasury.carry = crate::world::money::CARRY;
    assert_ne!(w.state_hash(), hash);
    assert_eq!(refused(&w), SaveError::Invalid("money carry"));

    let mut w = combined_town();
    let hash = w.state_hash();
    w.power.plant_fx[0] = 2.0;
    assert_ne!(w.state_hash(), hash);
    assert!(matches!(refused(&w), SaveError::Invalid(_)));

    let mut w = combined_town();
    let hash = w.state_hash();
    w.pollution.flow.push(f32::NAN);
    assert_ne!(w.state_hash(), hash);
    assert_eq!(refused(&w), SaveError::Invalid("traffic flow"));

    let mut w = combined_town();
    let hash = w.state_hash();
    w.water.level[1] = crate::water::TOWER_CAPACITY + 1;
    assert_ne!(w.state_hash(), hash);
    assert_eq!(refused(&w), SaveError::Invalid("tower levels"));

    let mut w = combined_town();
    let hash = w.state_hash();
    w.water.dry_since.push(0);
    w.water
        .dry_since
        .resize(w.buildings.active.len() + 1, u64::MAX);
    assert_ne!(w.state_hash(), hash);
    assert_eq!(refused(&w), SaveError::Invalid("dry buildings"));
}

/// Bytes at the end of a save for a city without buses, its empty lists and day 0, and with
/// nobody out by bike.
const NO_BUSES: usize = 15;
/// Bytes after those in a save for a flat map.
const NO_LAND: usize = 3;
/// Empty battery, via, line mode and five park lists at the end of a save.
const NO_STORES: usize = 8;

#[test]
fn dense_owners_migrate_to_smaller_saves_without_changing_the_world() {
    let mut w = zoned_town();
    for c in 0..w.citizens.active.len() as u32 {
        w.cancel_citizen_trip(c); // Nobody is out by bike.
    }
    w.citizens.bike_out.fill(false);
    w.name = "Old Town".to_owned();
    w.treasury.carry = 0; // Valid in both dollar-minutes (v12) and cents (v13+).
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
    let mut dense = signed(&dense[HEADER..dense.len() - 4 - NO_BUSES - NO_LAND - NO_STORES]);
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
    // An empty town ends with one byte for its empty name, three for its empty tracks, one
    // for no truck budgets, `NO_BUSES`, `NO_LAND` and `NO_STORES`: version 20 lacks the last,
    // version 19 the last two, version 17 the last three, version 16 the last four, versions 14
    // and 15 have only the name, versions 12 and 13 none of them.
    let save = w.save().unwrap();
    let save = &save[..save.len() - NO_STORES];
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

#[test]
fn agents_without_routes_are_refused() {
    let mut w = combined_town();
    w.agents.path.pop().expect("someone lives here");
    assert_eq!(refused(&w), SaveError::Invalid("agent fields"));
    let mut w = combined_town();
    w.agents.path_idx.pop();
    assert_eq!(refused(&w), SaveError::Invalid("agent fields"));
}

#[test]
fn land_that_does_not_cover_the_map_is_refused() {
    let mut w = World::river(Config::default(), 10, 10);
    assert!(World::load(&w.save().unwrap()).is_ok());
    w.land = World::river(Config::default(), 11, 10).land;
    assert_eq!(refused(&w), SaveError::Invalid("land size"));
}
