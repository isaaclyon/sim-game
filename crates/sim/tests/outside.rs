//! The road from outside (ADR 0104): new towns have it, and people come and go by it.

use sim::land::MapKind;
use sim::road::RoadClass;
use sim::world::Errand;
use sim::zone::{Pick, Zone};
use sim::{Command, Config, World};

/// A flat map with a road across it, and one with a road that ends near the middle.
const ACROSS: u64 = 1;
const IN: u64 = 3;

fn town(seed: u64) -> World {
    let cfg = Config {
        seed,
        ..Config::default()
    };
    let mut w = World::on_map(MapKind::Flat, cfg, 60, 60).with_outside_road();
    w.add_funds_for_bench(10_000_000);
    w
}

/// The suggested first street, with a loop of streets at its end and homes around that.
/// `link` false leaves out the first street.
fn settle(w: &mut World, link: bool) -> [f32; 4] {
    let mut s = Vec::new();
    w.write_first_street(&mut s);
    let [ax, ay, bx, by] = s[..] else {
        panic!("no first street")
    };
    if link {
        assert!(build(w, ax, ay, bx, by));
    }
    let len = (bx - ax).hypot(by - ay);
    let (ux, uy) = ((bx - ax) / len, (by - ay) / len);
    assert!(w.apply(Command::BuildGrid {
        ox: bx,
        oy: by,
        ux,
        uy,
        cell: 80.0,
        cols: 3,
        rows: 3,
        class: RoadClass::Street,
        bend: false,
    }));
    let at = |u: f32, v: f32| (bx + ux * u - uy * v, by + uy * u + ux * v);
    for (k, zone) in [
        Zone::ResidentialLow,
        Zone::CommercialLow,
        Zone::ResidentialLow,
    ]
    .into_iter()
    .enumerate()
    {
        let v = 40.0 + 80.0 * k as f32;
        assert!(w.apply(Command::ZoneSweep {
            pick: Pick::Block,
            path: vec![at(40.0, v), at(120.0, v), at(200.0, v)],
            zone,
        }));
    }
    [ax, ay, bx, by]
}

fn build(w: &mut World, ax: f32, ay: f32, bx: f32, by: f32) -> bool {
    w.apply(Command::BuildRoad {
        ax,
        ay,
        bx,
        by,
        class: RoadClass::Street,
    })
}

fn centre(w: &World, b: u32) -> (f32, f32) {
    let ring = w.buildings.footprint(b);
    let n = ring.len() as f32;
    let sum = ring.iter().fold((0.0, 0.0), |s, p| (s.0 + p.0, s.1 + p.1));
    (sum.0 / n, sum.1 / n)
}

fn run(w: &mut World, seconds: u32) {
    for _ in 0..seconds * 10 {
        w.tick();
    }
}

fn on(w: &World, errand: impl Fn(Errand) -> bool) -> usize {
    (0..w.agents.len() as u32)
        .filter_map(|a| w.outsider_info(a))
        .filter(|i| errand(i.errand))
        .count()
}

fn coming(w: &World) -> usize {
    on(w, |e| matches!(e, Errand::MovingIn(_)))
}

fn needs_road(w: &World) -> bool {
    (w.advice().iter()).any(|a| a.need == sim::world::Need::RoadOutside)
}

#[test]
fn every_new_town_has_a_road_past_the_edge() {
    for kind in MapKind::ALL {
        for seed in 1..=3 {
            let cfg = Config {
                seed,
                ..Config::default()
            };
            let w = World::on_map(kind, cfg, 60, 60).with_outside_road();
            assert!(w.outside_gates() > 0, "{kind:?} {seed}");
            let [x0, y0, x1, y1] = w.bounds();
            let ends = (0..w.roads.node_count() as u32)
                .filter(|&n| w.roads.out_lanes(n).len() == 1)
                .map(|n| (w.roads.node_x[n as usize], w.roads.node_y[n as usize]));
            let out = ends
                .filter(|&(x, y)| x < x0 || x > x1 || y < y0 || y > y1)
                .count();
            assert_eq!(out, w.outside_gates(), "{kind:?} {seed}");
        }
    }
    assert_eq!(town(ACROSS).outside_gates(), 2);
    assert_eq!(town(IN).outside_gates(), 1);
}

