//! Dynamic maps, cliffs, lakes and biomes (ADR 0102).

use sim::clock::Season;
use sim::land::{Climate, MapKind, MapSettings, Refusal};
use sim::road::RoadClass;
use sim::{Command, CommandLog, Config, World, Zone};

#[test]
fn custom_maps_are_deterministic_and_save_climate() {
    let settings = MapSettings {
        water: 30,
        shoreline: 0,
        lakes: 65,
        relief: 75,
        cliffs: 80,
        forest: 80,
        warmth: 18,
        lushness: 70,
    };
    let cfg = Config {
        seed: 42,
        ..Config::default()
    };
    let a = World::on_custom(settings, cfg.clone(), 60, 60);
    let b = World::on_custom(settings, cfg, 60, 60);
    assert_eq!(a.state_hash(), b.state_hash());
    assert_eq!(
        a.land.climate(),
        Climate {
            warmth: 18,
            lushness: 70,
            forest: 80
        }
    );
    let saved = a.save().unwrap();
    let loaded = World::load(&saved).unwrap();
    assert_eq!(loaded.state_hash(), a.state_hash());
    assert_eq!(loaded.land.climate(), a.land.climate());
}

#[test]
fn cliffs_block_roads_and_zoning_while_classic_hills_stay_buildable() {
    let cfg = Config {
        seed: 7,
        ..Config::default()
    };
    // Classic Hills maps have no unbuildable cliffs.
    let hills = World::on_map(MapKind::Hills, cfg.clone(), 60, 60);
    let b = hills.bounds();
    let mut classic_cliffs = 0;
    for y in (-2000..=2000).step_by(64) {
        for x in (-2000..=2000).step_by(64) {
            if hills.land.on_cliff((x as f32, y as f32)) {
                classic_cliffs += 1;
            }
        }
    }
    assert_eq!(classic_cliffs, 0, "classic Hills must remain buildable");

    // High relief + high cliffs produce unbuildable cliff faces, while the centre stays flat.
    let craggy = World::on_custom(
        MapSettings {
            water: 20,
            shoreline: 0,
            lakes: 0,
            relief: 90,
            cliffs: 95,
            forest: 30,
            warmth: 50,
            lushness: 50,
        },
        cfg,
        60,
        60,
    );
    assert!(!craggy.land.on_cliff((0.0, 0.0)));
    assert!(!craggy.land.in_river((0.0, 0.0)));

    let mut cliff_pt = None;
    for y in ((b[1] as i32 + 200)..(b[3] as i32 - 200)).step_by(32) {
        for x in ((b[0] as i32 + 200)..(b[2] as i32 - 200)).step_by(32) {
            let p = (x as f32, y as f32);
            // All of what is painted below, whichever cells that is.
            let steep = |x: f32, y: f32| craggy.land.on_cliff((p.0 + x, p.1 + y));
            if (-2..=2).all(|i| (-2..=2).all(|j| steep(i as f32 * 8.0, j as f32 * 8.0))) {
                cliff_pt = Some(p);
                break;
            }
        }
        if cliff_pt.is_some() {
            break;
        }
    }
    let p = cliff_pt.expect("high-cliff map should contain cliff faces");

    // Road draft starting on or crossing a cliff is refused with Refusal::Cliff.
    let mut out = Vec::new();
    craggy.write_draft_bridges(&[p.0, p.1, 0.0], RoadClass::Street, &mut out);
    assert_eq!(out[0], f32::from(Refusal::Cliff as u8));

    // Zoning cannot paint a cliff cell.
    let mut w = craggy;
    w.apply(Command::PaintZone {
        ax: p.0 - 4.0,
        ay: p.1 - 4.0,
        bx: p.0 + 4.0,
        by: p.1 + 4.0,
        zone: Zone::ResidentialLow,
    });
    assert!(w.zones.cells.iter().all(|&z| z == Zone::None as u8));
}

#[test]
fn lakes_create_inland_freshwater_basins() {
    let w = World::on_custom(
        MapSettings {
            water: 0,
            shoreline: 0,
            lakes: 85,
            relief: 0,
            cliffs: 0,
            forest: 50,
            warmth: 50,
            lushness: 60,
        },
        Config {
            seed: 12,
            ..Config::default()
        },
        60,
        60,
    );
    let mut rings = Vec::new();
    w.land.write_river(&mut rings);
    assert!(!rings.is_empty(), "lakes slider should carve inland lakes");
    assert!(!w.land.in_river((0.0, 0.0)), "starting site stays dry");
}

#[test]
fn climate_scales_warm_days_and_inland_groundwater() {
    let cold = Climate {
        warmth: 5,
        lushness: 60,
        forest: 50,
    };
    let hot = Climate {
        warmth: 95,
        lushness: 5,
        forest: 5,
    };
    let cold_warm_days = (0..200).filter(|&d| cold.warm_day(1, d)).count();
    let hot_warm_days = (0..200).filter(|&d| hot.warm_day(1, d)).count();
    assert!(hot_warm_days > cold_warm_days + 80);
    let in_season = |climate: Climate, season| {
        let mut days = (1..=800).filter(|&d| Season::of(d) == season);
        days.by_ref().filter(|&d| climate.warm_day(1, d)).count()
    };
    use Season::{Autumn, Spring, Summer, Winter};
    for climate in [cold, Climate::TEMPERATE, hot] {
        let [spring, summer, autumn, winter] =
            [Spring, Summer, Autumn, Winter].map(|s| in_season(climate, s));
        assert!(summer > spring && spring >= autumn && autumn >= winter);
    }
    // Of 200 days each.
    assert!(in_season(Climate::TEMPERATE, Summer) > 175);
    assert_eq!(in_season(Climate::TEMPERATE, Winter), 0);
    assert!(hot.groundwater_scale() < 0.6);
    assert_eq!(Climate::TEMPERATE.groundwater_scale(), 1.0);
}

#[test]
fn custom_map_command_log_round_trips() {
    let settings = MapSettings {
        water: 40,
        shoreline: 30,
        lakes: 50,
        relief: 60,
        cliffs: 45,
        forest: 70,
        warmth: 85,
        lushness: 15,
    };
    let log = CommandLog::on_custom(settings, 99, 20, 20);
    let text = log.to_string();
    assert!(
        text.contains("\ncustom 20 20 40 30 50 60 45 70 85 15\n"),
        "{text}"
    );
    let parsed = CommandLog::parse(&text).unwrap();
    assert_eq!(parsed, log);
    assert_eq!(parsed.replay().state_hash(), log.replay().state_hash());
}
