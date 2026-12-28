//! Full-state saves (ADR 0033): a loaded world matches the saved one and evolves identically.
mod rejects;

use sim::road::{Layout, RoadClass};
use sim::{Command, Config, World, Zone};

fn advance(w: &mut World, seconds: u32) {
    for _ in 0..seconds * 10 {
        w.tick();
    }
}

/// A town with traffic, walkers, a closing block and lots still queued to grow.
fn busy_town() -> World {
    let mut w = World::new(
        Config {
            seed: 7,
            ignore_demand: true,
            ..Config::default()
        },
        sim::road::RoadNetwork::generate_lattice(5, 3, 120.0),
        sim::rng::Rng::new(7),
    );
    for (x, zone) in [
        (50.0, Zone::ResidentialLow),
        (170.0, Zone::CommercialLow),
        (290.0, Zone::IndustrialLow),
        (410.0, Zone::ResidentialHigh),
    ] {
        assert!(w.apply(Command::FillBlock { x, y: 50.0, zone }));
    }
    assert!(w.apply(Command::SpawnAgents { count: 150 }));
    advance(&mut w, 200);
    // Repaint shops to housing: those buildings start closing.
    assert!(w.apply(Command::FillBlock {
        x: 170.0,
        y: 50.0,
        zone: Zone::ResidentialLow,
    }));
    // A fresh block whose lots are still waiting to grow.
    assert!(w.apply(Command::FillBlock {
        x: 50.0,
        y: 170.0,
        zone: Zone::CommercialHigh,
    }));
    for _ in 0..20 {
        w.tick();
    }
    w
}

/// Everything a player or the frontend can observe.
#[derive(Debug, PartialEq)]
struct View {
    hash: u64,
    tick: u64,
    stats: String,
    agents: Vec<u32>,
    roads: Vec<u32>,
    lots: Vec<u32>,
    signals: Vec<u32>,
    buildings: Vec<u32>,
    zones: Vec<u8>,
    citizens: Vec<Option<sim::world::CitizenInfo>>,
    places: Vec<Option<sim::world::BuildingInfo>>,
}

fn bits(v: &[f32]) -> Vec<u32> {
    v.iter().map(|f| f.to_bits()).collect()
}

fn view(w: &World) -> View {
    let mut buf = Vec::new();
    let mut take = |f: &dyn Fn(&mut Vec<f32>)| {
        f(&mut buf);
        bits(&buf)
    };
    View {
        hash: w.state_hash(),
        tick: w.tick_count(),
        stats: format!("{:?}", w.stats()),
        agents: take(&|o| w.write_agent_snapshot(o)),
        roads: take(&|o| w.write_road_segments(o)),
        lots: take(&|o| w.write_lot_outlines(o)),
        signals: take(&|o| w.write_signal_snapshot(o)),
        buildings: take(&|o| w.buildings.write_snapshot(&w.lots, o)),
        zones: w.zones.cells.clone(),
        citizens: (0..w.citizens.active.len() as u32)
            .map(|c| w.citizen_info(c))
            .collect(),
        places: (0..w.buildings.active.len() as u32)
            .map(|b| w.building_info(b))
            .collect(),
    }
}

fn edits() -> [Command; 3] {
    [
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
    ]
}

#[test]
fn saved_town_has_traffic_walkers_closures_and_queued_growth() {
    let w = busy_town();
    let s = w.stats();
    assert!(s.driving > 0, "{s:?}");
    assert!(s.population > 0);
    assert!(
        (0..w.buildings.active.len() as u32).any(|b| w.building_closing(b)),
        "a block is closing"
    );
    // Walks start over the next minutes; make sure the scenario exercises them.
    let mut later = World::load(&w.save().unwrap()).unwrap();
    let mut walked = false;
    let built = later.buildings.active_buildings().count();
    for _ in 0..1200 {
        later.tick();
        walked |= later.stats().walking > 0;
    }
    assert!(walked, "someone walks");
    assert!(
        later.buildings.active_buildings().count() > built,
        "queued lots grow"
    );
}

#[test]
fn load_restores_every_observable_and_the_same_bytes() {
    let w = busy_town();
    let before = view(&w);
    let bytes = w.save().unwrap();
    assert_eq!(view(&w), before, "saving changes nothing");
    assert_eq!(w.save().unwrap(), bytes, "saving is repeatable");
    let loaded = World::load(&bytes).unwrap();
    assert_eq!(view(&loaded), before);
    assert_eq!(loaded.save().unwrap(), bytes);
}

