use super::*;
use crate::road::RoadClass;

#[test]
fn prefers_faster_route() {
    // 0 ── 1 ── 2 on streets, plus a longer but faster main road 0 ── 3 ── 2.
    let mut net = RoadNetwork::default();
    let n0 = net.add_node(0.0, 0.0);
    let n1 = net.add_node(100.0, 0.0);
    let n2 = net.add_node(200.0, 0.0);
    let n3 = net.add_node(100.0, 40.0);
    net.add_road(n0, n1, RoadClass::Street);
    net.add_road(n1, n2, RoadClass::Street);
    net.add_road(n0, n3, RoadClass::Main);
    net.add_road(n3, n2, RoadClass::Main);
    net.rebuild_adjacency();

    let mut pf = Pathfinder::default();
    let mut path = Vec::new();
    // Route noise is small: no driver's taste outweighs a road that is clearly faster.
    for driver in [None].into_iter().chain((0..40).map(Some)) {
        assert!(pf.find(&net, &[], driver, n0, n2, &mut path));
        let visited: Vec<_> = path.iter().map(|&l| net.lane_to[l as usize]).collect();
        assert_eq!(visited, vec![n3, n2], "driver {driver:?}");
    }
}

#[test]
fn unreachable_returns_false() {
    let mut net = RoadNetwork::default();
    let a = net.add_node(0.0, 0.0);
    let b = net.add_node(10.0, 0.0);
    let c = net.add_node(50.0, 0.0);
    net.add_road(a, b, RoadClass::Street);
    net.rebuild_adjacency();
    let mut path = Vec::new();
    assert!(!Pathfinder::default().find(&net, &[], None, a, c, &mut path));
}

/// Street grid 100 m apart, `cols` wide and `rows` high, with row `main_row` (if any) a
/// main road. Node id is `row * cols + col`.
fn town(cols: u32, rows: u32, main_row: Option<u32>) -> RoadNetwork {
    let mut net = RoadNetwork::default();
    for r in 0..rows {
        for c in 0..cols {
            net.add_node(c as f32 * 100.0, r as f32 * 100.0);
        }
    }
    for r in 0..rows {
        for c in 0..cols {
            let n = r * cols + c;
            if c + 1 < cols {
                let class = if main_row == Some(r) {
                    RoadClass::Main
                } else {
                    RoadClass::Street
                };
                net.add_road(n, n + 1, class);
            }
            if r + 1 < rows {
                net.add_road(n, n + cols, RoadClass::Street);
            }
        }
    }
    net.rebuild_adjacency();
    net
}

#[test]
fn a_long_route_does_not_keep_twice_the_space_and_the_next_search_reuses_it() {
    let net = town(130, 1, None);
    let mut pf = Pathfinder::default();
    let mut path = Vec::new();
    assert!(pf.find(&net, &[], None, 0, 129, &mut path));
    assert_eq!(path.len(), 129);
    let capacity = path.capacity();
    assert!(
        capacity < 256,
        "a city full of long trips kept {capacity} lanes per car"
    );
    assert!(pf.find(&net, &[], None, 2, 0, &mut path));
    assert_eq!(path, [3, 1]);
    assert_eq!(path.capacity(), capacity);
    assert!(pf.find(&net, &[], None, 4, 4, &mut path));
    assert!(path.is_empty());
}

#[test]
fn drivers_spread_over_equally_good_routes() {
    // Corner to corner across a street grid: many routes tie on free-flow time.
    let net = town(6, 6, None);
    let mut pf = Pathfinder::default();
    let mut path = Vec::new();
    let mut routes = Vec::new();
    for driver in 0..40 {
        assert!(pf.find(&net, &[], Some(driver), 0, 35, &mut path));
        assert_eq!(path.len(), 10, "noise never adds a detour on a plain grid");
        let again = path.clone();
        assert!(pf.find(&net, &[], Some(driver), 0, 35, &mut path));
        assert_eq!(path, again, "a driver keeps their route");
        routes.push(again);
    }
    routes.sort();
    routes.dedup();
    assert!(routes.len() >= 10, "{} distinct routes", routes.len());
}

fn classes(net: &RoadNetwork, path: &[LaneId]) -> Vec<RoadClass> {
    path.iter().map(|&l| net.lane_class(l)).collect()
}

