//! Turn lanes near junctions (ADR 0095).
use super::avenues::*;
use super::crossings;
use super::*;
use crate::geometry::Shape;
use crate::road::{BAY_BACK, BAY_ON, BAY_TAPER};
use crate::world::bays::RIDERS_AHEAD;

const CAR: u8 = 0;
const BIKE: u8 = 2;
const TREES: u8 = 3;
const MEDIAN: u8 = 4;
const WALK: u8 = 6;
pub(super) const LEFTS: u8 = (BAY_ON | BAY_BACK) << 1;

/// Two lanes each way beside a median, which makes room for left-turn lanes with `bays`.
pub(super) fn wide(bays: u8) -> [[u8; 3]; 7] {
    [
        [WALK, 0, 30],
        [CAR, 1, 32],
        [CAR, 1, 32],
        [MEDIAN, bays, 30],
        [CAR, 0, 32],
        [CAR, 0, 32],
        [WALK, 0, 30],
    ]
}

const ARMS: [(LaneId, [LaneId; 3]); 4] = [
    (IN_E, [OUT_W, OUT_S, OUT_N]),
    (IN_W, [OUT_E, OUT_N, OUT_S]),
    (IN_N, [OUT_S, OUT_E, OUT_W]),
    (IN_S, [OUT_N, OUT_W, OUT_E]),
];

/// How long `each` cars from every arm take to get through, seconds: `mix` of them straight on,
/// left and right, in an order drawn from `seed`. Every arm lets its cars in one after the other.
/// Counting cars in a fixed time instead favours a road that leaves its left-turners standing.
fn time_to_clear(mut w: World, mix: [u32; 3], seed: u64, each: usize) -> f32 {
    let mut rng = Rng::new(seed);
    let mut draw = || {
        let k = rng.below(mix.iter().sum());
        usize::from(k >= mix[0]) + usize::from(k >= mix[0] + mix[1])
    };
    let mut lists = [(); 4].map(|()| (0..each).map(|_| draw()).collect::<Vec<_>>());
    let mut last = [None; 4];
    let mut cars = Vec::new();
    for t in 0..(3_000.0 / w.cfg.dt) as u32 {
        for (k, (from, exits)) in ARMS.into_iter().enumerate() {
            if last[k].is_some_and(|a| w.entering.contains(&a)) {
                continue;
            }
            if let Some(way) = lists[k].pop() {
                let car = send(&mut w, from, exits[way], 1)[0];
                last[k] = Some(car);
                cars.push(car);
            }
        }
        w.tick();
        if cars.len() == 4 * each && finished(&w, &cars) == cars.len() {
            return t as f32 * w.cfg.dt;
        }
    }
    panic!("{} of {} through", finished(&w, &cars), 4 * each);
}

#[test]
fn a_junction_with_left_turn_lanes_clears_the_same_cars_sooner() {
    // One in ten turning left, one in four, and three in seven.
    for mix in [[8, 1, 1], [5, 2, 1], [3, 3, 1]] {
        let mean = |bays: u8| {
            let time = |seed| {
                let w = cross(&wide(bays), Some(&wide(0)), 90.0);
                time_to_clear(w, mix, seed, 150)
            };
            (1..=6).map(time).sum::<f32>() / 6.0
        };
        let (with, without) = (mean(LEFTS), mean(0));
        assert!(with < without, "{mix:?}: {with} s against {without}");
    }
}

#[test]
fn cars_wait_for_a_full_turn_lane_where_it_begins() {
    let mut w = cross(&wide(LEFTS), None, 90.0);
    for _ in 0..100 {
        for (from, [on, left, right]) in ARMS {
            for (to, n) in [(on, 3), (left, 3), (right, 1)] {
                send(&mut w, from, to, n);
            }
        }
    }
    let bay = Track::new(IN_E, w.roads.bays(IN_E)[0].unwrap());
    let past = w.roads.bay_from(IN_E) + BAY_TAPER;
    let mut full = 0;
    for _ in 0..(300.0 / w.cfg.dt) as u32 {
        w.tick();
        full += u32::from(w.traffic.queue(bay).len() >= w.roads.bay_room(IN_E));
        for &a in w.traffic.queue(Track::new(IN_E, 1)) {
            let left = w.agents.next_lanes(a)[0] == Some(OUT_S);
            let pos = w.agents.pos[a as usize];
            assert!(!left || pos <= past, "{a} turns left from {pos}");
        }
    }
    assert!(full > 1_000, "full for {full} ticks");
}