#[test]
fn loaded_town_evolves_identically_under_ticks_and_edits() {
    let mut a = busy_town();
    let mut b = World::load(&a.save().unwrap()).unwrap();
    let slots = a.buildings.active.len();
    let (mut walked, mut closed) = (false, false);
    let mut both_tick = |a: &mut World, b: &mut World, ticks: u32| {
        for _ in 0..ticks {
            a.tick();
            b.tick();
            walked |= a.stats().walking > 0;
            closed |= (0..a.buildings.active.len())
                .any(|i| !a.buildings.active[i] && a.buildings.zone[i] == Zone::CommercialLow);
        }
    };
    for (step, cmd) in edits().into_iter().enumerate() {
        both_tick(&mut a, &mut b, 300);
        assert_eq!(view(&a), view(&b), "before edit {step}");
        assert!(a.apply(cmd.clone()), "edit {step} changes the town");
        assert!(b.apply(cmd));
        assert_eq!(view(&a), view(&b), "after edit {step}");
    }
    both_tick(&mut a, &mut b, 3000);
    assert!(walked && closed, "walks and closures ran");
    assert!(a.buildings.active.len() > slots, "queued lots grew");
    assert_eq!(view(&a), view(&b));
    assert_eq!(a.save().unwrap(), b.save().unwrap());
}

#[test]
fn a_reloaded_save_of_a_loaded_world_still_matches() {
    let mut a = busy_town();
    let mut b = World::load(&a.save().unwrap()).unwrap();
    for _ in 0..500 {
        a.tick();
        b.tick();
    }
    let mut c = World::load(&b.save().unwrap()).unwrap();
    for _ in 0..500 {
        a.tick();
        c.tick();
    }
    assert_eq!(view(&a), view(&c));
}

#[test]
fn fresh_and_generated_worlds_round_trip() {
    for w in [
        World::generate(Config::default(), 0, 0),
        World::generate(Config::default(), 6, 6),
    ] {
        let mut loaded = World::load(&w.save().unwrap()).unwrap();
        assert_eq!(view(&loaded), view(&w));
        let mut w = w;
        for _ in 0..50 {
            w.tick();
            loaded.tick();
        }
        assert_eq!(view(&loaded), view(&w));
    }
}

/// A town saved by the game itself before bikes. Saves made in a test always have today's
/// layout, so only a real file shows that an unversioned change locks people out of their city.
#[test]
fn a_city_saved_by_an_older_build_still_opens() {
    let mut w = World::load(include_bytes!("v18.city")).unwrap();
    let s = w.stats();
    assert_eq!((s.population, s.trips_completed, s.driving), (52, 86, 2));
    advance(&mut w, 3_000);
    assert!(w.stats().trips_completed > 86);
}

/// A town saved by the game itself just before batteries (ADR 0073), with a coal plant, a solar
/// farm and 15 turbines: it opens with every plant and stays lit.
#[test]
fn a_city_saved_before_batteries_keeps_its_power() {
    let mut w = World::load(include_bytes!("v19-plants.city")).unwrap();
    let s = w.stats();
    assert_eq!((s.population, s.trips_completed), (1342, 2261));
    assert_eq!((s.power.demand, s.power.unpowered), (1609, 0));
    assert_eq!(w.power.active_plants().count(), 17);
    for _ in 0..24 {
        advance(&mut w, 200);
        assert_eq!(w.stats().power.unpowered, 0);
    }
}

/// The same from the build before the land (ADR 0074): it opens as a flat map and plays on.
#[test]
fn a_city_saved_before_the_land_is_flat() {
    let mut w = World::load(include_bytes!("v19.city")).unwrap();
    assert!(w.land.is_flat());
    let s = w.stats();
    assert_eq!((s.population, s.trips_completed, s.cycling), (41, 6, 2));
    assert_eq!(w.state_hash(), 0x34c3_84be_41cb_04e7);
    advance(&mut w, 3_000);
    assert!(w.stats().trips_completed > 6);
}

/// A town on both banks of a river, with a bridge and a power line over it, from the build
/// before batteries were saved and lines cost money (ADR 0073). The lines stay, are not charged
/// for, and give nothing back when undone; they cost their upkeep from now on.
#[test]
fn a_river_city_saved_when_lines_were_free_keeps_them() {
    let mut w = World::load(include_bytes!("v20.city")).unwrap();
    assert_eq!(w.state_hash(), 0xcf69_9c84_07bc_5e84);
    assert!(!w.land.is_flat());
    let mut bridges = Vec::new();
    w.write_bridges(&mut bridges);
    assert_eq!(bridges.len(), sim::world::BRIDGE_STRIDE);
    assert_eq!(w.power.active_lines().count(), 2);
    let s = w.stats();
    assert_eq!((s.population, s.power.unpowered), (34, 0));
    // 135 for the turbine and coal plant when it was saved, now 5 more for a dearer turbine and
    // 24 for 591 m of line.
    assert_eq!((s.money.balance, s.money.utilities), (99_858_729, 164));
    assert!(w.apply(Command::Undo));
    assert_eq!(w.power.active_lines().count(), 1);
    assert_eq!(w.money().balance, 99_858_729);
    assert!(w.apply(Command::Redo));
    advance(&mut w, 3_000);
    assert_eq!(w.stats().power.unpowered, 0);
}

