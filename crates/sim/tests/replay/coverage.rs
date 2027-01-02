//! Every command kind, and every plant, water piece, school, zone, road class and fires setting a
//! command can carry, appears in at least one saved session. A new command variant fails to
//! compile here until it gets a name in `KINDS`, and then fails the test until a log uses it.

use std::collections::BTreeSet;

use sim::Command;
use sim::CommandLog;
use sim::Pick;
use sim::Zone;
use sim::land::MapKind;
use sim::power::PlantKind;
use sim::replay::Start;
use sim::road::RoadClass;
use sim::water::WaterKind;
use sim::world::{Connections, SchoolKind};

const KINDS: [&str; 39] = [
    "spawn",
    "road",
    "curve",
    "roadgrid",
    "class",
    "delete",
    "plant",
    "water",
    "line",
    "station",
    "fires",
    "paint",
    "undo",
    "redo",
    "fill",
    "school",
    "unlock",
    "budget",
    "stop",
    "via",
    "stop loop",
    "design",
    "park",
    "zone",
    "crosswalk",
    "refit",
    "garage",
    "parking",
    "enact",
    "enact-in",
    "district",
    "quarter",
    "farm",
    "not-now",
    "grow",
    "answer",
    "railstation",
    "let-grow",
    "reserve",
];

/// The command's word in `KINDS`, then the option it carries, if any.
fn words(c: &Command) -> (usize, Option<String>) {
    let option = |o: &dyn std::fmt::Debug| Some(format!("{o:?}"));
    match c {
        Command::PlaceCrosswalk { .. } => (24, None),
        Command::NotNow { .. } => (33, None),
        Command::GrowArea { .. } => (34, None),
        Command::LetGrow { steady, .. } => (37, Some(format!("steady {steady}"))),
        Command::KeepReserve { .. } => (38, None),
        Command::AnswerArea { answer, .. } => (35, option(answer)),
        Command::PlaceRailStation { .. } => (36, None),
        Command::PlacePark { kind, .. } => (22, option(kind)),
        Command::PlaceGarage { kind, .. } => (26, option(kind)),
        Command::SetParkingPolicy(_) => (27, None),
        Command::SpawnAgents { .. } => (0, None),
        Command::BuildRoad { class, .. } => (1, option(class)),
        Command::BuildCurve { class, .. } => (2, option(class)),
        Command::BuildGrid { bend: true, .. } => (3, Some("bent grid".into())),
        Command::BuildGrid { class, .. } => (3, option(class)),
        Command::SetRoadClass { class, .. } => (4, option(class)),
        Command::DeleteRoad { .. } => (5, None),
        Command::PlacePlant { kind, .. } => (6, option(kind)),
        Command::PlaceWater { kind, .. } => (7, option(kind)),
        Command::BuildLine { .. } => (8, None),
        Command::PlaceStation { .. } => (9, None),
        Command::SetFires { on } => (10, Some(format!("fires {on}"))),
        Command::PaintZone { zone, .. } => (11, option(zone)),
        Command::Undo => (12, None),
        Command::Redo => (13, None),
        Command::FillBlock { zone, .. } => (14, option(zone)),
        Command::PlaceSchool { kind, .. } => (15, option(kind)),
        Command::UnlockAll => (16, None),
        Command::SetUnits { .. } => (17, None),
        Command::PlaceStop { .. } => (18, None),
        Command::PlaceVia { .. } => (19, None),
        Command::StartLoop { .. } => (20, None),
        Command::RefitRoads { .. } => (25, None),
        Command::EnactIn { policy, .. } => (29, Some(format!("enact in a district {policy:?}"))),
        Command::Farm { .. } => (32, None),
        Command::DrawDistrict { erase, .. } => (30, Some(format!("district erase {erase}"))),
        Command::LayOut { kind, .. } => (31, option(kind)),
        Command::Enact { policy, .. } => (28, Some(format!("enact {policy:?}"))),
        Command::DefineRoad { layout } => (21, option(&layout.main)),
        Command::ZoneSweep { pick, .. } => (23, Some(format!("pick {pick:?}"))),
    }
}