#[test]
fn long_trips_ride_the_main_road() {
    // 2 km along the bottom row. Straight on by street is quicker in free-flow time than
    // the main road 400 m away, but drivers on long trips head for the main road anyway.
    let net = town(21, 5, Some(4));
    let mut pf = Pathfinder::default();
    let mut path = Vec::new();
    assert!(pf.find(&net, &[], None, 0, 20, &mut path));
    let cls = classes(&net, &path);
    assert_eq!(cls[0], RoadClass::Street, "a local street to reach it");
    assert_eq!(
        *cls.last().unwrap(),
        RoadClass::Street,
        "leaves it near the end"
    );
    let on_main = cls.iter().filter(|&&c| c == RoadClass::Main).count();
    assert!(on_main >= 10, "rides it for the middle: {cls:?}");
    // Off the main road only near either end of the trip.
    let (start, end) = (0.0, 2000.0);
    for &lane in &path {
        let n = net.lane_from[lane as usize] as usize;
        let x = net.node_x[n];
        let near = (x - start).abs() <= MAIN_ROAD_REACH || (x - end).abs() <= MAIN_ROAD_REACH;
        assert!(near || net.lane_class(lane) == RoadClass::Main, "{x} m");
    }
}

#[test]
fn short_trips_stay_on_local_streets() {
    let net = town(21, 5, Some(4));
    let mut path = Vec::new();
    assert!(Pathfinder::default().find(&net, &[], None, 0, 4, &mut path));
    assert_eq!(path.len(), 4);
    assert!(classes(&net, &path).iter().all(|&c| c == RoadClass::Street));
}

#[test]
fn trips_far_from_any_main_road_still_find_a_route() {
    // The main road is 1.2 km away, out of reach of both ends, so the main-road search
    // fails and the trip falls back to streets.
    let net = town(21, 13, Some(12));
    let mut path = Vec::new();
    assert!(Pathfinder::default().find(&net, &[], None, 0, 20, &mut path));
    assert_eq!(path.len(), 20);
    assert!(classes(&net, &path).iter().all(|&c| c == RoadClass::Street));
}

/// 3x3 street grid, 100 m apart. Node id is `row * 3 + col`.
fn grid() -> RoadNetwork {
    let mut net = RoadNetwork::default();
    for r in 0..3 {
        for c in 0..3 {
            net.add_node(c as f32 * 100.0, r as f32 * 100.0);
        }
    }
    for r in 0..3 {
        for c in 0..3 {
            let n = r * 3 + c;
            if c < 2 {
                net.add_road(n, n + 1, RoadClass::Street);
            }
            if r < 2 {
                net.add_road(n, n + 3, RoadClass::Street);
            }
        }
    }
    net.rebuild_adjacency();
    net
}

/// A car held `waited` seconds at the start of `route`, as if just setting out.
fn held(route: &[LaneId], waited: f32) -> Blocked<'_> {
    Blocked {
        came: LaneId::MAX,
        route,
        waited,
    }
}

#[test]
fn rejoin_goes_around_the_block() {
    let net = grid();
    let mut pf = Pathfinder::default();
    let mut route = Vec::new();
    assert!(pf.find(&net, &[], None, 0, 2, &mut route));
    assert_eq!(route.len(), 2, "straight along the bottom row");
    let blocked = route[0];

    let mut detour = Vec::new();
    let j = pf
        .rejoin(&net, &[], &held(&route, 20.0), |_| true, 64, &mut detour)
        .expect("a way around exists");
    assert!(!detour.contains(&blocked));
    assert_eq!(net.lane_from[detour[0] as usize], 0);
    for w in detour.windows(2) {
        assert_eq!(net.lane_to[w[0] as usize], net.lane_from[w[1] as usize]);
    }
    // The detour ends where the kept part of the route starts.
    let end = net.lane_to[*detour.last().unwrap() as usize];
    assert_eq!(end, net.lane_to[route[j] as usize]);
    // Up, along, down: two lanes more than the blocked route.
    assert_eq!(detour.len() + route.len() - j - 1, 4);
}

