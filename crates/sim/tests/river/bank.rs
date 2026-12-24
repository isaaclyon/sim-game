//! The bank between two bridges is all cut into lots, not only the ends of its strips.
use super::Site;
use sim::road::RoadClass::Street;
use sim::{Command, Zone};

#[test]
fn the_bank_between_two_bridges_has_lots_all_along() {
    for (gap, back) in [
        (110.0f32, 30.0f32),
        (130.0, 30.0),
        (130.0, 60.0),
        (120.0, 80.0),
    ] {
        for seed in 1..=2 {
            let mut s = Site::rich(seed);
            let far = s.width + back;
            for along in [-gap / 2.0, gap / 2.0] {
                assert!(s.road((-back, along), (far, along), Street));
            }
            for across in [-back, far] {
                assert!(s.road((across, -gap / 2.0), (across, gap / 2.0), Street));
            }
            let (a, b) = (s.at(-back, -gap / 2.0), s.at(far, gap / 2.0));
            assert!(s.w.apply(Command::PaintZone {
                ax: a.0,
                ay: a.1,
                bx: b.0,
                by: b.1,
                zone: Zone::ResidentialLow,
            }));
            let mut roads = Vec::new();
            s.w.write_road_segments(&mut roads);
            // Zoned ground near the water and clear of the streets and their sidewalks.
            let bank = |&c: &u32| {
                let p = s.w.zones.centre(c);
                s.w.zones.zone(c) != Zone::None
                    && (0..16).any(|k| {
                        let (dy, dx) = (k as f32 * std::f32::consts::TAU / 16.0).sin_cos();
                        s.w.land.in_river((p.0 + 24.0 * dx, p.1 + 24.0 * dy))
                    })
                    && roads.chunks(5).all(|r| {
                        let (dx, dy) = (r[2] - r[0], r[3] - r[1]);
                        let t = ((p.0 - r[0]) * dx + (p.1 - r[1]) * dy) / (dx * dx + dy * dy);
                        let t = t.clamp(0.0, 1.0);
                        (r[0] + dx * t - p.0).hypot(r[1] + dy * t - p.1) > 8.0
                    })
            };
            let cells: Vec<u32> = (0..s.w.zones.cells.len() as u32).filter(bank).collect();
            let bare = cells.iter().filter(|&&c| s.w.lots.owner(c).is_none());
            assert!(cells.len() > 50);
            assert_eq!(
                bare.count(),
                0,
                "bridges {gap} m apart, streets {back} m back"
            );
        }
    }
}
