//! Buildings take time to build (ADR 0117).
use sim::road::RoadClass;
use sim::world::BuildingInfo;
use sim::{Command, Config, World, Zone};

fn cfg() -> Config {
    Config {
        seed: 5,
        ..Config::default()
    }
}

/// A block in an empty village, zoned for `zone`.
fn village(mut w: World, zone: Zone) -> World {
    w.apply(Command::UnlockAll);
    w.apply(Command::SetFires { on: false });
    for (ax, ay, bx, by) in [
        (1000.0, 1000.0, 1120.0, 1000.0),
        (1120.0, 1000.0, 1120.0, 1120.0),
        (1120.0, 1120.0, 1000.0, 1120.0),
        (1000.0, 1120.0, 1000.0, 1000.0),
    ] {
        let class = RoadClass::Street;
        assert!(w.apply(Command::BuildRoad {
            ax,
            ay,
            bx,
            by,
            class
        }));
    }
    let (x, y) = (1060.0, 1060.0);
    assert!(w.apply(Command::FillBlock { x, y, zone }));
    w
}

fn building() -> World {
    village(
        World::empty(cfg(), 30, 30).with_construction(),
        Zone::ResidentialLow,
    )
}

fn run_until(w: &mut World, seconds: u32, done: impl Fn(&World) -> bool) {
    for _ in 0..seconds * 10 {
        if done(w) {
            return;
        }
        w.tick();
    }
    panic!("not within {seconds} s");
}

fn infos(w: &World) -> Vec<BuildingInfo> {
    (w.buildings.active_buildings())
        .filter_map(|b| w.building_info(b))
        .collect()
}

#[test]
fn nobody_lives_in_a_house_until_it_is_finished() {
    let mut w = building();
    run_until(&mut w, 200, |w| !infos(w).is_empty());
    let first = infos(&w)[0];
    let works = w.works(first.building).unwrap();
    assert!(works.until > w.tick_count());
    while w.tick_count() < works.until {
        let b = w.building_info(first.building).unwrap();
        assert_eq!(b.occupied, 0);
        assert!(!w.building_accepts_assignments(first.building));
        w.tick();
    }
    w.tick();
    assert!(w.works(first.building).is_none());
    run_until(&mut w, 300, |w| {
        w.building_info(first.building).unwrap().occupied > 0
    });
}

#[test]
fn a_town_does_not_start_more_homes_because_the_first_are_not_ready() {
    let mut slow = building();
    let at_once = World::empty(cfg(), 30, 30);
    let mut at_once = village(at_once, Zone::ResidentialLow);
    for _ in 0..600 {
        slow.tick();
        at_once.tick();
    }
    let (sites, stand) = (infos(&slow).len(), infos(&at_once).len());
    assert!(
        sites > 0 && sites <= stand,
        "{sites} sites, {stand} at once"
    );
}

#[test]
fn a_site_keeps_its_progress_in_a_save() {
    let mut w = building();
    run_until(&mut w, 200, |w| infos(w).iter().any(|b| b.works.is_some()));
    let mut copy = World::load(&w.save().unwrap()).unwrap();
    for _ in 0..2_000 {
        assert_eq!(infos(&copy), infos(&w));
        w.tick();
        copy.tick();
    }
    assert!(w.stats().population > 0);
    assert_eq!(copy.state_hash(), w.state_hash());
}

#[test]
fn a_site_can_be_cleared() {
    let mut w = building();
    run_until(&mut w, 200, |w| !infos(w).is_empty());
    let (x, y) = (1060.0, 1060.0);
    let zone = Zone::None;
    w.apply(Command::FillBlock { x, y, zone });
    for _ in 0..1_000 {
        w.tick();
    }
    let mut sites = Vec::new();
    w.write_sites(&mut sites);
    assert!(infos(&w).is_empty() && sites.is_empty());
    assert_eq!(w.stats().population, 0);
}