#[test]
fn rejoin_respects_its_limits() {
    let net = grid();
    let mut pf = Pathfinder::default();
    let mut route = Vec::new();
    assert!(pf.find(&net, &[], None, 0, 2, &mut route));
    let mut detour = Vec::new();
    assert_eq!(
        pf.rejoin(&net, &[], &held(&route, 20.0), |_| true, 1, &mut detour),
        None
    );
    assert_eq!(
        pf.rejoin(&net, &[], &held(&route, 20.0), |_| false, 64, &mut detour),
        None
    );
}

/// The lane from node `a` to node `b`.
fn lane(net: &RoadNetwork, a: NodeId, b: NodeId) -> LaneId {
    *(net.out_lanes(a).iter())
        .find(|&&l| net.lane_to[l as usize] == b)
        .expect("a road joins them")
}

#[test]
fn a_detour_must_be_worth_it_until_the_wait_is_long() {
    // Between 0 and 1 the long way round is 1.2 km; the full lane is 100 m.
    let mut net = RoadNetwork::default();
    let at = [(0.0, 0.0), (100.0, 0.0), (0.0, 600.0), (100.0, 600.0)];
    let n = at.map(|(x, y)| net.add_node(x, y));
    for (a, b) in [(0, 1), (0, 2), (2, 3), (3, 1)] {
        net.add_road(n[a], n[b], RoadClass::Street);
    }
    net.rebuild_adjacency();
    let route = [lane(&net, 0, 1)];
    let (mut pf, mut out) = (Pathfinder::default(), Vec::new());
    let mut go = |waited| pf.rejoin(&net, &[], &held(&route, waited), |_| true, 64, &mut out);
    assert_eq!(go(3.0), None, "waiting is quicker");
    assert_eq!(go(30.0), Some(0), "enough is enough");
}

#[test]
fn a_detour_turns_round_only_if_nothing_else_is_as_quick() {
    // Heading east through the middle of the grid, the lane ahead is full.
    let net = grid();
    let route = [lane(&net, 4, 5)];
    let car = Blocked {
        came: lane(&net, 3, 4),
        route: &route,
        waited: 30.0,
    };
    let (mut pf, mut out) = (Pathfinder::default(), Vec::new());
    // Going back the way it came has the only room at first.
    let back = lane(&net, 4, 3);
    assert!(
        pf.rejoin(&net, &[], &car, |l| l == back, 64, &mut out)
            .is_some()
    );
    // The delay makes every other way 20 s longer, still less than turning round.
    let mut delay = vec![0.0; net.lane_count()];
    delay[lane(&net, 4, 1) as usize] = 20.0;
    delay[lane(&net, 4, 7) as usize] = 20.0;
    assert!(
        pf.rejoin(&net, &delay, &car, |_| true, 64, &mut out)
            .is_some()
    );
    assert_ne!(out[0], back);
}

#[test]
fn drivers_would_rather_go_straight_or_right_than_left_at_lights() {
    // Main roads cross at node 6, which gets lights.
    let mut net = RoadNetwork::default();
    for r in 0..3 {
        for c in 0..4 {
            net.add_node(c as f32 * 100.0, r as f32 * 100.0);
        }
    }
    for (a, b) in [
        (4, 5),
        (5, 6),
        (6, 7),
        (2, 6),
        (6, 10),
        (1, 5),
        (5, 9),
        (9, 10),
    ] {
        net.add_road(a, b, RoadClass::Main);
    }
    net.rebuild_adjacency();
    let mut turns = cost::Turns::default();
    turns.sync(&net);
    let (into, left) = (lane(&net, 5, 6), lane(&net, 6, 10));
    let (straight, right) = (lane(&net, 6, 7), lane(&net, 6, 2));
    assert_eq!(turns.turn(into, straight), 0.0);
    assert!(turns.turn(into, right) < turns.turn(into, left));
    assert!(turns.turn(into, left) < turns.turn(into, into ^ 1));

    // Corner to corner every way is as long, so only the turns tell them apart: one, not a zigzag.
    let net = town(6, 6, None);
    let mut path = Vec::new();
    assert!(Pathfinder::default().find(&net, &[], None, 0, 35, &mut path));
    let turned = (path.windows(2))
        .filter(|w| net.lane_heading(w[0], 0.0) != net.lane_heading(w[1], 0.0))
        .count();
    assert_eq!(turned, 1);
}

