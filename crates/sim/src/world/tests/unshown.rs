//! No edit of any kind may demolish a building its preview did not show (ADR 0086): seeded
//! sessions of roads, grids, widening, bulldozing, zoning, undo and redo on a town that keeps
//! growing and healing its lots, saved and loaded on the way.
use crate::rng::Rng;
use crate::road::{Layout, RoadClass};
use crate::{Command, Config, Pick, World, Zone};
use std::collections::BTreeSet;

type Point = (f32, f32);

fn standing(w: &World) -> BTreeSet<u32> {
    w.buildings.active_buildings().collect()
}

fn run(w: &mut World, ticks: u32) {
    for _ in 0..ticks {
        w.tick();
    }
}

fn town(seed: u64) -> World {
    let cfg = Config {
        seed,
        ignore_demand: true,
        ..Config::default()
    };
    let mut w = World::empty(cfg, 5, 4);
    assert!(w.apply(Command::UnlockAll));
    let layout = Layout::from_flat(true, &[0, 1, 30, 4, 0, 10, 0, 0, 30, 1, 0, 30]).unwrap();
    assert!(w.apply(Command::DefineRoad { layout }));
    assert!(w.apply(Command::SetFires { on: false }));
    assert!(w.apply(Command::BuildGrid {
        ox: 0.0,
        oy: 0.0,
        ux: 1.0,
        uy: 0.0,
        cell: 120.0,
        cols: 3,
        rows: 2,
        class: RoadClass::Street,
        bend: false,
    }));
    for (i, zone) in ZONES.into_iter().cycle().take(6).enumerate() {
        let at = (60.0 + 120.0 * (i % 3) as f32, 60.0 + 120.0 * (i / 3) as f32);
        assert!(sweep(&mut w, Pick::Block, vec![at], zone));
    }
    run(&mut w, 2500);
    w
}

const ZONES: [Zone; 4] = [
    Zone::ResidentialLow,
    Zone::CommercialLow,
    Zone::Townhouse,
    Zone::IndustrialLow,
];

fn sweep(w: &mut World, pick: Pick, path: Vec<Point>, zone: Zone) -> bool {
    w.apply(Command::ZoneSweep { pick, path, zone })
}

type Losses = BTreeSet<u32>;

fn outlined(w: &World, outline: &[f32]) -> Option<u32> {
    w.buildings.active_buildings().find(|&b| {
        let ring = w.buildings.footprint(b);
        let flat: Vec<f32> = ring.iter().flat_map(|p| [p.0, p.1]).collect();
        outline.starts_with(&flat)
    })
}

/// Check identities, not just how many would go.
fn losses(w: &World, out: &[f32]) -> Losses {
    if out.first().is_some_and(|&code| code < 0.) {
        return Losses::new(); // a placed piece blocks the edit entirely
    }
    let mut found = Losses::new();
    let mut i = 1;
    while i < out.len() {
        let end = i + 1 + out[i] as usize * 2;
        found.insert(outlined(w, &out[i + 1..end]).unwrap());
        i = end;
    }
    assert_eq!(found.len(), out.first().copied().unwrap_or(0.) as usize);
    found
}

fn edit(w: &mut World, rng: &mut Rng) -> Option<(Losses, Command)> {
    let mut out = Vec::new();
    let (x, y): Point = (420.0 * rng.unit() - 30.0, 300.0 * rng.unit() - 30.0);
    // Half the drafts start on a street, as most do in play.
    let start = if rng.below(2) == 0 {
        (120.0 * (x / 120.0).round(), y)
    } else {
        (x, y)
    };
    let class = [
        RoadClass::Street,
        RoadClass::Main,
        RoadClass::TreeLined,
        w.class_of(16).unwrap(),
    ][rng.below(4) as usize];
    let turn = std::f32::consts::TAU * rng.unit();
    let length = 40.0 + 160.0 * rng.unit();
    let end = (start.0 + length * turn.cos(), start.1 + length * turn.sin());
    match rng.below(10) {
        0..=2 => {
            let raw = [start.0, start.1, 0.0, end.0, end.1, 0.0];
            w.write_clearance(&raw, class, &mut out);
            Some((losses(w, &out), w.draft_command(&raw, class)?))
        }
        3 => {
            let raw = [
                start.0, start.1, 0.0, end.0, start.1, 0.0, end.0, end.1, 0.0,
            ];
            w.write_clearance(&raw, class, &mut out);
            Some((losses(w, &out), w.draft_command(&raw, class)?))
        }
        4 => {
            let raw = [start.0, start.1, 0.0, end.0, end.1, 0.0];
            let cursor = Some((end.0 - 90.0 * turn.sin(), end.1 + 90.0 * turn.cos()));
            let cmd = w.grid_command(&raw, cursor, 60.0, class)?;
            let lost = w.grid_preview(&cmd)?.lost;
            Some((losses(w, &lost), cmd))
        }
        5 => {
            w.write_clearance(&[x, y], class, &mut out);
            Some((losses(w, &out), Command::SetRoadClass { x, y, class }))
        }
        6 => {
            // Clicking a building removes that one, which is all its preview outlines.
            w.write_bulldoze_preview(x, y, &mut out);
            let (mut lost, on_building) = (Vec::new(), outlined(w, &out));
            w.write_bulldoze_losses(x, y, &mut lost);
            assert!(lost.is_empty() || on_building.is_none());
            let n = on_building.map_or_else(|| losses(w, &lost), |b| BTreeSet::from([b]));
            (!out.is_empty()).then_some((n, Command::DeleteRoad { x, y }))
        }
        _ => {
            let pick = [Pick::Block, Pick::Side, Pick::Lot][rng.below(3) as usize];
            let zone = match rng.below(5) {
                4 => Zone::None,
                z => ZONES[z as usize],
            };
            let path = vec![start, end];
            w.write_zone_preview(pick, &path, zone, &mut out);
            let (from, len) = (5 + (out[0] + out[1] + out[2]) as usize, out[3] as usize);
            let (mut n, mut i) = (Losses::new(), from);
            while i < from + len {
                let end = i + 2 + 2 * out[i + 1] as usize;
                n.insert(outlined(w, &out[i + 2..end]).unwrap());
                i = end;
            }
            Some((n, Command::ZoneSweep { pick, path, zone }))
        }
    }
}