/// Stores were towers until offices got a zone of their own (ADR 0075). The file is from the
/// build before that: its towers stay stores with every job, and nobody is dismissed.
#[test]
fn store_towers_of_an_older_build_stay_open() {
    let mut w = World::load(include_bytes!("v19-store-towers.city")).unwrap();
    let towers = |w: &World| -> Vec<(u32, u32, u32)> {
        (w.buildings.active_buildings())
            .filter(|&b| w.buildings.zone[b as usize] == Zone::CommercialHigh)
            .map(|b| (b, w.building_info(b).unwrap()))
            .inspect(|&(b, _)| assert!(!w.building_closing(b)))
            .map(|(b, i)| (b, i.jobs, i.workers))
            .collect()
    };
    let before = towers(&w);
    assert!(before.iter().map(|t| t.1).sum::<u32>() > 1_500);
    let staff: u32 = before.iter().map(|t| t.2).sum();
    assert_eq!(staff, 5, "everyone with a job works in one");
    // A zoning edit elsewhere checks every building against its lot.
    assert!(w.apply(Command::PaintZone {
        ax: 0.0,
        ay: 0.0,
        bx: 8.0,
        by: 8.0,
        zone: Zone::None
    }));
    let after = towers(&w);
    assert_eq!(after, before);
    advance(&mut w, 600);
    assert!(towers(&w).iter().map(|t| t.2).sum::<u32>() >= staff);
}

/// Version 21 contains stops, running buses and undo history, but no pass-through points.
#[test]
fn an_out_and_back_line_can_be_extended_after_migration() {
    let mut w = World::load(include_bytes!("v21.city")).unwrap();
    let info = w.line_info(0).unwrap();
    assert!(info.runs);
    assert_eq!(info.stops, 4);
    let mut points = Vec::new();
    w.write_bus_vias(&mut points);
    assert!(points.is_empty());
    assert!(w.apply(Command::Undo));
    assert_eq!(w.line_info(0).unwrap().stops, 3);
    assert!(w.apply(Command::PlaceVia {
        line: 0,
        x: 540.,
        y: 240.
    }));
    let mut loaded = World::load(&w.save().unwrap()).unwrap();
    loaded.write_bus_vias(&mut points);
    assert_eq!(points, [0., 540., 240.]);
    advance(&mut w, 500);
    advance(&mut loaded, 500);
    assert_eq!(w.state_hash(), loaded.state_hash());
}

/// Version 23 is from before road designs; its busy town goes on, and can have some.
#[test]
fn a_town_from_before_road_designs_can_make_one() {
    let mut w = World::load(include_bytes!("v23.city")).unwrap();
    assert_eq!(w.designs().count(), 0);
    assert!(w.stats().population > 0);
    let layout = Layout::of_preset(RoadClass::Main).unwrap();
    assert!(w.apply(Command::DefineRoad { layout }));
    advance(&mut w, 100);
    let loaded = World::load(&w.save().unwrap()).unwrap();
    assert_eq!(loaded.designs().count(), 1);
    assert_eq!(loaded.state_hash(), w.state_hash());
}

#[test]
fn busy_town_before_public_spaces() {
    let mut w = World::load(include_bytes!("v22.city")).unwrap();
    assert_eq!(w.parks.ids().count(), 0);
    assert!(w.stats().population > 0);
    w.tick();
}

/// Version 24 was saved on main before homes had a condition. Its residents and places
/// survive, with no instantaneous upgrading even on high-value land.
#[test]
fn existing_homes_start_ordinary() {
    let w = World::load(include_bytes!("v24.city")).unwrap();
    let mut homes = 0;
    for id in w.buildings.active_buildings() {
        let b = w.building_info(id).unwrap();
        if b.zone.is_home() {
            homes += 1;
            assert_eq!(b.condition, Some(sim::building::Condition::Ordinary));
        } else {
            assert_eq!(b.condition, None);
        }
    }
    assert!(homes > 10);
    assert_eq!(
        World::load(&w.save().unwrap()).unwrap().state_hash(),
        w.state_hash()
    );
}

/// Written by ad06db4 on main, before push-button crosswalks (ADR 0088).
#[test]
fn homes_with_condition_before_crosswalks() {
    let mut w = World::load(include_bytes!("v25.city")).unwrap();
    assert_eq!(w.state_hash(), 13_563_184_514_398_705_033);
    assert!(w.crosswalk_snapshot().is_empty());
    w.tick();
    assert_eq!(
        World::load(&w.save().unwrap()).unwrap().state_hash(),
        w.state_hash()
    );
}

