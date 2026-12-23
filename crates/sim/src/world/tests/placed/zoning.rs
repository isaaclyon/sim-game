//! Zoning's own alleys keep off pieces too, and the preview shows the same ones (ADR 0083).
use super::*;
use crate::Pick;

/// A block deep enough that zoning it cuts a way into the middle.
fn deep_block() -> World {
    let mut w = land();
    let corners = [(0., 0.), (300., 0.), (300., 240.), (0., 240.)];
    for (k, &a) in corners.iter().enumerate() {
        assert!(w.apply(road(a, corners[(k + 1) % 4], STREET)));
    }
    w
}

fn length(w: &World) -> f32 {
    (w.roads.active_roads())
        .map(|r| w.roads.shape(r))
        .map(|s| (s.b.0 - s.a.0).hypot(s.b.1 - s.a.1))
        .sum()
}

#[test]
fn a_piece_beside_the_road_keeps_the_alley_out_and_the_block_is_zoned() {
    let (pick, zone) = (Pick::Block, Zone::ResidentialLow);
    let path = vec![(120., 110.)];
    let mut open = deep_block();
    let sweep = |path: &Vec<Point>| Command::ZoneSweep {
        pick,
        path: path.clone(),
        zone,
    };
    assert!(open.apply(sweep(&path)));
    let (mut placed, mut moved) = (0, 0);
    for (command, code) in pieces((148., 15.)) {
        let mut w = deep_block();
        if !w.apply(command.clone()) {
            continue;
        }
        placed += 1;
        let before = length(&w);
        moved += usize::from(!all_clear(&open, &w));
        let mut shown = Vec::new();
        w.write_zone_preview(pick, &path, zone, &mut shown);
        let legs = shown[4] as usize;
        let shown: f32 = shown[shown.len() - legs..]
            .chunks(4)
            .map(|l| (l[2] - l[0]).hypot(l[3] - l[1]))
            .sum();
        assert!(w.apply(sweep(&path)));
        assert!(all_clear(&w, &w), "{command:?} ({code}) has a road over it");
        assert!((length(&w) - before - shown).abs() < 0.5, "{command:?}");
        let b = w.zones.cells_in([60., 60., 90., 90.]);
        assert!(b.into_iter().all(|c| w.zones.zone(c) == zone));
    }
    assert!(
        placed >= 6 && moved >= 4,
        "{placed} placed, {moved} in the way"
    );
}