#[test]
fn drivers_passing_through_keep_out_of_calm_streets() {
    // Along either side of a block, 4% shorter by the calm one.
    for calm in [RoadClass::Alley, RoadClass::TreeLined] {
        let mut net = RoadNetwork::default();
        let at = [(0.0, 0.0), (300.0, 0.0), (150.0, 40.0), (150.0, -58.0)];
        let n = at.map(|(x, y)| net.add_node(x, y));
        for (b, class) in [(2, calm), (3, RoadClass::Street)] {
            net.add_road(n[0], n[b], class);
            net.add_road(n[b], n[1], class);
        }
        net.rebuild_adjacency();
        let mut path = Vec::new();
        let mut pf = Pathfinder::default();
        assert!(pf.find(&net, &[], None, n[0], n[1], &mut path));
        assert!(classes(&net, &path).iter().all(|&c| c == RoadClass::Street));
        // A real queue on the ordinary street sends them through all the same.
        let mut delay = vec![0.0; net.lane_count()];
        delay[path[0] as usize] = 60.0;
        assert!(pf.find(&net, &delay, None, n[0], n[1], &mut path));
        assert!(classes(&net, &path).iter().all(|&c| c == calm));
    }
}

#[test]
fn a_queue_far_ahead_counts_for_less() {
    let net = town(6, 6, None);
    let costs = Costs {
        net: &net,
        delay: &vec![60.0; net.lane_count()],
        driver: None,
        mode: Mode::Drive,
        turns: &cost::Turns::default(),
        turn_taste: 1.0,
        last: LaneId::MAX,
    };
    let (now, later, gone) = (costs.lane(0, 0.0), costs.lane(0, 300.0), costs.lane(0, 1e4));
    assert!(now > later && later > gone);
    assert_eq!(gone, net.lane_len[0] / net.lane_speed[0]);
}

/// The least any route from `from` to `to` can cost, searching over lanes, so that every turn
/// counts exactly.
fn cheapest(costs: &Costs, from: NodeId, to: NodeId) -> f32 {
    let net = costs.net;
    let mut best = vec![f32::INFINITY; net.lane_count()];
    for &l in net.out_lanes(from) {
        best[l as usize] = costs.step(LaneId::MAX, l, to, 0.0);
    }
    loop {
        let mut changed = false;
        for l in 0..net.lane_count() as LaneId {
            for &next in net.out_lanes(net.lane_to[l as usize]) {
                let cost = best[l as usize] + costs.step(l, next, to, 0.0);
                if cost < best[next as usize] {
                    best[next as usize] = cost;
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }
    (0..net.lane_count())
        .filter(|&l| net.lane_to[l] == to)
        .map(|l| best[l])
        .fold(f32::INFINITY, f32::min)
}

#[test]
fn routes_cost_little_more_than_the_cheapest() {
    let net = RoadNetwork::generate_grid(16, 16, 120.0, &mut crate::rng::Rng::new(1));
    let mut turns = cost::Turns::default();
    turns.sync(&net);
    let costs = Costs {
        net: &net,
        delay: &[],
        driver: None,
        mode: Mode::Drive,
        turns: &turns,
        turn_taste: 1.0,
        last: LaneId::MAX,
    };
    let (mut pf, mut path) = (Pathfinder::default(), Vec::new());
    let mut rng = crate::rng::Rng::new(2);
    let (mut worst, mut total, mut n) = (1.0_f32, 0.0, 0.0);
    for _ in 0..80 {
        let [from, to] = [0; 2].map(|_: i32| rng.below(net.node_count() as u32));
        if from == to || !pf.search(&costs, &Start::at(from), to, f32::INFINITY, &mut path) {
            continue;
        }
        let mut came = LaneId::MAX;
        let mut cost = 0.0;
        for &l in &path {
            cost += costs.step(came, l, to, 0.0);
            came = l;
        }
        let over = cost / cheapest(&costs, from, to);
        worst = worst.max(over);
        total += over;
        n += 1.0;
    }
    assert!(total / n < 1.05 && worst < 1.3, "{} {worst}", total / n);
}
