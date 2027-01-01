//! One-way streets (ADR 0066).
use super::*;
use crate::agents::AgentState;
use crate::world::advice::Need;

/// `blocks` × `blocks` 120 m blocks of two-way streets in a town that can pay for anything.
fn town(blocks: u32) -> World {
    let mut w = World::new(
        Config {
            ignore_demand: true,
            ..Config::default()
        },
        RoadNetwork::generate_lattice(blocks + 1, blocks + 1, 120.0),
        Rng::new(5),
    );
    w.bikeless = true;
    w.treasury.balance = 10_000_000;
    w.sync_roads();
    w
}

fn draw(ax: f32, ay: f32, bx: f32, by: f32) -> Command {
    Command::BuildRoad {
        ax,
        ay,
        bx,
        by,
        class: RoadClass::OneWay,
    }
}

fn click(x: f32, y: f32) -> Command {
    Command::SetRoadClass {
        x,
        y,
        class: RoadClass::OneWay,
    }
}

/// Which way cars go on the road nearest a point: the unit vector.
fn way(w: &World, x: f32, y: f32) -> (f32, f32) {
    let road = crate::snap::bulldoze_target(&w.roads, x, y).unwrap();
    let open: Vec<_> = [2 * road, 2 * road + 1]
        .into_iter()
        .filter(|&l| w.roads.drives(l))
        .collect();
    assert_eq!(open.len(), 1, "one-way");
    let h = w.roads.lane_heading(open[0], 1.0);
    (h.cos().round(), h.sin().round())
}

fn node(w: &World, x: f32, y: f32) -> NodeId {
    w.roads.nearest_junction(x, y, 1.0).unwrap()
}

#[test]
fn cars_go_the_way_it_is_drawn_and_walkers_both_ways() {
    let mut w = town(1);
    assert!(
        w.apply(draw(120.0, 0.0, 0.0, 0.0)),
        "against how it is stored or not"
    );
    assert_eq!(way(&w, 60.0, 0.0), (-1.0, 0.0));
    let (a, b) = (node(&w, 0.0, 0.0), node(&w, 120.0, 0.0));
    let mut route = Vec::new();
    let find = &mut w.pathfinder;
    assert!(find.find(&w.roads, &[], None, b, a, &mut route));
    assert_eq!(route.len(), 1);
    assert!(find.find(&w.roads, &[], None, a, b, &mut route));
    assert_eq!(route.len(), 3, "round the block");
    assert!(find.find_walk(&w.roads, a, b, &mut route));
    assert_eq!(route.len(), 1);
}

#[test]
fn drawing_or_clicking_again_turns_it_round_for_free_and_undo_turns_it_back() {
    let mut w = town(1);
    assert!(w.apply(draw(0.0, 0.0, 120.0, 0.0)));
    assert_eq!(way(&w, 60.0, 0.0), (1.0, 0.0));
    let paid = w.treasury.balance;
    assert!(!w.apply(draw(0.0, 0.0, 120.0, 0.0)), "already that way");
    assert!(w.apply(draw(120.0, 0.0, 0.0, 0.0)));
    assert_eq!(way(&w, 60.0, 0.0), (-1.0, 0.0));
    assert!(w.apply(click(60.0, 0.0)));
    assert_eq!(way(&w, 60.0, 0.0), (1.0, 0.0));
    assert_eq!(w.treasury.balance, paid);
    assert!(w.apply(Command::Undo));
    assert_eq!(way(&w, 60.0, 0.0), (-1.0, 0.0));
    assert!(w.apply(Command::Redo));
    assert_eq!(way(&w, 60.0, 0.0), (1.0, 0.0));
}

#[test]
fn a_new_one_way_street_keeps_its_way_through_splits_joins_and_undo() {
    let mut w = town(1);
    assert!(w.apply(draw(300.0, 0.0, 300.0, 200.0)));
    assert!(w.apply(draw(300.0, 200.0, 300.0, 400.0)), "joins the first");
    assert_eq!(way(&w, 300.0, 300.0), (0.0, 1.0));
    let roads = w.roads.road_count();
    assert!(w.apply(draw(200.0, 100.0, 400.0, 100.0)), "crosses it");
    for y in [50.0, 300.0] {
        assert_eq!(way(&w, 300.0, y), (0.0, 1.0));
    }
    assert!(w.apply(Command::Undo));
    assert_eq!(w.roads.road_count(), roads);
    assert_eq!(way(&w, 300.0, 100.0), (0.0, 1.0));
    // Head-on streets stay two roads.
    assert!(w.apply(draw(300.0, 600.0, 300.0, 400.0)));
    assert_eq!(way(&w, 300.0, 500.0), (0.0, -1.0));
    assert_eq!(way(&w, 300.0, 200.0), (0.0, 1.0));
}