#[test]
fn it_costs_nothing_and_nobody_can_remove_or_change_it() {
    let mut w = town(ACROSS);
    assert_eq!(w.money().upkeep, 0);
    let mut s = Vec::new();
    w.write_first_street(&mut s);
    let version = w.roads.version;
    let (x, y) = (s[0], s[1]);
    assert!(!w.apply(Command::DeleteRoad { x, y }));
    assert!(!w.apply(Command::SetRoadClass {
        x,
        y,
        class: RoadClass::Street
    }));
    assert_eq!(w.roads.version, version);
}

#[test]
fn a_street_onto_it_is_undone_without_harm() {
    let mut w = town(ACROSS);
    let mut s = Vec::new();
    w.write_first_street(&mut s);
    assert!(build(&mut w, s[0], s[1], s[2], s[3]));
    assert!(w.apply(Command::Undo));
    assert!(w.apply(Command::Redo));
    assert!(w.apply(Command::Undo));
    let left: Vec<_> = w
        .roads
        .active_roads()
        .map(|r| w.roads.road_class(r))
        .collect();
    assert!(!left.is_empty() && left.iter().all(|&c| c == RoadClass::Outside));
    run(&mut w, 120);
    assert!(on(&w, |e| e == Errand::PassingThrough) > 0);
}

#[test]
fn people_move_in_by_car_and_only_once_the_town_is_linked() {
    for seed in [ACROSS, IN] {
        let mut w = town(seed);
        let [ax, ay, bx, by] = settle(&mut w, false);
        run(&mut w, 240);
        assert!(w.buildings.active_buildings().count() > 5);
        assert_eq!((w.stats().population, coming(&w)), (0, 0));
        assert!(needs_road(&w));
        assert!(build(&mut w, ax, ay, bx, by));
        let mut waited = 0;
        while w.stats().population == 0 {
            run(&mut w, 1);
            waited += 1;
            assert!(waited < 600, "nobody came");
        }
        assert!(waited < 90, "they came in {waited} s");
        assert!(coming(&w) > 0 && !needs_road(&w));
        run(&mut w, 600);
        assert!(w.stats().population > 60, "{}", w.stats().population);
    }
}

#[test]
fn cutting_the_link_turns_families_back_and_keeps_homes_open() {
    let mut w = town(ACROSS);
    let [ax, ay, bx, by] = settle(&mut w, true);
    run(&mut w, 150);
    assert!(coming(&w) > 0);
    let (x, y) = ((ax + bx) / 2.0, (ay + by) / 2.0);
    assert!(w.apply(Command::DeleteRoad { x, y }));
    run(&mut w, 200);
    let people = w.stats().population;
    assert_eq!(coming(&w), 0);
    run(&mut w, 60);
    assert!(w.stats().population <= people + 3, "only births");
    assert!(needs_road(&w));
    assert!(build(&mut w, ax, ay, bx, by));
    run(&mut w, 600);
    assert!(w.stats().population > people + 20);
}

#[test]
fn a_home_pulled_down_on_the_way_loses_nobody() {
    let mut w = town(ACROSS);
    let [.., bx, by] = settle(&mut w, true);
    run(&mut w, 150);
    assert!(coming(&w) > 0);
    for b in w.buildings.active_buildings().collect::<Vec<_>>() {
        let (x, y) = centre(&w, b);
        w.apply(Command::DeleteRoad { x, y });
    }
    let (x, y) = (bx, by);
    w.apply(Command::ZoneSweep {
        pick: Pick::Area,
        path: vec![(x - 400.0, y - 400.0), (x + 400.0, y + 400.0)],
        zone: Zone::None,
    });
    run(&mut w, 600);
    assert_eq!(coming(&w), 0);
    let bytes = w.save().unwrap();
    World::load(&bytes).expect("consistent");
}

#[test]
fn people_who_leave_drive_out_and_are_gone() {
    let mut w = town(ACROSS);
    settle(&mut w, true);
    run(&mut w, 700);
    let people = w.stats().population;
    assert!(people > 40);
    for b in w.buildings.active_buildings().collect::<Vec<_>>() {
        let (x, y) = centre(&w, b);
        w.apply(Command::DeleteRoad { x, y });
    }
    run(&mut w, 20);
    assert!(w.stats().population < people);
    let leaving = on(&w, |e| e == Errand::MovingOut);
    assert!(leaving > 0);
}

