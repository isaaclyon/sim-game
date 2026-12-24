//! Replay regression tests (ADR 0034): each `*.cmdlog` in `tests/replays` is a saved session.
//! Replaying it must reach its `expect` line, and a save and load halfway through must not
//! change where it ends.
//!
//! After an intended gameplay change, review the differences and then refresh the expectations:
//! `BLESS_REPLAYS=1 cargo test -p sim --test replay`.

mod coverage;

use std::fs;
use std::path::PathBuf;

use sim::CommandLog;
use sim::World;
use sim::Zone;
use sim::power::PlantKind;
use sim::replay::Outcome;

fn logs() -> Vec<PathBuf> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/replays");
    let mut paths: Vec<_> = fs::read_dir(&dir)
        .expect("tests/replays exists")
        .map(|e| e.expect("readable entry").path())
        .filter(|p| p.extension().is_some_and(|e| e == "cmdlog"))
        .collect();
    paths.sort();
    assert!(!paths.is_empty(), "no command logs in {}", dir.display());
    paths
}

#[test]
fn saved_sessions_replay_to_their_expected_cities() {
    let bless = std::env::var_os("BLESS_REPLAYS").is_some();
    let mut failures = Vec::new();
    for path in logs() {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let text = fs::read_to_string(&path).expect("readable log");
        let mut log = CommandLog::parse(&text).unwrap_or_else(|e| panic!("{name}: {e}"));
        let reached = Outcome::of(&log.replay());

        let mut world = log.world();
        let next = log.advance(&mut world, 0, log.end / 2);
        let mut loaded = World::load(&world.save().expect("saves")).expect("loads");
        log.advance(&mut loaded, next, log.end);
        assert_eq!(
            Outcome::of(&loaded),
            reached,
            "{name}: a save and load at tick {} changed the replay",
            log.end / 2
        );

        if name == "scripted-fire.cmdlog" {
            let s = loaded.fire_stats();
            assert!(s.saved >= 1 && s.destroyed >= 1, "{name}: {s:?}");
            assert!(!s.enabled, "{name}: the log turns fires off");
        }

        if name == "scripted-busway.cmdlog" {
            // Four stops on platforms and two at the kerb, each on its own line (ADR 0094).
            let stops = [0, 1].map(|line| loaded.line_info(line).map(|l| (l.stops, l.runs)));
            assert_eq!(stops, [Some((4, true)), Some((2, true))], "{name}");
        }

        if name == "scripted-turn-lanes.cmdlog" {
            // On the left of cars, on their right, and on arms too short for any (ADR 0095).
            let net = &loaded.roads;
            let lanes = (0..net.lane_count() as u32).filter(|&l| net.is_road_active(l / 2));
            let mut found = [0; 3];
            for bays in lanes.map(|l| net.bays(l)) {
                match bays {
                    [Some(_), _] => found[0] += 1,
                    [None, Some(_)] => found[1] += 1,
                    [None, None] => found[2] += 1,
                }
            }
            println!("{name}: {found:?}");
            assert!(found.iter().all(|&n| n > 0), "{name}: {found:?}");
        }

        if name == "scripted-solar-unzone-fires.cmdlog" {
            let p = &loaded.power;
            let solar = p.active_plants().map(|i| p.plant_kind[i as usize]);
            assert_eq!(solar.collect::<Vec<_>>(), [PlantKind::Solar], "{name}");
            assert_eq!(loaded.zones.zone_at(30.0, 30.0), Some(Zone::None), "{name}");
            assert!(
                loaded.fire_stats().enabled,
                "{name}: the log turns fires back on"
            );
        }

        if name == "scripted-schools.cmdlog" {
            // One primary and one high school stand, the high school after a bulldoze and
            // an undo; the second primary was undone. Children hold seats (ADR 0055).
            use sim::world::SchoolKind;
            let (p, h) = (
                loaded.school_stats(SchoolKind::Primary),
                loaded.school_stats(SchoolKind::High),
            );
            assert_eq!((p.schools, h.schools), (1, 1), "{name}");
            assert!(p.pupils > 0 && h.pupils > 0, "{name}: {p:?} {h:?}");
        }

        if name == "scripted-undo-redo.cmdlog" {
            // Every undo and redo in the log succeeded, also after the halfway load.
            assert_eq!(loaded.history().len(), (8, 1), "{name}");
        }

        if name == "scripted-empty-map-money.cmdlog" {
            // A village refuses apartments and main roads (ADR 0059).
            assert_eq!(loaded.era(), sim::Era::Village, "{name}");
            assert!(
                loaded
                    .zones
                    .cells
                    .iter()
                    .all(|&c| c != Zone::ResidentialHigh as u8),
                "{name}"
            );
        }

        if bless {
            if log.expect != Some(reached) {
                log.expect = Some(reached);
                let comments: String = text
                    .lines()
                    .take_while(|l| l.starts_with('#'))
                    .map(|l| format!("{l}\n"))
                    .collect();
                fs::write(&path, format!("{comments}{log}")).expect("writable log");
            }
        } else if log.expect != Some(reached) {
            failures.push(format!(
                "{name}: expected {:?}, reached {reached:?}",
                log.expect
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "replays changed; if intended, rerun with BLESS_REPLAYS=1:\n{}",
        failures.join("\n")
    );
}