/// Two junctions `block` metres apart on a road with a median, and a street over either. Far more
/// cars than fit turn left at the second one. Returns how many got over the first on the street.
fn street_behind(bays: u8, block: f32) -> usize {
    let mut net = RoadNetwork::default();
    let mut at = |x: f32, y: f32| net.add_node(x, y);
    let [w0, a, b, e] = [-300.0, 0.0, block, block + 300.0].map(|x| at(x, 0.0));
    let [an, as_, bn, bs] =
        [(0.0, 300.0), (0.0, -300.0), (block, 300.0), (block, -300.0)].map(|(x, y)| at(x, y));
    for [from, to] in [[w0, a], [a, b], [b, e], [a, an], [a, as_], [b, bn], [b, bs]] {
        net.add_road(from, to, RoadClass::Street);
    }
    let mut w = World::new(Config::default(), net, Rng::new(1));
    (w.cfg.dwell_min_s, w.cfg.dwell_max_s) = (1e6, 1e6);
    let class = define(&mut w, &wide(bays));
    for road in 0..3 {
        let lane = 2 * road;
        let (x, y) = w
            .roads
            .lane_point(lane, w.roads.lane_len[lane as usize] / 2.0, 0.0);
        assert!(w.apply(Command::SetRoadClass { x, y, class }));
    }
    assert_eq!(w.roads.has_bay(2), bays != 0 && block > 60.0, "{block} m");
    // Along the wide road to the second junction and left there, and on past it against them.
    for _ in 0..200 {
        for path in [vec![0, 2, 10], vec![0, 2, 10], vec![0, 2, 4], vec![5, 3, 1]] {
            let agent = send(&mut w, path[0], *path.last().unwrap(), 1)[0];
            w.agents.path[agent as usize] = path;
        }
    }
    let mut over = send(&mut w, 7, 8, 600);
    over.extend(send(&mut w, 9, 6, 600));
    let mut full = 0;
    for _ in 0..(600.0 / w.cfg.dt) as u32 {
        w.tick();
        for t in Track::of(&w.roads, 2) {
            for &a in w.traffic.queue(t) {
                let (pos, speed) = (w.agents.pos[a as usize], w.agents.speed[a as usize]);
                let clear = pos >= w.roads.mouth_before(2);
                assert!(clear || speed > 0.1, "{block} m: {a} stops on the junction");
            }
        }
        if let Some(bay) = w.roads.bays(2)[0] {
            let queue = w.traffic.queue(Track::new(2, bay));
            full += u32::from(queue.len() >= w.roads.bay_room(2));
        }
    }
    assert!(
        bays == 0 || full > 1_000,
        "{block} m: full for {full} ticks"
    );
    assert_eq!(w.stats().despawned_stuck, 0, "{block} m");
    finished(&w, &over)
}

#[test]
fn a_full_turn_lane_does_not_block_the_junction_behind() {
    for block in [90.0, 120.0, 180.0] {
        let [with, without] = [LEFTS, 0].map(|bays| street_behind(bays, block));
        assert!(
            with as f32 >= 0.95 * without as f32,
            "{block} m: {with} against {without}"
        );
    }
}

