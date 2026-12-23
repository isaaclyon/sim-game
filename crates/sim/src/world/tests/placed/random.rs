//! Random roads round random pieces, against a check that shares nothing with the sim's: a
//! point sampled on the road's strip that lies inside a piece.
use super::*;
use crate::frontage::kerb;

/// How deep into a piece the strip of a road from `shape` reaches, metres; below 0 = clear.
fn depth(shape: Shape, class: RoadClass, at: Footprint) -> f32 {
    let mut deepest = f32::MIN;
    let steps = (crate::geometry::dist(shape.a, shape.b) * 4.) as usize + 1;
    for k in 0..=steps {
        let t = k as f32 / steps as f32;
        let ((x, y), (dx, dy)) = (shape.point(t), shape.tangent(t));
        let len = dx.hypot(dy);
        for s in -20..=20 {
            let off = kerb(class) * s as f32 / 20.;
            let p = (
                x - dy / len * off - at.centre.0,
                y + dx / len * off - at.centre.1,
            );
            let (u, v) = (
                p.0 * at.front.1 - p.1 * at.front.0,
                p.0 * at.front.0 + p.1 * at.front.1,
            );
            deepest = deepest.max(at.half - u.abs().max(v.abs()));
        }
    }
    deepest
}

#[test]
fn a_road_is_refused_exactly_when_its_strip_reaches_a_piece() {
    let mut rng = Rng::new(85);
    let mut between = |lo: f32, hi: f32| lo + (hi - lo) * rng.below(10_000) as f32 / 10_000.;
    let (mut refused, mut built) = (0, 0);
    for k in 0..400 {
        let kinds = [
            PlantKind::Wind,
            PlantKind::Gas,
            PlantKind::Coal,
            PlantKind::Nuclear,
        ];
        let kind = kinds[k / 4 % 4];
        let turn = between(0., std::f32::consts::TAU);
        let at = Footprint {
            centre: (0., 0.),
            front: (turn.cos(), turn.sin()),
            half: kind.half_size(),
        };
        let mut w = land();
        w.power.add_plant(kind, at);
        let mut point = || (between(-120., 120.), between(-120., 120.));
        let (a, b) = (point(), point());
        let control = (k % 2 == 1).then(&mut point);
        let class = if k % 4 < 2 { STREET } else { RoadClass::Main };
        let raw: Vec<f32> = [Some(a), control, Some(b)]
            .into_iter()
            .flatten()
            .flat_map(|p| [p.0, p.1, 0.])
            .collect();
        if w.draft_cost(&raw, class).is_none() {
            continue;
        }
        let deep = depth(shape(a, control, b), class, at);
        let said = draw(&mut w, &raw, class);
        // Between touching and a sampling step inside, either answer is right.
        if deep > 0.3 {
            assert_eq!(
                said.first(),
                Some(&-1.),
                "{a:?} {control:?} {b:?} {at:?}: {deep}"
            );
            refused += 1;
        } else if deep < -0.1 {
            assert!(said.is_empty(), "{a:?} {control:?} {b:?} {at:?}: {deep}");
            built += 1;
        }
    }
    assert!(refused > 60 && built > 60, "{refused} {built}");
}
