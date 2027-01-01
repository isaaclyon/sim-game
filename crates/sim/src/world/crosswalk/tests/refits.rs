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
            bend: false,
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

/// The alley makes the avenue's junction larger, so it takes ground farther off than its own.
#[test]
fn an_alley_that_widens_an_avenues_junction_leaves_the_crossing() {
    let mut w = World::empty(Config::default(), 12, 12);
    w.apply(Command::UnlockAll);
    let layout = crate::road::Layout::ready()[0].1.clone();
    w.apply(Command::DefineRoad { layout });
    let avenue = w.class_of(crate::road::CUSTOM_CODE).unwrap();
    let street = RoadClass::Street;
    for (ax, ay, bx, by, class) in [
        (0., 0., 200., 80., avenue),
        (0., 0., 0., 170., street),
        (0., 170., 200., 250., street),
        (200., 80., 200., 250., street),
    ] {
        assert!(w.apply(Command::BuildRoad {
            ax,
            ay,
            bx,
            by,
            class
        }));
    }
    let zoned = Command::FillBlock {
        x: 100.,
        y: 125.,
        zone: Zone::ResidentialLow,
    };
    let mut kept = 0;
    // All along the avenue, wherever the alley would land.
    for at in (40..=160).step_by(4) {
        let mut town = checked(&w);
        let (x, y) = (at as f32, 0.4 * at as f32);
        if town.apply(Command::PlaceCrosswalk { x, y }) {
            assert!(town.apply(zoned.clone()));
            assert_eq!(count(&town), 1, "{at}");
            kept += 1;
        }
    }
    assert!(kept > 10);
}