#[test]
fn through_traffic_keeps_to_its_road() {
    let mut w = town(ACROSS);
    settle(&mut w, true);
    let mut seen = 0;
    for _ in 0..400 {
        run(&mut w, 1);
        for a in 0..w.agents.len() as u32 {
            if (w.outsider_info(a)).is_some_and(|i| i.errand == Errand::PassingThrough) {
                seen += 1;
                for &l in &w.agents.path[a as usize] {
                    assert_eq!(w.roads.lane_class(l), RoadClass::Outside);
                }
            }
        }
    }
    assert!(seen > 0);
    // Where it ends in town, people come to look and are gone again.
    let mut w = town(IN);
    run(&mut w, 900);
    assert_eq!(on(&w, |_| true), on(&w, |e| e == Errand::Looking));
    assert!((5..60).contains(&on(&w, |_| true)));
}

/// Where each car on the road from outside is, and what for; None for any other.
fn on_the_highway(w: &World) -> Vec<Option<(f32, f32, Errand)>> {
    let mut agents = Vec::new();
    w.write_agent_snapshot(&mut agents);
    let (cars, _) = agents.as_chunks::<5>();
    (cars.iter().enumerate())
        .map(|(a, car)| {
            let errand = w.outsider_info(a as u32)?.errand;
            let outside = w.roads.lane_class(w.agents.lane[a]) == RoadClass::Outside;
            (car[3] >= 0.0 && outside).then_some((car[0], car[1], errand))
        })
        .collect()
}

#[test]
fn nobody_appears_or_vanishes_on_the_open_road() {
    for seed in [ACROSS, IN] {
        let mut w = town(seed);
        let mut before = on_the_highway(&w);
        assert!(before.iter().flatten().count() > 4, "cars to start with");
        let [ax, ay, bx, by] = settle(&mut w, true);
        let [x0, y0, x1, y1] = w.bounds();
        let (mx, my) = ((ax + bx) / 2.0, (ay + by) / 2.0);
        for t in 0..6000 {
            // The street is taken away and put back under the traffic now and then.
            match t % 1500 {
                1000 => assert!(w.apply(Command::DeleteRoad { x: mx, y: my })),
                1200 => assert!(w.apply(Command::Undo)),
                _ => {}
            }
            w.tick();
            let now = on_the_highway(&w);
            for (a, &is) in now.iter().enumerate() {
                let was = before.get(a).copied().flatten();
                if let (Some((x, y, _)), Some((x0, y0, errand))) = (is, was) {
                    let far = (x - x0).hypot(y - y0);
                    assert!(
                        far < 5.0,
                        "seed {seed}, tick {t}: car {a}, {errand:?}, jumps {far} m"
                    );
                }
                let ((Some((x, y, errand)), None) | (None, Some((x, y, errand)))) = (is, was)
                else {
                    continue;
                };
                let off = x < x0 || x > x1 || y < y0 || y > y1;
                let street = (x - ax).hypot(y - ay) < 40.0;
                assert!(
                    off || street,
                    "seed {seed}, tick {t}: car {a}, {errand:?}, at {x}, {y}"
                );
            }
            before = now;
        }
    }
}

#[test]
fn a_save_on_the_way_carries_on_the_same() {
    let mut w = town(ACROSS);
    settle(&mut w, true);
    run(&mut w, 170);
    assert!(coming(&w) > 0);
    let mut back = World::load(&w.save().unwrap()).unwrap();
    assert_eq!(back.state_hash(), w.state_hash());
    run(&mut w, 200);
    run(&mut back, 200);
    assert_eq!(back.state_hash(), w.state_hash());
    assert!(w.stats().population > 0);
}

