//! A new wide road can reach over the corner of a block whose lots it leaves alone (ADR 0079).
use super::*;

/// A block with a blunt corner at (0, 0), full of shops.
fn town_with_blunt_corner(seed: u64) -> World {
    let cfg = Config {
        seed,
        ignore_demand: true,
        ..Config::default()
    };
    let mut w = World::empty(cfg, 12, 12);
    assert!(w.apply(Command::UnlockAll));
    w.apply(Command::SetFires { on: false });
    let corners = [(0., 0.), (180., 0.), (180., 110.), (-120., 110.), (0., 0.)];
    for pair in corners.windows(2) {
        assert!(w.apply(road(pair[0], pair[1], RoadClass::Street)));
    }
    assert!(w.apply(Command::FillBlock {
        x: 50.,
        y: 50.,
        zone: Zone::CommercialHigh,
    }));
    grow(&mut w);
    w
}

fn road(a: Point, b: Point, class: RoadClass) -> Command {
    Command::BuildRoad {
        ax: a.0,
        ay: a.1,
        bx: b.0,
        by: b.1,
        class,
    }
}

/// No wall stands beside the road from `a` to `b` nearer than `width`.
fn clear_beside(w: &World, (a, b): (Point, Point), width: f32) {
    for id in standing(w) {
        let ring = w.buildings.footprint(id);
        for (&p, &q) in ring.iter().zip(ring.iter().cycle().skip(1)) {
            let steps = (dist(p, q) * 2.).ceil() as usize;
            for k in 0..steps {
                let at = lerp(p, q, k as f32 / steps as f32);
                let t = project(a, b, at);
                assert!(
                    t <= 0. || t >= 1. || dist(at, lerp(a, b, t)) >= width - 0.05,
                    "{at:?} under the road to {b:?}"
                );
            }
        }
    }
}

#[test]
fn a_wide_road_out_of_a_blunt_corner_shows_and_takes_what_it_covers() {
    let mut taken = 0;
    for seed in [12, 14] {
        let save = town_with_blunt_corner(seed).save().unwrap();
        for step in 0..=20 {
            let (sin, cos) = (150f32 + 9.5 * step as f32).to_radians().sin_cos();
            let end = (120. * cos, 120. * sin);
            let raw = [0., 0., 0., end.0, end.1, 0.];
            let mut w = World::load(&save).unwrap();
            if w.draft_cost(&raw, RoadClass::Main).is_none() {
                continue;
            }
            let gone = upgrade(&mut w, &raw, RoadClass::Main);
            taken += gone;
            let side = ((0., 0.), end);
            clear_beside(&w, side, kerb(RoadClass::Main));
            // What grows back keeps clear, and coming back the road asks again.
            assert!(w.apply(Command::Undo));
            grow(&mut w);
            let mut shown = Vec::new();
            assert!(w.write_history_preview(true, &mut Vec::new(), &mut Vec::new(), &mut shown));
            let before = standing(&w).len();
            assert!(w.apply(Command::Redo));
            let lost = before - standing(&w).len();
            assert_eq!(lost, shown.first().copied().unwrap_or(0.) as usize);
            clear_beside(&w, side, kerb(RoadClass::Main));
        }
    }
    assert!(taken > 0, "no road reached a building");
}
