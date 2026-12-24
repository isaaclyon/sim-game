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
    let mut lost = 0;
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
            lost += gone;
            let side = ((0., 0.), end);
            clear_beside(&w, side, taken(RoadClass::Main));
            // What grows back keeps clear, and coming back the road asks again.
            assert!(w.apply(Command::Undo));
            grow(&mut w);
            let mut shown = Vec::new();
            assert!(w.write_history_preview(true, &mut Vec::new(), &mut Vec::new(), &mut shown));
            let before = standing(&w).len();
            assert!(w.apply(Command::Redo));
            let again = before - standing(&w).len();
            assert_eq!(again, shown.first().copied().unwrap_or(0.) as usize);
            clear_beside(&w, side, taken(RoadClass::Main));
        }
    }
    assert!(lost > 0, "no road reached a building");
}

/// A store the sidewalk reaches 0.3 m into stays, and stays through later edits beside it.
#[test]
fn a_building_a_new_road_spares_is_not_taken_later() {
    let save = town_with_blunt_corner(12).save().unwrap();
    let mut narrowed = 0;
    for deg in [169f32, 178.5, 321.] {
        let (sin, cos) = deg.to_radians().sin_cos();
        let at = |d: f32| (d * cos, d * sin);
        let end = at(120.);
        let mut w = World::load(&save).unwrap();
        let before = standing(&w);
        let reached = |w: &World| {
            let near = |&p: &Point| {
                let t = project((0., 0.), end, p);
                t > 0. && dist(p, lerp((0., 0.), end, t)) < kerb(RoadClass::Main)
            };
            let on = |&b: &u32| {
                let ring = w.buildings.footprint(b);
                (ring.iter().zip(ring.iter().cycle().skip(1)))
                    .any(|(&p, &q)| (0..200).any(|k| near(&lerp(p, q, k as f32 / 200.))))
            };
            standing(w).into_iter().filter(on).collect::<Vec<_>>()
        };
        let raw = [0., 0., 0., end.0, end.1, 0.];
        assert_eq!(upgrade(&mut w, &raw, RoadClass::Main), 0, "{deg}");
        let spared = reached(&w);
        assert!(!spared.is_empty(), "{deg}: nothing within the sidewalk");
        let keep = |w: &World, what: &str| {
            let now = standing(w);
            assert!(spared.iter().all(|b| now.contains(b)), "{deg}: {what}");
        };
        assert!(w.apply(Command::Undo) && w.apply(Command::Redo));
        assert_eq!(before, standing(&w), "{deg}: undo and redo");
        // Split it, and join a street to the corner itself.
        let side = (at(60.), (at(60.).0, -100.));
        for (a, b) in [side, ((0., 0.), (-40., -80.))] {
            assert!(w.apply(road(a, b, RoadClass::Street)));
            keep(&w, "a street joins it");
            assert!(w.apply(Command::Undo));
            keep(&w, "the street is undone");
            assert!(w.apply(Command::Redo));
            keep(&w, "the street is redone");
        }
        // A street almost along it takes over its first half, and undoing that widens it again.
        let turn = (deg - 4.).to_radians();
        let beside = road(
            (0., 0.),
            (90. * turn.cos(), 90. * turn.sin()),
            RoadClass::Street,
        );
        let mains = |w: &World| {
            let roads = w.roads.active_roads();
            roads
                .filter(|&r| w.roads.road_class(r) == RoadClass::Main)
                .count()
        };
        let whole = mains(&w);
        if w.apply(beside) && mains(&w) < whole {
            narrowed += 1;
            for back in [true, false, true] {
                let mut shown = Vec::new();
                w.write_history_preview(!back, &mut Vec::new(), &mut Vec::new(), &mut shown);
                assert!(shown.is_empty(), "{deg}: {shown:?}");
                assert!(w.apply(if back { Command::Undo } else { Command::Redo }));
                keep(&w, "part of it is narrowed and widened again");
            }
            assert_eq!(mains(&w), whole);
        }
        // Something that changes the store's own block.
        assert!(w.apply(road((90., 0.), (90., 110.), RoadClass::Street)));
        keep(&w, "a street through its block");
        assert!(w.apply(Command::Undo));
        keep(&w, "that street is undone");
        let mut w = World::load(&w.save().unwrap()).unwrap();
        assert!(w.apply(road((90., 0.), (90., 110.), RoadClass::Street)));
        keep(&w, "after loading");
    }
    assert!(narrowed > 0, "no street took over part of the main road");
}
