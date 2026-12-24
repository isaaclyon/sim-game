//! Dividers between lanes that go the same way part them into groups (ADR 0092).
use super::avenues::*;
use super::*;
use crate::agents::AgentState;
use crate::junction::Turn;
use crate::road::Layout;
use std::collections::BTreeMap;

const CAR: u8 = 0;
const BUS: u8 = 1;
const TREES: u8 = 3;
const MEDIAN: u8 = 4;
const BARRIER: u8 = 5;

const DIVIDED: &[[u8; 3]] = &[
    [CAR, 1, 30],
    [BARRIER, 0, 4],
    [CAR, 1, 30],
    [CAR, 0, 30],
    [BARRIER, 0, 4],
    [CAR, 0, 30],
];
/// A bus lane behind trees, and two groups for cars inside it.
const BEHIND_TREES: &[[u8; 3]] = &[
    [BUS, 1, 30],
    [TREES, 0, 10],
    [CAR, 1, 30],
    [MEDIAN, 0, 6],
    [CAR, 1, 30],
    [CAR, 0, 30],
    [MEDIAN, 0, 6],
    [CAR, 0, 30],
    [TREES, 0, 10],
    [BUS, 0, 30],
];

/// Follows cars from one lane to the next, and lists every turn made: from which group, how many
/// groups there are, and which way.
#[derive(Default)]
struct Watch {
    last: BTreeMap<AgentId, (LaneId, u8, usize)>,
    turns: BTreeMap<(u8, u8, &'static str), usize>,
    crossed: usize,
}

impl Watch {
    fn look(&mut self, w: &World) {
        for a in 0..w.agents.len() as AgentId {
            let i = a as usize;
            if w.agents.state[i] != AgentState::Driving || w.agents.kerb[i] {
                self.last.remove(&a);
                continue;
            }
            let (lane, idx) = (w.agents.lane[i], w.agents.path_idx[i] as usize);
            let side = w.roads.side(lane);
            let group = side.tracks()[w.agents.on_track[i] as usize].group;
            let Some((was, from, at)) = self.last.insert(a, (lane, group, idx)) else {
                continue;
            };
            if idx == at && was == lane {
                // Between two junctions nobody changes.
                self.crossed += usize::from(from != group);
            } else if idx == at + 1 {
                let groups = w.roads.side(was).groups();
                if w.roads.out_lanes(w.roads.lane_from[lane as usize]).len() == 2 {
                    // One bound for a door may turn round there.
                    let on = was ^ 1 != lane && groups == side.groups();
                    self.crossed += usize::from(on && from != group);
                    continue;
                }
                let turn = match w.junctions.turn(was, lane) {
                    Turn::Left => "left",
                    Turn::Right => "right",
                    Turn::Straight => "on",
                };
                *self.turns.entry((from, groups, turn)).or_default() += 1;
            }
        }
    }
}

fn watched(w: &mut World, seconds: f32) -> Watch {
    let mut watch = Watch::default();
    for _ in 0..(seconds / w.cfg.dt) as u32 {
        w.tick();
        watch.look(w);
    }
    watch
}

/// Cars all three ways from both ends of the wide road.
fn all_ways(w: &mut World, each: u32) -> Vec<AgentId> {
    let mut cars = Vec::new();
    for (from, to) in [(IN_E, [OUT_W, OUT_S, OUT_N]), (IN_W, [OUT_E, OUT_N, OUT_S])] {
        for to in to {
            cars.extend(send(w, from, to, each));
        }
    }
    cars
}

#[test]
fn each_group_makes_its_own_turns() {
    let mut w = cross(DIVIDED, None, 90.0);
    let cars = all_ways(&mut w, 40);
    let watch = watched(&mut w, 900.0);
    assert_eq!((finished(&w, &cars), watch.crossed), (240, 0));
    let of = |key| watch.turns.get(&key).copied().unwrap_or(0);
    assert_eq!((of((0, 2, "right")), of((1, 2, "left"))), (80, 80));
    assert_eq!((of((1, 2, "right")), of((0, 2, "left"))), (0, 0));
    // One lane beside a barrier is a side lane, for when the others are full (ADR 0093).
    assert!(of((1, 2, "on")) > 10, "{:?}", watch.turns);
}

#[test]
fn the_next_group_turns_right_where_buses_have_the_kerb() {
    let mut w = cross(BEHIND_TREES, None, 90.0);
    let cars = all_ways(&mut w, 40);
    let watch = watched(&mut w, 900.0);
    assert_eq!(finished(&w, &cars), 240, "{:?}", watch.turns);
    let of = |key| watch.turns.get(&key).copied().unwrap_or(0);
    assert_eq!((of((1, 3, "right")), of((2, 3, "left"))), (80, 80));
    assert_eq!((of((2, 3, "right")), of((1, 3, "left"))), (0, 0));
}

/// A bend where two pieces of the road meet is no junction: whoever turns left after it is in
/// the inner group before it.
#[test]
fn cars_pick_their_group_before_a_bend() {
    let mut net = RoadNetwork::default();
    let at = [(0., 0.), (300., 0.), (400., 100.), (400., 400.)].map(|(x, y)| net.add_node(x, y));
    for ends in at.windows(2) {
        net.add_road(ends[0], ends[1], RoadClass::Street);
    }
    for (x, y) in [(100., 400.), (700., 400.), (400., 700.)] {
        let end = net.add_node(x, y);
        net.add_road(at[3], end, RoadClass::Street);
    }
    let mut w = World::new(Config::default(), net, Rng::new(1));
    (w.cfg.dwell_min_s, w.cfg.dwell_max_s) = (1e6, 1e6);
    assert!(!w.has_parted_roads());
    let class = define(&mut w, DIVIDED);
    for road in 0..3 {
        set_near_middle(&mut w, road, class);
    }
    assert!(w.has_parted_roads() && !w.dividers_new());
    let mut cars = Vec::new();
    for to in [6, 8, 10] {
        for _ in 0..30 {
            let agent = w.agents.push(at[0]);
            let a = agent as usize;
            w.agents.dest[a] = w.roads.lane_to[to as usize];
            w.agents.path[a] = vec![0, 2, 4, to];
            w.agents.state[a] = AgentState::Entering;
            w.entering.push(agent);
            cars.push(agent);
        }
    }
    let watch = watched(&mut w, 600.0);
    assert_eq!((finished(&w, &cars), watch.crossed), (90, 0));
    let of = |key| watch.turns.get(&key).copied().unwrap_or(0);
    assert_eq!((of((1, 2, "left")), of((0, 2, "right"))), (30, 30));
}

fn set_near_middle(w: &mut World, road: u32, class: RoadClass) {
    let half = w.roads.lane_len[2 * road as usize] / 2.0;
    let (x, y) = w.roads.lane_point(2 * road, half, 0.0);
    assert!(w.apply(Command::SetRoadClass { x, y, class }));
    assert_eq!(w.roads.road_class(road), class);
}

fn divided_town(strips: &[[u8; 3]]) -> World {
    let layout = Layout::from_flat(true, strips.as_flattened()).unwrap();
    let mut w = cycling::town_of(1, |w| {
        assert!(w.apply(Command::DefineRoad { layout }));
        w.class_of(crate::road::CUSTOM_CODE).unwrap()
    });
    w.bikeless = true;
    w
}

/// A town of divided roads through a morning, detours and all.
#[test]
fn nobody_crosses_a_divider_in_a_busy_town() {
    let mut w = divided_town(DIVIDED);
    w.apply(Command::SpawnAgents { count: 1_000 });
    let watch = watched(&mut w, 3_600.0);
    let sum = |group, turn| watch.turns.get(&(group, 2, turn)).copied().unwrap_or(0);
    let (own, other) = (
        sum(1, "left") + sum(0, "right"),
        sum(0, "left") + sum(1, "right"),
    );
    assert_eq!((watch.crossed, other), (0, 0), "{:?}", watch.turns);
    assert!(own > 1_000, "{:?}", watch.turns);
    assert!(w.totals.detours > 0, "somebody went round");
    assert!(w.totals.despawned_stuck < 5, "{}", w.totals.despawned_stuck);
}

/// Dividers cost no more cars than the same lanes without them, even with far too much traffic:
/// 13 behind trees, against 9. Where side lanes leave one lane to drive through, a street loses 1 and carries
/// 11,700 trips. A car whose group is full ahead takes the other and goes round,
/// and a queue on a short block ends clear of the junction behind it.
#[test]
fn too_much_traffic_between_dividers_strands_few() {
    for (strips, most, least) in [(DIVIDED, 40, 14_000), (BEHIND_TREES, 25, 18_000)] {
        let mut w = divided_town(strips);
        w.apply(Command::SpawnAgents { count: 1_600 });
        run(
            &mut w,
            86_400.0 / crate::clock::CLOCK_SECONDS_PER_SIM_SECOND as f32,
        );
        let (stuck, trips) = (w.totals.despawned_stuck, w.totals.trips_completed);
        assert!(
            stuck <= most && trips > least,
            "{stuck} stuck, {trips} trips"
        );
    }
}
