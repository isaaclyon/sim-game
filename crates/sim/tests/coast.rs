//! Towns by the sea (ADR 0101): beaches, what the seafront is worth, and salt water.
use sim::land::MapKind;
use sim::road::RoadClass::Street;
use sim::water::{PUMP_OUTPUT, RIVER_PUMP_OUTPUT, WaterKind};
use sim::world::{ParkKind, SITE_RIVER, SITE_SEA};
use sim::{Command, Config, World, Zone};

type P = (f32, f32);

fn city(kind: MapKind, seed: u64) -> World {
    let cfg = Config {
        seed,
        ..Config::default()
    };
    let mut w = World::on_map(kind, cfg, 60, 60);
    assert!(w.apply(Command::UnlockAll));
    w
}

/// The shore nearest the middle of the map, and the unit direction toward the water there.
fn shore(w: &World) -> (P, P) {
    let b = w.bounds();
    let mid = ((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0);
    let mut raw = Vec::new();
    w.land.write_river(&mut raw);
    let mut best = (f32::MAX, (0.0, 0.0), (0.0, -1.0));
    let mut i = 0;
    while i < raw.len() {
        let n = raw[i] as usize;
        let pts: Vec<P> = (0..n)
            .map(|k| (raw[i + 1 + 2 * k], raw[i + 2 + 2 * k]))
            .collect();
        i += 1 + 2 * n;
        for k in 0..n {
            let (a, c) = (pts[k], pts[(k + 1) % n]);
            let (dx, dy) = (c.0 - a.0, c.1 - a.1);
            let len = dx.hypot(dy);
            if len < 1e-3 {
                continue;
            }
            let mx = (a.0 + c.0) * 0.5;
            let my = (a.1 + c.1) * 0.5;
            let d = (mx - mid.0).hypot(my - mid.1);
            if d < best.0 {
                // Rings run with water on the left: (-dy, dx) / len points into the water.
                best = (d, (mx, my), (-dy / len, dx / len));
            }
        }
    }
    assert!(best.0 < f32::MAX, "no water");
    (best.1, best.2)
}

/// Another point on the shore at least `away` metres from `from`.
fn far_shore(w: &World, from: P, away: f32) -> P {
    let b = w.bounds();
    let mut raw = Vec::new();
    w.land.write_river(&mut raw);
    let mut i = 0;
    while i < raw.len() {
        let n = raw[i] as usize;
        let pts: Vec<P> = (0..n)
            .map(|k| (raw[i + 1 + 2 * k], raw[i + 2 + 2 * k]))
            .collect();
        i += 1 + 2 * n;
        for k in 0..n {
            let (a, c) = (pts[k], pts[(k + 1) % n]);
            let (mx, my) = ((a.0 + c.0) * 0.5, (a.1 + c.1) * 0.5);
            let inset = 400.0;
            if mx > b[0] + inset
                && mx < b[2] - inset
                && my > b[1] + inset
                && my < b[3] - inset
                && (mx - from.0).hypot(my - from.1) >= away
            {
                let (dx, dy) = (c.0 - a.0, c.1 - a.1);
                let len = dx.hypot(dy);
                if len > 1e-3 {
                    // 10 m inland from the shore.
                    return (mx + dy / len * 10.0, my - dx / len * 10.0);
                }
            }
        }
    }
    panic!("no far shore");
}

/// A point `back` metres inland from the shore and `side` metres along it.
fn from_shore((on, way): (P, P), back: f32, side: f32) -> P {
    (
        on.0 - way.0 * back - way.1 * side,
        on.1 - way.1 * back + way.0 * side,
    )
}

fn street(w: &mut World, a: P, b: P) {
    assert!(w.apply(Command::BuildRoad {
        ax: a.0,
        ay: a.1,
        bx: b.0,
        by: b.1,
        class: Street,
    }));
}

/// A street along the shore, `back` metres from it, on the open coast.
fn seafront(back: f32) -> (World, (P, P)) {
    let mut w = city(MapKind::Coast, 4);
    let at = shore(&w);
    let (a, b) = (from_shore(at, back, -160.0), from_shore(at, back, 160.0));
    street(&mut w, a, b);
    (w, at)
}

fn beach((x, y): P) -> Command {
    Command::PlacePark {
        kind: ParkKind::Beach,
        x,
        y,
    }
}

fn reason(w: &World, (x, y): P) -> f32 {
    let mut out = Vec::new();
    w.write_park_preview(ParkKind::Beach, x, y, &mut out);
    out[0]
}

#[test]
fn a_beach_lies_on_the_shore_with_a_road_behind_it() {
    let (mut w, at) = seafront(62.0);
    let spot = from_shore(at, 10.0, 0.0);
    assert_eq!(reason(&w, spot), 0.0);
    assert!(w.apply(beach(spot)));
    let site = w.parks.footprint(0);
    // Its back is at the water, and it faces inland.
    let back = (
        site.centre.0 - site.front.0 * (site.half + 16.0),
        site.centre.1 - site.front.1 * (site.half + 16.0),
    );
    assert!(w.land.in_river(back));
    assert!(site.ring().iter().all(|&p| !w.land.in_river(p)));
    assert!(site.front.0 * at.1.0 + site.front.1 * at.1.1 < -0.7);
    let loaded = World::load(&w.save().unwrap()).unwrap();
    assert_eq!(loaded.state_hash(), w.state_hash());
    assert!(w.apply(Command::Undo));
    assert_eq!(w.parks.ids().count(), 0);
    assert!(w.apply(Command::Redo));
    assert_eq!(w.parks.ids().count(), 1);
}

#[test]
fn beaches_are_refused_without_a_road_or_a_sea() {
    let (w, at) = seafront(62.0);
    assert_eq!(reason(&w, far_shore(&w, at.0, 600.0)), 1.0, "no road");
    assert_eq!(
        reason(&w, from_shore(at, 300.0, 0.0)),
        7.0,
        "too far inland"
    );
    let (w, at) = seafront(24.0);
    assert_eq!(reason(&w, from_shore(at, 10.0, 0.0)), 4.0, "on the road");
    let w = city(MapKind::WideRiver, 4);
    assert_eq!(reason(&w, from_shore(shore(&w), 10.0, 0.0)), 7.0, "a river");
}

#[test]
fn a_pump_by_the_sea_draws_no_more_than_inland() {
    let output = |w: &World, p: P| w.water_output(WaterKind::Pump, p.0, p.1);
    let (sea, at) = seafront(40.0);
    let mut river = city(MapKind::River, 4);
    let bank = shore(&river);
    let ends = [-160.0, 160.0].map(|s| from_shore(bank, 40.0, s));
    street(&mut river, ends[0], ends[1]);
    assert_eq!(output(&sea, from_shore(at, 40.0, 0.0)), PUMP_OUTPUT);
    assert_eq!(
        output(&river, from_shore(bank, 40.0, 0.0)),
        RIVER_PUMP_OUTPUT
    );
}

/// Rock is no beach (ADR 0107): next to it the nearest sand is taken, on it there is none within reach.
#[test]
fn no_beach_lies_on_rock() {
    let w = city(MapKind::Coast, 4);
    let (mut outline, mut rocky) = (Vec::new(), Vec::new());
    w.land.write_river(&mut outline);
    w.land.write_rocky(&mut rocky);
    let (mut at, mut points) = (0, Vec::new());
    while at < outline.len() {
        let n = outline[at] as usize;
        points.extend(
            outline[at + 1..at + 1 + 2 * n]
                .chunks(2)
                .map(|p| (p[0], p[1])),
        );
        at += 1 + 2 * n;
    }
    assert_eq!(points.len(), rocky.len());
    let mut refused = 0;
    for k in 0..points.len() - 1 {
        if rocky[k].max(rocky[k + 1]) < 200 {
            continue;
        }
        // Out here there is no road either; that is asked last.
        let answer = reason(&w, points[k]);
        assert!(answer == 1.0 || answer == 7.0, "{answer}");
        refused += usize::from(answer == 7.0);
    }
    assert!(refused > 5, "{refused}");
}

/// Homes, shops and a beach: who is on the beach on each day for two weeks.
#[test]
fn the_beach_fills_on_warm_days() {
    let (mut w, at) = seafront(62.0);
    for back in [162.0, 262.0] {
        let ends = [-160.0, 160.0].map(|s| from_shore(at, back, s));
        street(&mut w, ends[0], ends[1]);
    }
    for side in [-160.0, 0.0, 160.0] {
        let ends = [62.0, 262.0].map(|b| from_shore(at, b, side));
        street(&mut w, ends[0], ends[1]);
    }
    for (back, side, zone) in [
        (112.0, -80.0, Zone::ResidentialLow),
        (112.0, 80.0, Zone::Townhouse),
        (212.0, -80.0, Zone::Townhouse),
        (212.0, 80.0, Zone::CommercialLow),
    ] {
        let (x, y) = from_shore(at, back, side);
        assert!(w.apply(Command::FillBlock { x, y, zone }));
    }
    assert!(w.apply(Command::SetFires { on: false }));
    assert!(w.apply(beach(from_shore(at, 10.0, 0.0))));
    let sand = w.parks.building[0];
    let (mut warm, mut cool) = ((0, 0), (0, 0));
    let mut seaside = 0;
    let mut people = Vec::new();
    let day_of = |w: &World| sim::clock::clock_at(w.stats().tick, w.cfg.dt).day;
    for day in 1..=20 {
        let mut most = 0;
        let today = w.warm_today();
        while w.warm_today() == today && day_of(&w) == day {
            w.tick();
            let here = w.visitors(sand);
            if here > most {
                most = here;
                w.write_visitors(&mut people);
                assert_eq!(people.len(), 4 * here as usize);
                assert!(people.chunks(4).all(|p| p[0] == sand && p[3] <= 1));
            }
        }
        // The town needs a few days to fill.
        if day >= 4 {
            let sum = if today { &mut warm } else { &mut cool };
            *sum = (sum.0 + most, sum.1 + 1);
        }
    }
    for b in 0..w.buildings.zone.len() as u32 {
        if let Some((_, site)) = w.building_info(b).and_then(|i| i.land) {
            assert_eq!(site & SITE_RIVER, 0);
            seaside += usize::from(site & SITE_SEA != 0);
        }
    }
    assert!(seaside > 5, "{seaside} homes by the sea");
    let mean = |(sum, days): (u32, u32)| f64::from(sum) / f64::from(days);
    assert!(warm.1 > 0 && cool.1 > 0);
    assert!(
        mean(warm) > 2.0 * mean(cool) && mean(warm) >= 2.0,
        "{warm:?} {cool:?}"
    );
}

/// Homes a kilometre inland: those with a car take it to the beach and park it.
#[test]
fn people_drive_to_a_beach_too_far_to_walk() {
    let (mut w, at) = seafront(62.0);
    street(
        &mut w,
        from_shore(at, 62.0, 0.0),
        from_shore(at, 1200.0, 0.0),
    );
    for back in [1000.0, 1100.0, 1200.0] {
        let ends = [-160.0, 160.0].map(|s| from_shore(at, back, s));
        street(&mut w, ends[0], ends[1]);
    }
    for side in [-160.0, 160.0] {
        // In two pieces: one long one may just miss the end of the street between them.
        for back in [1000.0, 1100.0] {
            let ends = [back, back + 100.0].map(|b| from_shore(at, b, side));
            street(&mut w, ends[0], ends[1]);
        }
    }
    for (back, side) in [(1050.0, -80.0), (1050.0, 80.0), (1150.0, 80.0)] {
        let (x, y) = from_shore(at, back, side);
        let zone = Zone::Townhouse;
        assert!(w.apply(Command::FillBlock { x, y, zone }));
    }
    assert!(w.apply(Command::SetFires { on: false }));
    assert!(w.apply(beach(from_shore(at, 10.0, 0.0))));
    let sand = w.parks.building[0];
    let (mut drove, mut parked) = (0, 0);
    let mut there = Vec::new();
    for _ in 0..120_000 {
        w.tick();
        let c = &w.citizens;
        there.resize(c.active.len(), false);
        for (i, was) in there.iter_mut().enumerate() {
            let now = c.active[i] && c.location[i] == sand && c.destination[i].is_none();
            if now && !*was && c.car_out[i] {
                drove += 1;
                parked += usize::from(w.parking.parked_at[i].is_some());
            }
            *was = now;
        }
    }
    assert!(
        drove > 5 && parked == drove,
        "{drove} drove, {parked} parked"
    );
}

/// The session on the coast in `replays/` lays its beach.
#[test]
fn the_recorded_beach_stands() {
    let log = include_str!("replays/scripted-coast.cmdlog");
    let w = sim::CommandLog::parse(log).unwrap().replay();
    assert_eq!(w.parks.ids().count(), 1);
    assert_eq!(w.parks.kind[0], ParkKind::Beach);
}