#[test]
fn a_village_cannot_build_one() {
    let mut w = World::empty(Config::default(), 20, 20);
    assert!(!w.apply(draw(0.0, 0.0, 200.0, 0.0)));
    assert!(!w.allows_road(RoadClass::OneWay));
}

/// Whether any car is on, or means to use, a lane closed to cars.
fn wrong_way(w: &World) -> bool {
    (0..w.agents.len()).any(|a| {
        matches!(
            w.agents.state[a],
            AgentState::Driving | AgentState::Entering
        ) && w.agents.path[a][w.agents.path_idx[a] as usize..]
            .iter()
            .any(|&l| !w.roads.drives(l))
    })
}

#[test]
fn turning_streets_one_way_under_traffic_leaves_nobody_going_the_wrong_way() {
    let mut w = town(4);
    w.apply(Command::SpawnAgents { count: 400 });
    for k in 0..40 {
        for _ in 0..100 {
            w.tick();
            assert!(!wrong_way(&w));
        }
        let (i, j) = ((k * 7 % 4) as f32, (k * 3 % 5) as f32);
        let (x, y) = (60.0 + 120.0 * i, 120.0 * j);
        let (x, y) = if k % 2 == 0 { (x, y) } else { (y, x) };
        assert!(w.apply(if k % 8 == 7 {
            Command::Undo
        } else {
            click(x, y)
        }));
    }
    let s = w.stats();
    assert!(s.trips_completed > 300, "{s:?}");
    // The same after a save as without one.
    let mut copy = World::load(&w.save().unwrap()).unwrap();
    for _ in 0..600 {
        w.tick();
        copy.tick();
    }
    assert_eq!(w.state_hash(), copy.state_hash());
}

#[test]
fn a_one_way_grid_can_be_driven_from_anywhere_to_anywhere() {
    for (cols, rows) in [(1, 1), (2, 2), (3, 2), (4, -5)] {
        let mut w = World::empty(Config::default(), 40, 40);
        w.apply(Command::UnlockAll);
        assert!(w.apply(Command::BuildGrid {
            ox: 0.0,
            oy: 0.0,
            ux: 1.0,
            uy: 0.0,
            cell: 80.0,
            cols,
            rows,
            class: RoadClass::OneWay,
            bend: false,
        }));
        let drive = w.roads.drive_components();
        let used =
            (0..w.roads.node_count() as NodeId).filter(|&n| !w.roads.out_lanes(n).is_empty());
        let parts: BTreeSet<_> = used.map(|n| drive[n as usize]).collect();
        assert_eq!(parts.len(), 1, "{cols} x {rows}");
    }
}

#[test]
fn a_street_that_strands_houses_is_built_with_a_warning() {
    let mut w = town(2);
    // A block of houses east of the lattice, with one road to it.
    for (ax, ay, bx, by) in [
        (240.0, 120.0, 360.0, 120.0),
        (360.0, 120.0, 480.0, 120.0),
        (480.0, 120.0, 480.0, 240.0),
        (480.0, 240.0, 360.0, 240.0),
        (360.0, 240.0, 360.0, 120.0),
    ] {
        assert!(w.apply(Command::BuildRoad {
            ax,
            ay,
            bx,
            by,
            class: RoadClass::Street,
        }));
    }
    assert!(w.apply(Command::FillBlock {
        x: 420.0,
        y: 180.0,
        zone: Zone::ResidentialLow,
    }));
    for _ in 0..3_000 {
        w.tick();
    }
    let signs = |w: &World| w.advice().into_iter().find(|a| a.need == Need::CarAccess);
    assert_eq!(signs(&w), None);
    let mut out = Vec::new();
    w.write_class_cut_off(300.0, 120.0, RoadClass::OneWay, &mut out);
    let warned = out[0] as u32;
    assert!(warned > 0 && out[1] >= 2.0, "{out:?}");
    w.write_draft_cut_off(
        &[240.0, 120.0, 0.0, 360.0, 120.0, 0.0],
        RoadClass::OneWay,
        &mut out,
    );
    assert_eq!(out[0] as u32, warned);
    assert!(w.apply(click(300.0, 120.0)), "allowed all the same");
    let sign = signs(&w).expect("a sign");
    assert!(sign.count >= warned && sign.at.unwrap().0 > 240.0);
    w.write_class_cut_off(60.0, 0.0, RoadClass::OneWay, &mut out);
    assert!(out.is_empty(), "round the block still works");
}

