//! Everything but bridges and power lines keeps off the river.
use sim::power::PlantKind;
use sim::road::RoadClass::Street;
use sim::water::WaterKind;
use sim::world::SchoolKind;
use sim::{Command, Zone};

use crate::Site;

/// A block with the river through it: two bridges and a street along each bank.
fn across() -> Site {
    let mut s = Site::rich(1);
    let far = s.width + 70.0;
    for along in [-90.0, 90.0] {
        assert!(s.road((-70.0, along), (far, along), Street));
    }
    for bank in [-70.0, far] {
        assert!(s.road((bank, -90.0), (bank, 90.0), Street));
    }
    s
}

#[test]
fn zones_lots_alleys_and_buildings_stop_at_the_bank() {
    let mut s = across();
    let (a, b) = (s.at(-70.0, -90.0), s.at(s.width + 70.0, 90.0));
    let mid = s.at(s.width / 2.0, 0.0);
    assert!(s.w.apply(Command::FillBlock {
        x: mid.0,
        y: mid.1,
        zone: Zone::ResidentialLow,
    }));
    assert!(s.w.apply(Command::PaintZone {
        ax: a.0,
        ay: a.1,
        bx: b.0,
        by: b.1,
        zone: Zone::ResidentialHigh,
    }));
    let grid = &s.w.zones;
    let zoned = (0..grid.cells.len() as u32).filter(|&c| grid.zone(c) != Zone::None);
    let mut dry = 0;
    for c in zoned {
        assert!(!s.w.land.in_river(grid.centre(c)));
        dry += 1;
    }
    assert!(dry > 100, "{dry}");
    let mut fronts = 0;
    let mut nearest = f32::MAX;
    for lot in s.w.lots.active_lots() {
        fronts += 1;
        let ring = s.w.lots.outline(lot);
        for (i, &p) in ring.iter().enumerate() {
            let q = ring[(i + 1) % ring.len()];
            for t in 0..=8 {
                let t = t as f32 / 8.0;
                let on = (p.0 + (q.0 - p.0) * t, p.1 + (q.1 - p.1) * t);
                // The edge itself, give or take rounding, is the lot's to stand on.
                let c = ring.iter().fold((0.0, 0.0), |c, p| {
                    (c.0 + p.0 / ring.len() as f32, c.1 + p.1 / ring.len() as f32)
                });
                let d = (c.0 - on.0).hypot(c.1 - on.1).max(1.0);
                let inside = (on.0 + (c.0 - on.0) * 0.3 / d, on.1 + (c.1 - on.1) * 0.3 / d);
                assert!(!s.w.land.in_river(inside), "lot {lot} at {on:?}");
                let (x, y) = (on.0 - s.edge.0, on.1 - s.edge.1);
                nearest = nearest.min((x * s.way.0 + y * s.way.1).abs());
            }
        }
        // Nothing faces a bridge.
        let l = lot as usize;
        assert!(
            !s.w.land
                .in_river((s.w.lots.front_x[l], s.w.lots.front_y[l]))
        );
    }
    assert!(fronts >= 16, "{fronts}");
    assert!(nearest < 3.0, "lots reach the bank, {nearest} m off it");
    let mut bridges = Vec::new();
    s.w.write_bridges(&mut bridges);
    assert_eq!(bridges.len() / 5, 2, "no alley crossed");
    for _ in 0..3000 {
        s.w.tick();
    }
    assert!(s.w.buildings.active_buildings().count() > 5);
}

#[test]
fn townhouses_stand_in_rows_with_their_gardens_ending_at_the_bank() {
    let mut s = Site::rich(3);
    let far = s.width + 45.0;
    for along in [-120.0, 120.0] {
        assert!(s.road((-45.0, along), (far, along), Street));
    }
    // One street runs closer and closer to the water.
    assert!(s.road((-22.0, -120.0), (-45.0, 120.0), Street));
    assert!(s.road((far, -120.0), (far, 120.0), Street));
    let (a, b) = (s.at(-60.0, -120.0), s.at(far, 120.0));
    assert!(s.w.apply(Command::PaintZone {
        ax: a.0,
        ay: a.1,
        bx: b.0,
        by: b.1,
        zone: Zone::Townhouse,
    }));
    for _ in 0..3000 {
        s.w.tick();
    }
    let mut n = 0;
    for b in s.w.buildings.active_buildings() {
        n += 1;
        let ring = s.w.buildings.footprint(b);
        let k = ring.len() as f32;
        let c = (ring.iter()).fold((0.0, 0.0), |c, p| (c.0 + p.0 / k, c.1 + p.1 / k));
        for p in ring {
            // A wall may stand on the edge itself, give or take rounding.
            let inside = (p.0 + (c.0 - p.0) * 0.02, p.1 + (c.1 - p.1) * 0.02);
            assert!(!s.w.land.in_river(inside), "house {b} at {p:?}");
        }
    }
    assert!(n > 60, "{n} houses");
}

#[test]
fn placed_pieces_keep_off_the_river_and_its_bridges() {
    let mut s = across();
    let over = s.at(s.width / 2.0, 90.0 + 15.0);
    let (x, y) = over;
    let free = s.at(s.width / 2.0, 0.0);
    for cmd in [
        Command::PlacePlant {
            kind: PlantKind::Coal,
            x,
            y,
        },
        Command::PlacePlant {
            kind: PlantKind::Wind,
            x: free.0,
            y: free.1,
        },
        Command::PlacePlant {
            kind: PlantKind::Solar,
            x: free.0,
            y: free.1,
        },
        Command::PlaceWater {
            kind: WaterKind::Pump,
            x,
            y,
        },
        Command::PlaceWater {
            kind: WaterKind::Tower,
            x,
            y,
        },
        Command::PlacePark {
            kind: sim::world::ParkKind::Park,
            x,
            y,
        },
        Command::PlaceStation { x, y },
        Command::PlaceSchool {
            kind: SchoolKind::Primary,
            x,
            y,
        },
        Command::PlaceSchool {
            kind: SchoolKind::High,
            x,
            y,
        },
        Command::PlaceStop { line: 0, x, y },
    ] {
        assert!(!s.w.apply(cmd.clone()), "{cmd:?}");
    }
    // Off the river the same pieces stand.
    let (x, y) = s.at(-70.0 - 20.0, 0.0);
    assert!(s.w.apply(Command::PlaceWater {
        kind: WaterKind::Pump,
        x,
        y
    }));
    let (x, y) = s.at(-70.0 + 4.0, 60.0);
    assert!(s.w.apply(Command::PlaceStop { line: 0, x, y }));
    let (x, y) = s.at(-300.0, 0.0);
    assert!(s.w.apply(Command::PlacePlant {
        kind: PlantKind::Wind,
        x,
        y
    }));
}

#[test]
fn power_lines_cross_but_their_poles_stand_on_land() {
    let mut s = Site::rich(1);
    let line = |a: (f32, f32), b: (f32, f32)| Command::BuildLine {
        ax: a.0,
        ay: a.1,
        bx: b.0,
        by: b.1,
    };
    let (near, mid, far) = (
        s.at(-30.0, 0.0),
        s.at(s.width / 2.0, 0.0),
        s.at(s.width + 30.0, 0.0),
    );
    assert!(!s.w.apply(line(near, mid)));
    assert!(s.w.apply(line(near, far)));
}
