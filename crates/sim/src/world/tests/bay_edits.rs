//! Roads change under cars in their turn lanes (ADR 0095): the town stays one that can be saved, and
//! goes on after a load just as it would have.

use crate::CommandLog;
use crate::traffic::Track;
use crate::world::{Command, World};

#[test]
fn a_town_with_turn_lanes_survives_any_edit() {
    let text = include_str!("../../../tests/replays/scripted-turn-lanes.cmdlog");
    let log = CommandLog::parse(text).unwrap();
    let mut w = log.world();
    log.advance(&mut w, 0, 1500);
    let mut twin = World::load(&w.save().unwrap()).unwrap();

    // Any order will do, as long as it is the same one every time.
    let mut state = 0x9E37_79B9_7F4A_7C15_u64;
    let mut pick = move |n: usize| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state % n as u64) as usize
    };
    let classes: Vec<_> = (0..24).filter_map(|c| w.class_of(c)).collect();
    let (mut done, mut waiting) = (0, 0);
    for step in 0..40 {
        for _ in 0..20 + pick(40) {
            w.tick();
            twin.tick();
        }
        assert_eq!(w.state_hash(), twin.state_hash(), "before step {step}");
        let roads: Vec<u32> = w.roads.active_roads().collect();
        for lane in roads.iter().flat_map(|r| [2 * r, 2 * r + 1]) {
            let bays = w.roads.bays(lane).into_iter().flatten();
            waiting += bays
                .map(|k| w.traffic.queue(Track::new(lane, k)).len())
                .sum::<usize>();
        }
        let lane = 2 * roads[pick(roads.len())];
        let along = w.roads.lane_len[lane as usize] * (10 + pick(80)) as f32 / 100.0;
        let (x, y, ..) = w.roads.lane_point(lane, along, 0.0);
        let class = classes[pick(classes.len())];
        let cmd = match pick(8) {
            0..=4 => Command::SetRoadClass { x, y, class },
            5 => Command::Redo,
            6 if step % 3 == 0 => Command::DeleteRoad { x, y },
            _ => Command::Undo,
        };
        let applied = w.apply(cmd.clone());
        assert_eq!(applied, twin.apply(cmd.clone()), "step {step} {cmd:?}");
        done += usize::from(applied);
        twin = World::load(&w.save().unwrap()).unwrap_or_else(|e| panic!("{step} {cmd:?}: {e}"));
        assert_eq!(w.state_hash(), twin.state_hash(), "step {step} {cmd:?}");
    }
    assert!(done > 20 && waiting > 20, "{done} edits, {waiting} cars");
}