#[test]
fn both_lanes_carry_cars_the_same_way() {
    // 200 cars west to east over a crossing: a street has one lane for them, a one-way two.
    let through = |one_way: bool| {
        let mut w = crossroads(RoadClass::Street);
        (w.cfg.dwell_min_s, w.cfg.dwell_max_s) = (1e6, 1e6);
        w.treasury.balance = 1_000_000;
        if one_way {
            assert!(w.apply(draw(-100.0, 0.0, 100.0, 0.0)));
        }
        let cars: Vec<_> = (0..200)
            .map(|_| {
                let agent = w.agents.push(w.roads.lane_from[5]);
                let a = agent as usize;
                w.agents.dest[a] = w.roads.lane_to[0];
                w.agents.path[a] = vec![5, 0];
                w.agents.state[a] = AgentState::Entering;
                w.entering.push(agent);
                a
            })
            .collect();
        for _ in 0..2_000 {
            w.tick();
        }
        cars.iter()
            .filter(|&&a| w.agents.state[a] == AgentState::Parked)
            .count()
    };
    let (street, one_way) = (through(false), through(true));
    assert!(one_way as f32 > 1.7 * street as f32, "{street} {one_way}");
}

#[test]
fn nobody_stays_stuck_when_a_street_cuts_off_where_they_drove() {
    for back in [false, true] {
        let mut w = town(2);
        for (ax, ay, bx, by) in [
            (240.0, 120.0, 600.0, 120.0),
            (600.0, 120.0, 720.0, 120.0),
            (720.0, 120.0, 720.0, 240.0),
            (720.0, 240.0, 600.0, 240.0),
            (600.0, 240.0, 600.0, 120.0),
        ] {
            assert!(w.apply(Command::BuildRoad {
                ax,
                ay,
                bx,
                by,
                class: RoadClass::Street,
            }));
        }
        let fill = |x, y, zone| Command::FillBlock { x, y, zone };
        assert!(w.apply(fill(660.0, 180.0, Zone::IndustrialLow)));
        for (x, y) in [(60.0, 60.0), (60.0, 180.0), (180.0, 60.0)] {
            assert!(w.apply(fill(x, y, Zone::ResidentialLow)));
        }
        let day = |w: &mut World, days: f32| {
            for _ in 0..w.days_to_ticks(days) {
                w.tick();
            }
        };
        day(&mut w, 1.4);
        let commuters = |w: &World| {
            let c = &w.citizens;
            (0..c.active.len())
                .filter(|&i| c.active[i] && c.owns_car[i])
                .filter(|&i| {
                    c.job[i].is_some_and(|b| w.building_front(b).0 > 500.0)
                        && w.front_distance(w.home_building(i as u32), c.job[i].unwrap())
                            > c.walk_limit[i]
                })
                .count()
        };
        assert!(commuters(&w) > 3, "{}", commuters(&w));
        // At midday, with them at work, the road there turns one-way: in, or out.
        assert!(w.apply(click(400.0, 120.0)));
        if back {
            assert!(w.apply(click(400.0, 120.0)));
        }
        day(&mut w, 1.5);
        assert_eq!(commuters(&w), 0, "they looked for work elsewhere");
        let failed = w.totals.paths_failed;
        day(&mut w, 1.0);
        assert!(w.totals.paths_failed - failed < 20, "nobody keeps trying");
    }
}

#[test]
fn a_street_turned_one_way_right_after_loading_plays_out_the_same() {
    let mut w = small_world(1);
    w.spawn_agents(3_000);
    let mut rng = Rng::new(4);
    for _ in 0..6 {
        for _ in 0..200 {
            w.tick();
        }
        let mut loaded = World::load(&w.save().unwrap()).unwrap();
        let streets: Vec<_> = (w.roads.active_roads())
            .filter(|&r| w.roads.road_class(r) == RoadClass::Street)
            .collect();
        let road = streets[rng.below(streets.len() as u32) as usize];
        let (x, y) = w.roads.lane_point(2 * road, 40.0, 0.0);
        assert!(w.apply(click(x, y)) && loaded.apply(click(x, y)));
        for _ in 0..300 {
            w.tick();
            loaded.tick();
        }
        assert_eq!(loaded.state_hash(), w.state_hash());
    }
}