#[test]
fn one_car_in_a_turn_lane_gets_a_light_of_its_own_past_steady_traffic() {
    let mut w = cross(&wide(LEFTS), None, 90.0);
    let mut alone = None;
    let mut waits = Vec::new();
    let mut since = 0;
    for t in 0..12_000 {
        // Both lanes the other way are never empty, and there is something at the cross road.
        if t % 10 == 0 {
            send(&mut w, IN_E, OUT_W, 1);
        }
        if t % 60 == 0 {
            send(&mut w, IN_N, OUT_S, 1);
        }
        match alone {
            None => (alone, since) = (Some(send(&mut w, IN_W, OUT_N, 1)[0]), t),
            Some(car) if finished(&w, &[car]) == 1 => {
                waits.push(t - since);
                alone = None;
            }
            _ => {}
        }
        w.tick();
    }
    // Ticks, 35 seconds of them on the way there and back out.
    assert!(
        waits.len() > 10 && waits.iter().all(|&t| t < 1_000),
        "{waits:?}"
    );
}

#[test]
fn a_car_gives_way_to_riders_as_it_crosses_to_a_turn_lane() {
    let strips = [
        [WALK, 0, 24],
        [TREES, BAY_BACK << 1, 30],
        [BIKE, 1, 16],
        [CAR, 1, 30],
        [CAR, 0, 30],
        [BIKE, 0, 16],
        [TREES, BAY_ON << 1, 30],
        [WALK, 0, 24],
    ];
    let mut w = cross(&strips, None, 90.0);
    let bay = Track::new(IN_E, w.roads.bays(IN_E)[1].unwrap());
    let from = w.roads.bay_from(IN_E);
    let cars = send(&mut w, IN_E, OUT_N, 40);
    // A stream of riders with gaps in it, some of them together.
    let mut riders = Vec::new();
    let (mut went, mut held) = (0, 0);
    for t in 0..9_000 {
        if t % 70 == 0 || t % 210 == 20 {
            riders.push(crossings::send(&mut w, vec![IN_E, OUT_W], 150.0, true));
        }
        let before = w.traffic.queue(bay).clone();
        w.tick();
        let beside = |&&r: &&usize| {
            w.agents.lane[r] == IN_E && (w.agents.pos[r] - from).abs() < RIDERS_AHEAD - 1.0
        };
        let blocked = riders.iter().any(|r| beside(&r));
        let gone_in = w.traffic.queue(bay).iter().any(|a| !before.contains(a));
        assert!(!(blocked && gone_in), "tick {t}: over a rider");
        went += u32::from(gone_in);
        held += u32::from(blocked && !w.traffic.queue(Track::kerb(IN_E)).is_empty());
    }
    assert_eq!(went, 40, "all went in");
    assert_eq!(finished(&w, &cars), 40);
    assert!(held > 50, "{held} ticks with a rider beside");
}

/// Trees by the sidewalk and a median, both with room for turn lanes both ways.
fn both_hands() -> [[u8; 3]; 7] {
    [
        [WALK, 0, 24],
        [TREES, BAY_BACK << 1, 30],
        [CAR, 1, 30],
        [MEDIAN, LEFTS, 30],
        [CAR, 0, 30],
        [TREES, BAY_ON << 1, 30],
        [WALK, 0, 24],
    ]
}

#[test]
fn where_only_a_right_turn_is_possible_its_lane_is_still_on_the_right() {
    let mut net = RoadNetwork::default();
    let centre = net.add_node(0.0, 0.0);
    for (x, y) in [(300.0, 0.0), (0.0, 300.0), (-300.0, 0.0)] {
        let end = net.add_node(x, y);
        net.add_road(centre, end, RoadClass::Street);
    }
    let mut w = World::new(Config::default(), net, Rng::new(1));
    let class = define(&mut w, &both_hands());
    set(&mut w, 0, class);
    set(&mut w, 2, class);
    // From the east the road north is on the right, from the west on the left.
    let place = |w: &World, lane: LaneId, bay: u8| w.roads.side(lane).track_m(bay);
    let (east, west) = (w.roads.bays(1), w.roads.bays(5));
    assert!(place(&w, 1, east[1].unwrap()) > place(&w, 1, 0));
    assert!(place(&w, 5, west[0].unwrap()) < place(&w, 5, 0));
    assert_eq!((east[0], west[1]), (None, None));
}

