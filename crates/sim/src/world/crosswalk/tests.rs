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
    w.write_clearance(&[70., 0.], RoadClass::Pedestrian, &mut out);
    assert_eq!(out, [1., 1., 90., 0.]);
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
        w.write_bulldoze_losses(x, 0., &mut out);
        assert_eq!(out, [1., 1., 90., 0.]);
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
    let mut out = Vec::new();
    w.write_clearance(&raw, RoadClass::Street, &mut out);
    assert_eq!(out, [1., 1., 60., 0.]);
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
fn walking_town() -> World {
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
    w
}

mod refits;

#[test]
fn exact_spacing_tolerates_rounding_in_the_projection() {
    let mut w = road(RoadClass::Main);
    for x in [54., 84., 114., 144.] {
        assert!(w.apply(add(x)), "{x}");
    }
    assert!(!w.apply(add(24.1)));
}

#[test]
fn zoning_never_cuts_an_alley_through_a_crosswalk() {
    let mut w = World::empty(Config::default(), 12, 12);
    assert!(w.apply(Command::UnlockAll));
    let corners = [(0., 0.), (300., 0.), (300., 240.), (0., 240.), (0., 0.)];
    for pair in corners.windows(2) {
        let (ax, ay) = pair[0];
        let (bx, by) = pair[1];
        assert!(w.apply(Command::BuildRoad {
            ax,
            ay,
            bx,
            by,
            class: RoadClass::Street
        }));
    }
    let path = vec![(120., 110.)];
    let pick = crate::Pick::Block;
    let zone = Zone::ResidentialLow;
    let mut out = Vec::new();
    w.write_zone_preview(pick, &path, zone, &mut out);
    assert!(out[4] > 0.);
    assert!(w.apply(add(150.)));
    w.write_zone_preview(pick, &path, zone, &mut out);
    for p in out[out.len() - out[4] as usize..].chunks_exact(2) {
        assert!(dist((150., 0.), (p[0], p[1])) >= 23.);
    }
    assert!(w.apply(Command::ZoneSweep { pick, path, zone }));
    assert_eq!(count(&w), 1);
    assert!(w.apply(Command::Undo));
    assert_eq!(count(&w), 1);
}

