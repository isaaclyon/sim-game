//! A lane split can keep a road's ID but change every offset measured from its far end.
use super::*;

fn checked(w: &World) -> World {
    let copy = World::load(&w.save().unwrap()).unwrap();
    assert_eq!(copy.state_hash(), w.state_hash());
    copy
}

fn sweep(w: &World, x: f32, y: f32) {
    let class = RoadClass::Street;
    for edit in [
        Command::BuildRoad {
            ax: x + 30.,
            ay: y,
            bx: x + 30.,
            by: y - 50.,
            class,
        },
        Command::BuildGrid {
            ox: x + 30.,
            oy: y + 40.,
            ux: 0.,
            uy: -1.,
            cell: 80.,
            cols: 1,
            rows: 1,
            class,
        },
        Command::DeleteRoad { x: x + 30., y },
        Command::DeleteRoad { x, y },
        Command::SetRoadClass {
            x,
            y,
            class: RoadClass::BusLanes,
        },
        Command::SetRoadClass {
            x,
            y,
            class: RoadClass::Pedestrian,
        },
    ] {
        let mut town = checked(w);
        for cmd in [edit, Command::Undo, Command::Redo] {
            assert!(town.apply(cmd.clone()), "{cmd:?} at ({x}, {y})");
            let mut copy = checked(&town);
            for _ in 0..10 {
                town.tick();
                copy.tick();
            }
            assert_eq!(copy.state_hash(), town.state_hash(), "{cmd:?}");
        }
    }
}

#[test]
fn edits_before_during_and_after_a_crossing_reload() {
    let mut w = walking_town();
    let (mut approaching, mut crossing, mut past) = (false, false, false);
    for _ in 0..12_000 {
        w.tick();
        if !approaching && let Some(&id) = w.crosswalks.walks.keys().next() {
            let road = w.agents.lane[id as usize] / 2;
            if let Some(s) = w.crosswalks.sites.iter().find(|s| s.road == road) {
                approaching = true;
                sweep(&w, s.on.0, s.on.1);
            }
        }
        if !crossing && let Some(s) = w.crosswalks.sites.iter().find(|s| w.occupied(s.on)) {
            crossing = true;
            sweep(&w, s.on.0, s.on.1);
        }
        // Splitting a road some walker took in reverse and has left again used to leave the save
        // with a stale, out-of-bounds leg.
        if !past {
            let left = |s: &&Site| {
                (0..w.agents.path.len()).any(|a| {
                    w.agents.path_idx[a] > 0
                        && (w.agents.path[a].first()).is_some_and(|&l| l == 2 * s.road + 1)
                })
            };
            if let Some(s) = w.crosswalks.sites.iter().find(left) {
                past = true;
                sweep(&w, s.on.0, s.on.1);
            }
        }
        if approaching && crossing && past {
            return;
        }
    }
    panic!("approaching {approaching}, crossing {crossing}, past {past}");
}