fn checked(w: &mut World, shown: Losses, cmd: Command, what: &str) {
    let before = standing(w);
    let done = w.apply(cmd);
    let lost: Losses = before.difference(&standing(w)).copied().collect();
    assert!(
        !done || lost == shown,
        "{what}: shown {shown:?}, lost {lost:?}"
    );
    assert!(done || lost.is_empty(), "{what}: refused but lost {lost:?}");
}

/// Half-paint a standing lot, leave ruins on a second and a pump beside a road. Start
/// the fire directly, so this test needn't grow a thousand people before it can burn.
fn mixed(w: &mut World) {
    assert!(w.apply(Command::PlaceWater {
        kind: crate::water::WaterKind::Pump,
        x: 60.,
        y: -12.
    }));
    let ids = standing(w);
    let mut it = ids.iter();
    let first = *it.next().unwrap();
    let lot = w.buildings.lot[first as usize];
    let cells = w.lots.cells(lot).to_vec();
    assert!(cells.len() >= 2);
    for &c in &cells[..cells.len() / 2] {
        let (x, y) = w.zones.centre(c);
        assert!(w.apply(Command::PaintZone {
            ax: x - 1.,
            ay: y - 1.,
            bx: x + 1.,
            by: y + 1.,
            zone: Zone::None
        }));
    }
    w.start_fire(*it.next().unwrap(), 0);
    w.tick_fire();
    let mut ruins = Vec::new();
    w.write_ruins(&mut ruins);
    assert!(!ruins.is_empty());
}

#[test]
fn no_edit_demolishes_a_building_it_did_not_show() {
    let mut demolished = 0;
    for seed in [0, 1, 2, 9] {
        let mut w = town(seed);
        if seed == 9 {
            mixed(&mut w);
        }
        let mut rng = Rng::new(seed ^ 0x51f1);
        for step in 0..24 {
            let (shown, cmd) = if rng.below(4) == 0 {
                let redo = rng.below(3) == 0;
                let (mut gone, mut come, mut lost) = Default::default();
                let ok = w.write_history_preview(redo, &mut gone, &mut come, &mut lost);
                if !ok {
                    continue;
                }
                let n = losses(&w, &lost);
                (n, if redo { Command::Redo } else { Command::Undo })
            } else {
                let hash = w.state_hash();
                let Some(e) = edit(&mut w, &mut rng) else {
                    continue;
                };
                assert_eq!(hash, w.state_hash(), "a preview changes nothing");
                e
            };
            let what = format!("seed {seed} step {step} {cmd:?}");
            demolished += shown.len();
            checked(&mut w, shown, cmd, &what);
            if rng.below(3) == 0 {
                // Lots heal while time passes, the same in a city just loaded.
                let ticks = 50 + rng.below(200);
                let mut again = World::load(&w.save().unwrap()).unwrap();
                run(&mut w, ticks);
                run(&mut again, ticks);
                assert_eq!(w.state_hash(), again.state_hash(), "{what}: after a load");
            }
        }
    }
    assert!(
        demolished > 45,
        "only {demolished} shown: too few to mean much"
    );
}

#[test]
fn angled_exits_take_nothing_and_a_crossing_shows_the_homes_it_takes() {
    let w = town(24);
    let save = w.save().unwrap();
    for dx in -5..=5 {
        for ax in [20., 40., 60., 80., 100., 140.] {
            let mut w = World::load(&save).unwrap();
            let raw = [ax, 0., 0., ax + 20. * dx as f32, -110., 0.];
            let class = RoadClass::Street;
            let cmd = w.draft_command(&raw, class).unwrap();
            let mut out = Vec::new();
            w.write_clearance(&raw, class, &mut out);
            assert!(out.is_empty(), "{raw:?}");
            let before = standing(&w);
            assert!(w.apply(cmd));
            assert_eq!(standing(&w), before, "{raw:?}");
        }
    }
    let mut w = w;
    let class = w.class_of(16).unwrap();
    let raw = [50., 0., 0., 80., 240., 0.];
    let mut out = Vec::new();
    w.write_clearance(&raw, class, &mut out);
    let shown = losses(&w, &out);
    assert!(!shown.is_empty());
    let cmd = w.draft_command(&raw, class).unwrap();
    checked(&mut w, shown, cmd, "designed crossing");
    for redo in [false, true] {
        run(&mut w, 350);
        w = World::load(&w.save().unwrap()).unwrap();
        let (mut gone, mut come, mut lost) = Default::default();
        assert!(w.write_history_preview(redo, &mut gone, &mut come, &mut lost));
        let shown = losses(&w, &lost);
        let cmd = if redo { Command::Redo } else { Command::Undo };
        checked(&mut w, shown, cmd, "designed crossing history");
    }
}