/// Every option a command can carry, read from each enum's own numbering.
fn every_option() -> BTreeSet<String> {
    let all = |f: &dyn Fn(u8) -> Option<String>| (0..=u8::MAX).filter_map(f).collect::<Vec<_>>();
    let mut out: BTreeSet<String> = [
        "fires true",
        "fires false",
        "bent grid",
        "steady true",
        "steady false",
    ]
    .map(String::from)
    .into();
    out.extend(all(&|v| PlantKind::from_u8(v).map(|k| format!("{k:?}"))));
    out.extend(all(&|v| WaterKind::from_u8(v).map(|k| format!("{k:?}"))));
    out.extend(all(&|v| {
        sim::world::ParkKind::from_u8(v).map(|k| format!("{k:?}"))
    }));
    out.extend(all(&|v| {
        sim::world::GarageKind::from_u8(v).map(|k| format!("{k:?}"))
    }));
    out.extend(all(&|v| SchoolKind::from_u8(v).map(|k| format!("{k:?}"))));
    out.extend(all(&|v| {
        sim::world::Policy::from_u8(v).map(|k| format!("enact {k:?}"))
    }));
    out.extend(all(&|v| {
        sim::quarter::QuarterKind::from_u8(v).map(|k| format!("{k:?}"))
    }));
    out.extend(all(&|v| {
        sim::world::Answer::from_u8(v).map(|k| format!("{k:?}"))
    }));
    out.extend(all(&|v| Zone::from_u8(v).map(|k| format!("{k:?}"))));
    out.extend(all(&|v| Pick::from_u8(v).map(|k| format!("pick {k:?}"))));
    out.extend(all(&|v| RoadClass::from_u8(v).map(|k| format!("{k:?}"))));
    // The sim's own name for a one-way street turned round; no command asks for it.
    out.remove("OneWayBack");
    // The road from outside, which comes with the map (ADR 0104).
    out.remove("Outside");
    out
}

#[test]
fn saved_sessions_cover_every_command_and_option() {
    let mut kinds = BTreeSet::new();
    let mut options = BTreeSet::new();
    for path in super::logs() {
        let text = std::fs::read_to_string(&path).expect("readable log");
        let log = CommandLog::parse(&text).expect("valid log");
        for (_, c) in &log.commands {
            let (kind, option) = words(c);
            kinds.insert(KINDS[kind]);
            options.extend(option);
        }
    }
    let missing: Vec<_> = KINDS.iter().filter(|k| !kinds.contains(*k)).collect();
    assert!(missing.is_empty(), "no saved session uses {missing:?}");
    let missing: Vec<_> = every_option().difference(&options).cloned().collect();
    assert!(missing.is_empty(), "no saved session uses {missing:?}");
}

#[test]
fn saved_sessions_cover_every_kind_of_map() {
    let starts: Vec<Start> = super::logs()
        .iter()
        .map(|p| std::fs::read_to_string(p).expect("readable log"))
        .map(|text| CommandLog::parse(&text).expect("valid log").start)
        .collect();
    let every = MapKind::ALL.map(Start::Map);
    for start in every.iter().chain(&[Start::Grid]) {
        assert!(starts.contains(start), "no session on {start:?}");
    }
    let outside = |p: &std::path::PathBuf| {
        let text = std::fs::read_to_string(p).expect("readable log");
        CommandLog::parse(&text).expect("valid log").outside
    };
    assert!(
        super::logs().iter().any(outside),
        "no session with a road from outside"
    );
    for only in Connections::ALL {
        let uses = |p: &std::path::PathBuf| {
            let text = std::fs::read_to_string(p).expect("readable log");
            let log = CommandLog::parse(&text).expect("valid log");
            log.outside && log.connections == only
        };
        assert!(super::logs().iter().any(uses), "no session with {only:?}");
    }
}

#[test]
fn every_quarter_in_a_saved_session_is_built() {
    for path in super::logs() {
        let text = std::fs::read_to_string(&path).expect("readable log");
        let log = CommandLog::parse(&text).expect("valid log");
        if !(log.commands.iter()).any(|(_, c)| matches!(c, Command::LayOut { .. })) {
            continue;
        }
        let mut world = log.world();
        for (_, c) in &log.commands {
            let done = world.apply(c.clone());
            assert!(
                done || !matches!(c, Command::LayOut { .. }),
                "{path:?} {c:?}"
            );
        }
    }
}
