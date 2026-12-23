use super::*;
use crate::agents::AgentState;
use crate::rng::Rng;
use crate::traffic::Track;
use crate::{Command, Config, Zone};

fn road(class: RoadClass) -> World {
    let mut net = RoadNetwork::default();
    net.add_node(0., 0.);
    net.add_node(180., 0.);
    net.add_road(0, 1, class);
    World::new(Config::default(), net, Rng::new(24))
}
fn add(x: f32) -> Command {
    Command::PlaceCrosswalk { x, y: 2. }
}
fn count(w: &World) -> usize {
    w.crosswalks.sites.len()
}
#[test]
fn siting_cost_reclassification_bulldoze_and_history() {
    let mut w = road(RoadClass::Street);
    let mut out = Vec::new();
    let money = w.money();
    assert_eq!(w.crosswalk_preview(80., 30.), [1.]);
    assert_eq!(w.crosswalk_preview(12., 0.)[0], 3.);
    assert!(!w.apply(add(12.)));
    assert_eq!(w.crosswalk_preview(90., 1.)[0], 0.);
    assert!(w.apply(add(90.)));
    assert_eq!(w.money().balance, money.balance - 100);
    assert_eq!(w.money().upkeep, money.upkeep + 1);
    assert_eq!(w.crosswalk_preview(100., 0.)[0], 5.);
    assert!(!w.apply(add(110.)));
    assert!(!w.apply(Command::PlaceStop {
        line: 0,
        x: 100.,
        y: -4.
    }));
    assert!(w.apply(Command::Undo));
    assert_eq!(count(&w), 0);
    assert_eq!(w.money().balance, money.balance);
    assert!(w.apply(Command::Redo));
    for class in [RoadClass::Main, RoadClass::BusLanes, RoadClass::OneWay] {
        assert!(w.apply(Command::SetRoadClass {
            x: 70.,
            y: 0.,
            class
        }));
        assert_eq!(count(&w), 1);
        assert_eq!(w.crosswalk_snapshot()[3], class.half_m());
    }
    assert_eq!(
        w.write_clearance(&[70., 0.], RoadClass::Pedestrian, &mut out),
        1
    );
    assert!(w.apply(Command::SetRoadClass {
        x: 70.,
        y: 0.,
        class: RoadClass::Pedestrian
    }));
    assert_eq!(count(&w), 0);
    assert_eq!(w.crosswalk_preview(90., 0.)[0], 2.);
    assert!(w.apply(Command::Undo));
    assert_eq!(count(&w), 1);
    for x in [90., 30.] {
        assert_eq!(
            w.write_bulldoze_losses(x, 0., &mut out),
            u32::from(x == 30.)
        );
        assert!(w.apply(Command::DeleteRoad { x, y: 0. }));
        assert_eq!(count(&w), 0);
        assert_eq!(w.roads.road_count(), usize::from(x == 90.));
        assert!(w.apply(Command::Undo));
        assert_eq!(count(&w), 1);
    }
}
#[test]
fn split_keeps_the_far_site_and_undo_restores_the_near_one() {
    let mut w = road(RoadClass::Street);
    for x in [60., 140.] {
        assert!(w.apply(add(x)));
    }
    let raw = [60., -80., 0., 60., 80., 0.];
    assert_eq!(
        w.write_clearance(&raw, RoadClass::Street, &mut Vec::new()),
        1
    );
    assert!(w.apply(w.draft_command(&raw, RoadClass::Street).unwrap()));
    assert_eq!(count(&w), 1);
    assert_eq!(w.crosswalk_snapshot()[0], 140.);
    assert!(w.apply(Command::Undo));
    assert_eq!(count(&w), 2);
    assert!(w.apply(Command::Redo));
    assert_eq!(count(&w), 1);
    let mut copy = World::load(&w.save().unwrap()).unwrap();
    assert_eq!(w.state_hash(), copy.state_hash());
    copy.crosswalks.sites[0].road = u32::MAX;
    assert!(World::load(&copy.save().unwrap()).is_err());
}
#[test]
fn every_track_stops_and_restarts_even_with_a_pending_call() {
    let mut w = road(RoadClass::BusLanes);
    assert!(w.apply(add(90.)));
    for _ in 0..150 {
        w.tick();
    }
    w.crosswalks.sites[0].light.press();
    let mut ids = Vec::new();
    for lane in 0..2 {
        for track in Track::of(&w.roads, lane) {
            let a = w.agents.push(w.roads.lane_from[lane as usize]);
            w.agents.dest[a as usize] = w.roads.lane_to[lane as usize];
            w.agents.path[a as usize] = vec![lane];
            w.traffic.enter(track, 12., a, &mut w.agents);
            w.settle_entered(a);
            ids.push(a as usize);
        }
    }
    for _ in 0..25 {
        w.tick();
        assert!(w.crosswalks.sites[0].light.green());
    }
    for _ in 0..85 {
        w.tick();
    }
    assert!(!w.crosswalks.sites[0].light.green());
    for &a in &ids {
        assert_eq!(w.agents.pos[a], 84.);
        assert_eq!(w.agents.speed[a], 0.);
    }
    w.crosswalks.sites[0].light.press();
    for _ in 0..140 {
        w.tick();
    }
    assert!(w.crosswalks.sites[0].light.green());
    for &a in &ids {
        assert!(w.agents.pos[a] > 84. || w.agents.state[a] != AgentState::Driving);
    }
    for _ in 0..160 {
        w.tick();
    }
    assert!(!w.crosswalks.sites[0].light.green());
}
#[test]
fn walkers_call_wait_and_cross_without_traffic_and_resume_after_load() {
    let mut w = World::new(
        Config {
            ignore_demand: true,
            ..Config::default()
        },
        RoadNetwork::generate_lattice(5, 4, 120.),
        Rng::new(24),
    );
    for x in [60., 180., 300., 420.] {
        for y in [60., 180., 300.] {
            assert!(w.apply(Command::FillBlock {
                x,
                y,
                zone: if y == 180. {
                    Zone::CommercialLow
                } else {
                    Zone::ResidentialLow
                }
            }));
        }
    }
    for x in [60., 180., 300., 420.] {
        for y in [0., 120., 240., 360.] {
            assert!(w.apply(Command::PlaceCrosswalk { x, y }));
        }
    }
    let mut seen = false;
    for _ in 0..10000 {
        w.tick();
        if w.crosswalks.walks.values().any(|_| true) {
            seen = true;
        }
        if w.crosswalks.sites.iter().any(|s| w.occupied(s.on)) {
            let mut copy = World::load(&w.save().unwrap()).unwrap();
            for _ in 0..500 {
                w.tick();
                copy.tick();
                for s in &w.crosswalks.sites {
                    if w.occupied(s.on) {
                        assert!(!s.light.green());
                        for lane in [2 * s.road, 2 * s.road + 1] {
                            let at = w.along(lane, s.at);
                            assert!(
                                w.traffic
                                    .cars(lane)
                                    .all(|a| (w.agents.pos[a as usize] - at).abs() >= 6.)
                            );
                        }
                    }
                }
            }
            assert_eq!(w.state_hash(), copy.state_hash());
            return;
        }
    }
    panic!("no crossing; planned: {seen}")
}