/// Any home a car can drive to from outside gets its family in bounded time, however far off it is
/// and however few wait with it.
#[test]
fn every_linked_home_fills_in_time() {
    for seed in [ACROSS, IN, 2] {
        for far in [0.0, 1600.0, 2400.0, 3200.0, 4000.0] {
            let mut w = town(seed);
            let mut s = Vec::new();
            w.write_first_street(&mut s);
            let [ax, ay, bx, by] = s[..] else {
                panic!("no first street")
            };
            let len = (bx - ax).hypot(by - ay);
            let (ux, uy) = ((bx - ax) / len, (by - ay) / len);
            assert!(build(&mut w, ax, ay, bx, by));
            let (mut x, mut y) = (bx, by);
            if far > 0.0 {
                (x, y) = (bx + ux * far, by + uy * far);
                assert!(build(&mut w, bx, by, x, y));
            }
            assert!(w.apply(Command::BuildGrid {
                ox: x,
                oy: y,
                ux,
                uy,
                cell: 80.0,
                cols: 1,
                rows: 1,
                class: RoadClass::Street,
                bend: false,
            }));
            let (px, py) = (x + (ux - uy) * 40.0, y + (uy + ux) * 40.0);
            assert!(w.apply(Command::ZoneSweep {
                pick: Pick::Block,
                path: vec![(px, py)],
                zone: Zone::ResidentialLow,
            }));
            let mut since: Vec<Option<u64>> = Vec::new();
            for _ in 0..9000 {
                w.tick();
                let now = w.tick_count();
                since.resize(w.homes.building.len(), None);
                for (h, since) in since.iter_mut().enumerate() {
                    let waits = w.homes.household[h].is_none()
                        && w.buildings.active[w.homes.building[h] as usize];
                    *since = waits.then(|| since.unwrap_or(now));
                    let waited = since.map_or(0, |t| (now - t) / 10);
                    assert!(waited < 850, "seed {seed}, {far} m off: home {h} waits");
                }
            }
            assert!(w.stats().population > 0, "seed {seed}, {far} m off");
        }
    }
}

#[test]
fn stops_and_crosswalks_stay_on_the_map() {
    let mut w = town(ACROSS);
    let (x, y) = {
        let [x0, y0, x1, y1] = w.bounds();
        (w.roads.active_roads())
            .filter(|&r| w.roads.road_class(r) == RoadClass::Outside)
            .map(|r| {
                w.roads
                    .lane_point(2 * r, w.roads.lane_len[2 * r as usize] / 2.0, 0.0)
            })
            .find(|p| p.0 < x0 || p.0 > x1 || p.1 < y0 || p.1 > y1)
            .expect("a stretch past the map")
    };
    assert_eq!(w.crosswalk_preview(x, y)[0], 8.0);
    assert!(!w.apply(Command::PlaceCrosswalk { x, y }));
    assert!(!w.apply(Command::StartLoop { line: 0, x, y }));
}

#[test]
fn the_highway_cannot_be_refitted_into_another_road() {
    let mut w = town(ACROSS);
    let before = w.state_hash();
    for (from, to) in [
        (RoadClass::Outside, RoadClass::Street),
        (RoadClass::Outside, RoadClass::Main),
        (RoadClass::Street, RoadClass::Outside),
    ] {
        assert!(
            !w.apply(Command::RefitRoads { from, to }),
            "{from:?} {to:?}"
        );
    }
    assert_eq!(w.state_hash(), before);
}

#[test]
fn the_highway_stays_near_the_edge_of_the_map() {
    for kind in MapKind::ALL {
        for seed in 1..=3 {
            let cfg = Config {
                seed,
                ..Config::default()
            };
            let w = World::on_map(kind, cfg, 60, 60).with_outside_road();
            let [x0, y0, x1, y1] = w.bounds();
            let middle = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
            let half = (x1 - x0).min(y1 - y0) / 2.0;
            let nearest = (w.roads.active_roads())
                .filter(|&r| w.roads.road_class(r) == RoadClass::Outside)
                .flat_map(|r| {
                    let len = w.roads.lane_len[2 * r as usize];
                    let roads = &w.roads;
                    (0..=16).map(move |k| roads.lane_point(2 * r, len * k as f32 / 16.0, 0.0))
                })
                .map(|(x, y)| (x - middle.0).hypot(y - middle.1))
                .fold(f32::INFINITY, f32::min);
            assert!(
                nearest > 0.45 * half,
                "{kind:?} seed {seed}: highway intrudes to {nearest:.0} m from middle (half {half:.0} m)"
            );
        }
    }
}

/// The first houses take a minute to build (ADR 0117), so a new town is not empty for long.
#[test]
fn the_first_people_come_soon_though_houses_take_time() {
    let mut w = town(3).with_construction();
    settle(&mut w, true);
    run(&mut w, 300);
    assert!(w.stats().population > 0);
}