#[test]
fn an_arm_without_a_turn_lane_opposite_one_still_gets_to_turn_left() {
    for class in [RoadClass::Main, RoadClass::Street] {
        let turned = |bays: u8| {
            let mut w = cross(&wide(bays), None, 90.0);
            set(&mut w, 2, class);
            for _ in 0..500 {
                send(&mut w, IN_E, OUT_W, 6);
                send(&mut w, IN_N, OUT_S, 1);
                send(&mut w, IN_S, OUT_N, 1);
            }
            let lefts = send(&mut w, IN_W, OUT_N, 300);
            run(&mut w, 1800.0);
            finished(&w, &lefts)
        };
        let (with, without) = (turned(LEFTS), turned(0));
        assert!(with * 10 >= without * 9, "{with} against {without}");
    }
}

#[test]
fn cars_leave_a_turn_lane_that_changes_sides() {
    let hands = |left: u8, right: [u8; 2]| {
        let mut strips = both_hands();
        (strips[1][1], strips[3][1], strips[5][1]) = (right[1] << 1, left, right[0] << 1);
        strips
    };
    let mut w = cross(&hands(0, [BAY_ON, BAY_BACK]), None, 90.0);
    let other = define(&mut w, &hands(LEFTS, [0; 2]));
    send(&mut w, IN_E, OUT_N, 12);
    let bay = Track::new(IN_E, w.roads.bays(IN_E)[1].unwrap());
    while w.traffic.queue(bay).len() < 3 {
        send(&mut w, IN_N, OUT_S, 1);
        w.tick();
    }
    set(&mut w, 0, other);
    let left = Track::new(IN_E, w.roads.bays(IN_E)[0].unwrap());
    for &a in w.traffic.queue(left) {
        assert!(
            w.agents.cleared[a as usize],
            "{a} waits to turn right there"
        );
    }
    run(&mut w, 300.0);
    assert_eq!(w.stats().despawned_stuck, 0);
}

#[test]
fn a_save_with_a_car_in_a_turn_lane_that_is_not_there_is_refused() {
    let mut w = cross(&wide(LEFTS), None, 90.0);
    let cars = send(&mut w, IN_E, OUT_W, 1);
    while w.agents.lane[cars[0] as usize] != OUT_W {
        w.tick();
    }
    assert!(World::load(&w.save().unwrap()).is_ok());
    let bad = Track::new(OUT_W, w.roads.queues(OUT_W));
    let pos = w.agents.pos[cars[0] as usize];
    w.traffic.remove(cars[0], &w.agents);
    w.traffic.enter(bad, pos, cars[0], &mut w.agents);
    assert!(World::load(&w.save().unwrap()).is_err());
}

#[test]
fn an_alley_may_not_make_a_turn_lane_where_people_cross() {
    let strips = [
        [WALK, 0, 30],
        [CAR, 1, 30],
        [MEDIAN, LEFTS, 30],
        [CAR, 0, 30],
        [WALK, 0, 30],
    ];
    let mut net = RoadNetwork::default();
    let centre = net.add_node(0.0, 0.0);
    for x in [-200.0, 200.0] {
        let end = net.add_node(x, 0.0);
        net.add_road(centre, end, RoadClass::Street);
    }
    let mut w = World::new(Config::default(), net, Rng::new(1));
    let class = define(&mut w, &strips);
    set(&mut w, 0, class);
    set(&mut w, 1, class);
    assert!(w.apply(Command::PlaceCrosswalk { x: -40.0, y: 0.0 }));
    let shape = Shape {
        a: (0.0, 0.0),
        control: None,
        b: (0.0, 80.0),
    };
    let plan = w.plan_road(shape, RoadClass::Alley).unwrap();
    assert!(!w.crosswalks.clear_cut(&w.roads, &plan, RoadClass::Alley));
}