#[test]
fn walkers_call_wait_and_cross_without_traffic_and_resume_after_load() {
    let mut w = walking_town();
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

#[test]
fn buses_serve_their_stops_and_cross_despite_continuous_calls() {
    let mut w = road(RoadClass::BusLanes);
    for x in [35., 145.] {
        assert!(w.apply(Command::PlaceStop { line: 0, x, y: -6. }));
    }
    assert_eq!(w.crosswalk_preview(40., 0.)[0], 6.);
    assert!(w.apply(add(90.)));
    let mut stopped = None;
    for _ in 0..2000 {
        w.crosswalks.sites[0].light.press();
        w.tick();
        let s = &w.crosswalks.sites[0];
        for lane in [0, 1] {
            for a in w.traffic.cars(lane).filter(|&a| w.transit.is_bus(a)) {
                let pos = w.agents.pos[a as usize];
                if s.light.walk() {
                    assert!((pos - 90.).abs() >= 6.);
                }
                if !s.light.green() && pos == 84. {
                    stopped = Some((a, lane));
                }
                if stopped == Some((a, lane)) && pos > 96. {
                    return;
                }
            }
        }
    }
    panic!("bus failed to stop and go: {stopped:?}");
}

#[test]
fn queue_at_an_upstream_junction_runs_again_under_continuous_calls() {
    let mut net = RoadNetwork::default();
    for (x, y) in [(-120., 0.), (0., 0.), (120., 0.), (0., 120.)] {
        net.add_node(x, y);
    }
    for (a, b) in [(0, 1), (1, 2), (1, 3)] {
        net.add_road(a, b, RoadClass::Street);
    }
    let mut w = World::new(Config::default(), net, Rng::new(24));
    assert!(w.apply(add(24.)));
    for _ in 0..150 {
        w.tick();
    }
    let mut ids = vec![];
    for i in 0..12 {
        let id = w.agents.push(0);
        ids.push(id);
        w.agents.dest[id as usize] = 2;
        w.agents.path[id as usize] = vec![0, 2];
        w.traffic.enter(
            Track::of(&w.roads, 0).next().unwrap(),
            104. - 7. * i as f32,
            id,
            &mut w.agents,
        );
        w.settle_entered(id);
    }
    let mut jam = false;
    for _ in 0..1000 {
        w.crosswalks.sites[0].light.press();
        w.tick();
        if w.crosswalks.sites[0].light.walk() {
            for id in w.traffic.cars(2) {
                let p = w.agents.pos[id as usize];
                assert!((p - 24.).abs() >= 6.);
                jam |= p == 18. && w.traffic.cars(0).next().is_some();
            }
        }
        if jam
            && ids.iter().all(|&id| {
                w.agents.state[id as usize] != AgentState::Driving
                    || w.agents.lane[id as usize] > 2
                    || w.agents.lane[id as usize] == 2 && w.agents.pos[id as usize] > 30.
            })
        {
            return;
        }
    }
    panic!("traffic did not recover: jam={jam}");
}

#[test]
fn bikes_stop_and_a_siren_can_only_pass_before_the_walk_invitation() {
    let mut w = road(RoadClass::BikeLanes);
    assert!(w.apply(add(90.)));
    w.crosswalks.sites[0].light.press();
    for _ in 0..149 {
        w.tick();
    }
    let truck = w.agents.push(0);
    w.fire.mark_truck(truck);
    w.agents.path[truck as usize] = vec![0];
    w.traffic.enter(
        Track::of(&w.roads, 0).next().unwrap(),
        70.,
        truck,
        &mut w.agents,
    );
    for _ in 0..2 {
        w.tick_crosswalks();
        if !w.crosswalks.sites[0].light.green() {
            break;
        }
    }
    assert!(!w.crosswalks.sites[0].light.green());
    assert!(!w.traffic.at_crosswalk(truck));
    w.tick_crosswalks();
    assert!(w.crosswalks.sites[0].light.walk());
    assert!(w.traffic.at_crosswalk(truck));
    let bike = w.agents.push(0);
    let a = bike as usize;
    w.agents.lane[a] = 0;
    w.agents.path[a] = vec![0];
    w.agents.pos[a] = 90.;
    w.agents.walk_end[a] = 170.;
    w.bike_entry(bike);
    assert_eq!(w.agents.pos[a], 86.);
    assert!(w.midblock(bike, 4., true));
    assert_eq!(w.agents.speed[a], 0.);
}

#[test]
fn a_bend_keeps_the_site_across_a_change_to_an_asymmetric_design() {
    let mut net = RoadNetwork::default();
    net.add_node(0., 0.);
    net.add_node(180., 0.);
    net.add_curve(0, 1, (90., 100.), RoadClass::Street);
    let mut w = World::new(Config::default(), net, Rng::new(24));
    let layout =
        crate::road::Layout::from_flat(true, &[0, 1, 30, 4, 0, 10, 0, 0, 30, 1, 0, 30]).unwrap();
    assert!(w.apply(Command::DefineRoad { layout }));
    let class = w.class_of(16).unwrap();
    let (x, y) = w.roads.lane_point(0, 60., 0.);
    assert!(w.apply(Command::PlaceCrosswalk { x, y }));
    let before = w.crosswalk_snapshot();
    assert!(before[2].abs() > 0.1);
    assert!(w.apply(Command::SetRoadClass { x, y, class }));
    let after = w.crosswalk_snapshot();
    assert_eq!(before[..3], after[..3]);
    assert_eq!(after[3], class.half_m());
    assert!(w.apply(Command::Undo));
    assert_eq!(w.crosswalk_snapshot(), before);
}

#[test]
fn use_both_sides_for_a_school_park_and_bus_stops_and_bound_the_extra_walk() {
    use crate::world::{ParkKind, SchoolKind};
    let mut w = road(RoadClass::Street);
    assert!(w.apply(Command::PlaceSchool {
        kind: SchoolKind::Primary,
        x: 50.,
        y: 18.
    }));
    assert!(w.apply(Command::PlacePark {
        kind: ParkKind::Pocket,
        x: 130.,
        y: -12.
    }));
    for (line, x, y) in [(0, 110., -5.), (1, 130., 5.)] {
        assert!(w.apply(Command::PlaceStop { line, x, y }));
    }
    assert!(w.apply(add(90.)));
    let (from, to) = (w.schools.building[0], w.parks.building[0]);
    let id = w.agents.push(0);
    let a = id as usize;
    w.agents.path[a] = vec![0];
    w.agents.pos[a] = 50.;
    w.agents.walk_end[a] = 130.;
    w.plan_sides(
        id,
        w.stands_at(from, None),
        w.stands_at(to, None),
        None,
        None,
    );
    assert!(w.crosswalks.walks.contains_key(&id));
    w.plan_sides(
        id,
        w.stands_at(from, None),
        w.stands_at(to, Some(0)),
        None,
        Some(0),
    );
    assert!(w.crosswalks.walks.contains_key(&id));
    w.plan_sides(
        id,
        w.stands_at(from, None),
        w.stands_at(to, Some(1)),
        None,
        Some(1),
    );
    assert!(!w.crosswalks.walks.contains_key(&id));
    // A walk that would need to double back 40 m each way keeps implicit door access.
    w.agents.pos[a] = 130.;
    w.agents.walk_end[a] = 135.;
    w.plan_sides(
        id,
        w.stands_at(from, Some(1)),
        w.stands_at(to, None),
        Some(1),
        None,
    );
    assert!(!w.crosswalks.walks.contains_key(&id));
}

#[test]
fn a_save_with_a_bad_light_on_a_later_stage_is_refused() {
    let mut w = road(RoadClass::Street);
    w.apply(Command::UnlockAll);
    let strips = [[0, 1, 32], [4, 0, 20], [0, 0, 32]];
    let layout = crate::road::Layout::from_flat(false, strips.as_flattened()).unwrap();
    assert!(w.apply(Command::DefineRoad { layout }));
    let class = w.class_of(crate::road::CUSTOM_CODE).unwrap();
    assert!(w.apply(Command::SetRoadClass {
        x: 90.,
        y: 0.,
        class
    }));
    assert!(w.apply(add(90.)));
    assert!(World::load(&w.save().unwrap()).is_ok());
    w.crosswalks.sites[0].more[0].spoil();
    assert!(World::load(&w.save().unwrap()).is_err());
}