/// Written by 8843ba1 on main, before sidewalks in road designs (ADR 0089): a design with a bike
/// lane at the kerb, a button crosswalk, and cars and people out.
#[test]
fn road_designs_before_sidewalks() {
    let mut w = World::load(include_bytes!("v27.city")).unwrap();
    assert_eq!(w.state_hash(), 11_163_232_876_948_475_137);
    assert_eq!((w.designs().count(), w.crosswalk_snapshot().len()), (1, 6));
    let strips = [[6, 0, 20], [0, 1, 28], [2, 0, 14], [0, 0, 28], [6, 0, 30]];
    let layout = Layout::from_flat(false, strips.as_flattened()).unwrap();
    assert!(w.apply(Command::DefineRoad { layout }));
    advance(&mut w, 100);
    let mut loaded = World::load(&w.save().unwrap()).unwrap();
    assert_eq!(loaded.designs().count(), 2);
    advance(&mut w, 100);
    advance(&mut loaded, 100);
    assert_eq!(loaded.state_hash(), w.state_hash());
}

/// Written by 2de7664 on main, before roads with more than two lanes each way (ADR 0091): main
/// roads and a design with cars on both of their tracks, some in the middle of a junction.
#[test]
fn two_lanes_each_way_before_avenues() {
    let mut w = World::load(include_bytes!("v28.city")).unwrap();
    assert_eq!(w.state_hash(), 14_942_642_097_113_091_598);
    // Evolves deterministically and round-trips after advancing.
    advance(&mut w, 60);
    let copy = World::load(&w.save().unwrap()).unwrap();
    assert_eq!(copy.state_hash(), w.state_hash());
}

/// Written by f2a597f on side-lanes, before stops inside roads and crossings in stages (ADR 0094): a
/// boulevard with cars in its side lanes, a crosswalk, a bus line and people about.
#[test]
fn a_boulevard_before_crossings_had_stages() {
    let mut w = World::load(include_bytes!("v29.city")).unwrap();
    // Its crosswalk is cut at the median, and has a light for either side, which the hash counts.
    assert_eq!(w.state_hash(), 58_060_010_092_546_567);
    assert_eq!(w.crosswalk_snapshot().len(), 2 * 6);
    let walks = w.stats().walks_completed;
    advance(&mut w, 100);
    let mut loaded = World::load(&w.save().unwrap()).unwrap();
    assert_eq!(loaded.state_hash(), w.state_hash());
    advance(&mut w, 200);
    advance(&mut loaded, 200);
    assert_eq!(loaded.state_hash(), w.state_hash());
    assert!(w.stats().walks_completed > walks && w.stats().despawned_stuck == 0);
}

/// Written by 5bbd843 on main, before turn lanes (ADR 0095): a busway whose medians would have room
/// for them. They stay as they were built.
#[test]
fn a_busway_before_turn_lanes() {
    let mut w = World::load(include_bytes!("v30.city")).unwrap();
    assert_eq!(w.state_hash(), 13_267_933_788_544_848_392);
    let lanes = 0..w.roads.lane_count() as u32;
    assert!(lanes.into_iter().all(|l| w.roads.bays(l) == [None; 2]));
    // Advances deterministically after load and survives another round trip.
    advance(&mut w, 20);
    assert_eq!(w.state_hash(), 10_758_743_740_128_451_841);
    let copy = World::load(&w.save().unwrap()).unwrap();
    assert_eq!(copy.state_hash(), w.state_hash());
}

/// Written by 49c8e7d on main, before parking and parking requirements (ADR 0097).
#[test]
fn town_before_parking() {
    let mut w = World::load(include_bytes!("v31.city")).unwrap();
    advance(&mut w, 20);
    let copy = World::load(&w.save().unwrap()).unwrap();
    assert_eq!(copy.state_hash(), w.state_hash());
}

/// Written by 749ab05 on main, before the council (ADR 0098): three bus stops, fees and requirements
/// of its own. Buses stay free there, and nothing has been decided yet.
#[test]
fn town_before_the_council() {
    use sim::world::{Fare, Policy};
    let mut w = World::load(include_bytes!("v32.city")).unwrap();
    assert_eq!(w.stats().population, 1537);
    assert_eq!((w.fare(), w.decisions_left()), (Fare::Free, 2));
    assert_eq!(
        w.policy(Policy::ParkingFees).level,
        None,
        "a mix of its own"
    );
    assert!(w.apply(Command::Enact {
        policy: Policy::BusFares,
        level: 1
    }));
    advance(&mut w, 20);
    let copy = World::load(&w.save().unwrap()).unwrap();
    assert_eq!(copy.fare(), Fare::Standard);
    assert_eq!(copy.state_hash(), w.state_hash());
}
