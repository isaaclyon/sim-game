use super::*;
use crate::road::RoadClass;
/// A junction at the origin with arms 100 m away, east, north, west, south in that order,
/// skipping any arm whose class is `None`. Arm `k` owns lane `2k` (out of the junction)
/// and `2k + 1` (into it).
fn junction(arms: [Option<RoadClass>; 4]) -> (RoadNetwork, Junctions) {
    let mut net = RoadNetwork::default();
    let centre = net.add_node(0.0, 0.0);
    for (k, class) in arms.iter().enumerate() {
        let Some(class) = *class else { continue };
        let angle = k as f32 * PI / 2.0;
        let arm = net.add_node(100.0 * angle.cos(), 100.0 * angle.sin());
        net.add_road(centre, arm, class);
    }
    net.rebuild_adjacency();
    let mut j = Junctions::default();
    j.sync(&net);
    (net, j)
}

const S: Option<RoadClass> = Some(RoadClass::Street);
const A: Option<RoadClass> = Some(RoadClass::Main);
// Lanes of the four-way junction.
const IN_E: LaneId = 1;
const IN_N: LaneId = 3;
const IN_W: LaneId = 5;
const IN_S: LaneId = 7;
const OUT_E: LaneId = 0;
const OUT_N: LaneId = 2;
const OUT_W: LaneId = 4;
const OUT_S: LaneId = 6;

#[test]
fn splitting_curve_preserves_reservations_at_the_old_far_end() {
    let mut net = RoadNetwork::default();
    let a = net.add_node(0.0, 0.0);
    let b = net.add_node(200.0, 0.0);
    let c = net.add_node(300.0, 0.0);
    net.add_curve(a, b, (100.0, 100.0), RoadClass::Street);
    net.add_road(b, c, RoadClass::Street);
    net.rebuild_adjacency();
    let mut j = Junctions::default();
    j.sync(&net);
    j.crossings[b as usize] = vec![
        Crossing::new(Track::kerb(0), Track::kerb(2), 50),
        Crossing::new(Track::kerb(3), Track::kerb(1), 60),
    ];
    let incoming = j.chord_in[0];
    let outgoing = j.chord_out[1];
    let mid = net.add_node(100.0, 50.0);
    let rest = net.split_road(0, mid);
    j.remap_split(0, rest);
    net.rebuild_adjacency();
    j.sync(&net);
    let crossings = &j.crossings[b as usize];
    assert_eq!(
        (crossings[0].from, crossings[0].to, crossings[0].until),
        (2 * rest, 2, 50)
    );
    assert_eq!(
        (crossings[1].from, crossings[1].to, crossings[1].until),
        (3, 2 * rest + 1, 60)
    );
    assert!((j.chord_in[2 * rest as usize] - incoming).abs() < 1e-5);
    assert!((j.chord_out[2 * rest as usize + 1] - outgoing).abs() < 1e-5);
}

#[test]
fn control_follows_shape() {
    assert_eq!(junction([S, S, S, S]).1.control[0], Control::Priority);
    assert_eq!(junction([A, S, A, S]).1.control[0], Control::Signal);
    assert_eq!(junction([A, None, A, S]).1.control[0], Control::Priority);
    assert_eq!(junction([S, None, S, None]).1.control[0], Control::None);
}

#[test]
fn turns_are_classified_for_right_hand_traffic() {
    let (_, j) = junction([S, S, S, S]);
    // Arriving from the east means driving west, so north is on the right.
    assert_eq!(j.turn(IN_E, OUT_W), Turn::Straight);
    assert_eq!(j.turn(IN_E, OUT_N), Turn::Right);
    assert_eq!(j.turn(IN_E, OUT_S), Turn::Left);
    assert_eq!(
        j.turn(IN_E, OUT_E),
        Turn::Left,
        "U-turns cross oncoming traffic"
    );
}

fn clash(j: &Junctions, a1: LaneId, b1: LaneId, a2: LaneId, b2: LaneId) -> bool {
    let [a1, b1, a2, b2] = [a1, b1, a2, b2].map(Track::kerb);
    j.conflicts(a1, b1, a2, b2)
}

#[test]
fn conflicts_follow_crossing_paths() {
    let (_, j) = junction([S, S, S, S]);
    assert!(clash(&j, IN_E, OUT_W, IN_N, OUT_S), "crossing straights");
    assert!(!clash(&j, IN_E, OUT_W, IN_W, OUT_E), "opposite straights");
    assert!(!clash(&j, IN_E, OUT_N, IN_W, OUT_S), "opposite right turns");
    assert!(clash(&j, IN_E, OUT_S, IN_W, OUT_E), "left across oncoming");
    assert!(clash(&j, IN_E, OUT_W, IN_N, OUT_W), "merging into one exit");
    assert!(
        !clash(&j, IN_E, OUT_W, IN_E, OUT_N),
        "same lane keeps queue order"
    );
    // Symmetric.
    assert!(clash(&j, IN_N, OUT_S, IN_E, OUT_W));
}

#[test]
fn equal_roads_yield_to_the_right() {
    let (net, j) = junction([S, S, S, S]);
    let mine = |lane, next| (lane, j.turn(lane, next), Light::Uncontrolled);
    // Driving north from the south arm, the east arm is on the right.
    assert!(j.must_yield(&net, 0, mine(IN_S, OUT_N), (IN_E, OUT_W)));
    assert!(!j.must_yield(&net, 0, mine(IN_E, OUT_W), (IN_S, OUT_N)));
    // Left-turners give way to oncoming traffic.
    assert!(j.must_yield(&net, 0, mine(IN_E, OUT_S), (IN_W, OUT_E)));
    assert!(!j.must_yield(&net, 0, mine(IN_W, OUT_E), (IN_E, OUT_S)));
}

#[test]
fn side_road_yields_to_the_main_road() {
    // An avenue running east-west with a street joining from the south.
    let (net, j) = junction([A, None, A, S]);
    let (in_w, out_w, in_s) = (3, 2, 5);
    let mine = |lane, next| (lane, j.turn(lane, next), Light::Uncontrolled);
    assert!(j.must_yield(&net, 0, mine(in_s, out_w), (IN_E, out_w)));
    assert!(!j.must_yield(&net, 0, mine(IN_E, out_w), (in_s, out_w)));
    assert!(!j.must_yield(&net, 0, mine(in_w, OUT_E), (in_s, OUT_E)));
}

#[test]
fn signals_pair_opposite_approaches() {
    let (net, j) = junction([A, S, A, S]);
    assert_eq!(j.groups[0], 2);
    assert_eq!(j.group[IN_E as usize], j.group[IN_W as usize]);
    assert_eq!(j.group[IN_N as usize], j.group[IN_S as usize]);
    assert_ne!(j.group[IN_E as usize], j.group[IN_N as usize]);
    let mut out = Vec::new();
    j.write_signal_snapshot(&net, 6.0, &mut out);
    assert_eq!(out.len(), 4 * 4);
    let green = out.chunks(4).filter(|s| s[3] == 1.0).count();
    assert_eq!(green, 2, "one pair of approaches is green");
}

#[test]
fn tracks_of_a_main_road_cross_side_by_side() {
    let (_, j) = junction([A, A, A, A]);
    let (o, i) = (Track::kerb, |lane| Track::new(lane, 1));
    let clash = |a: (Track, Track), b: (Track, Track)| {
        assert_eq!(
            j.conflicts(a.0, a.1, b.0, b.1),
            j.conflicts(b.0, b.1, a.0, a.1)
        );
        j.conflicts(a.0, a.1, b.0, b.1)
    };
    let straight = (o(IN_E), o(OUT_W));
    assert!(!clash(straight, (i(IN_E), i(OUT_W))), "side by side");
    assert!(clash((o(IN_E), i(OUT_W)), (i(IN_E), o(OUT_W))), "swapping");
    assert!(clash((i(IN_E), o(OUT_W)), straight), "into one track");
    assert!(
        !clash(straight, (i(IN_E), i(OUT_S))),
        "left from the track further in"
    );
    assert!(
        clash((o(IN_E), i(OUT_S)), (i(IN_E), i(OUT_W))),
        "left from the kerb track"
    );
    assert!(
        !clash((o(IN_E), o(OUT_N)), (i(IN_E), i(OUT_W))),
        "right from the kerb track"
    );
    // Opposite streams pass on both tracks, and left-turners cross both.
    for from in [o(IN_W), i(IN_W)] {
        let to = Track::new(OUT_E, from.index);
        assert!(!clash(straight, (from, to)));
        assert!(clash((i(IN_E), i(OUT_S)), (from, to)));
    }
    // Two approaches can fill one road's two tracks at once.
    assert!(!clash((o(IN_N), o(OUT_W)), (i(IN_E), i(OUT_W))));
    assert!(!clash((i(IN_S), i(OUT_W)), (o(IN_N), o(OUT_W))));
}

#[test]
fn a_bus_stopping_before_the_light_does_not_ask_for_green() {
    let (net, j) = junction([A, S, A, S]);
    let (mut traffic, mut agents) = (crate::traffic::Traffic::default(), Agents::default());
    traffic.ensure_lanes(net.lane_count());
    let bus = agents.push(1);
    let a = bus as usize;
    agents.path[a] = vec![IN_E];
    agents.halt[a] = 80.0;
    let at = Track::kerb(IN_E);
    traffic.enter(at, 80.0, bus, &mut agents);
    let group = j.group[IN_E as usize];
    let asks = |agents: &Agents| j.cars_coming(&net, &traffic, agents, 0, group, 30.0, 0.1);
    assert!(!asks(&agents), "it stays on this road");
    agents.path[a].push(OUT_W);
    agents.look_ahead_all();
    assert!(asks(&agents), "its stop is past the light");
}

/// Cars give way to a rider whose way through the junction theirs crosses, whichever side of them
/// the bike lane is on. Those beside the rider drive on.
#[test]
fn cars_give_way_across_a_bike_lane_inside_the_road() {
    // A car lane, a bike lane and a median, then the same the other way round.
    let strips = [[0, 1, 30], [2, 1, 14], [4, 0, 10], [2, 0, 14], [0, 0, 30]];
    let layout = crate::road::Layout::from_flat(true, strips.as_flattened()).unwrap();
    let class = Some(RoadClass::Custom(layout.design(0)));
    let (net, mut j) = junction([class; 4]);
    let verdict = |j: &Junctions, a, b| j.yield_to_riders(&net, Track::kerb(a), Track::kerb(b));
    j.clear_arms();
    assert_eq!(verdict(&j, IN_S, OUT_E), None, "nobody rides");
    let leg = j.ride(&net, IN_S, OUT_N, false);
    j.take_arms(&net, leg);
    assert_eq!(
        verdict(&j, IN_S, OUT_E),
        None,
        "a right turn leaves them on its left"
    );
    assert_eq!(verdict(&j, IN_S, OUT_W), Some(Verdict::Wait), "a left turn");
    assert_eq!(
        verdict(&j, IN_W, OUT_N),
        Some(Verdict::Wait),
        "onto their road"
    );
    assert_eq!(
        verdict(&j, IN_W, OUT_E),
        Some(Verdict::Red),
        "across their road"
    );
    assert_eq!(verdict(&j, IN_S, OUT_N), None, "beside them");
    assert_eq!(verdict(&j, IN_N, OUT_S), None, "the other way");
    j.clear_arms();
    assert_eq!(verdict(&j, IN_S, OUT_W), None, "they are gone");
}

/// Riders are right of the cars on a street, whatever angle its lanes meet the junction at.
#[test]
fn cars_from_a_street_give_way_to_riders_onto_a_bike_lane_inside_the_road() {
    let strips = [[0, 1, 30], [2, 1, 14], [4, 0, 10], [2, 0, 14], [0, 0, 30]];
    let layout = crate::road::Layout::from_flat(false, strips.as_flattened()).unwrap();
    let own = Some(RoadClass::Custom(layout.design(0)));
    let street = Some(RoadClass::Street);
    let (net, mut j) = junction([street, street, own, own]);
    for (from, to) in [(IN_S, OUT_N), (IN_N, OUT_S), (IN_E, OUT_W), (IN_W, OUT_E)] {
        let leg = j.ride(&net, from, to, false);
        j.clear_arms();
        j.take_arms(&net, leg);
        let same = j.yield_to_riders(&net, Track::kerb(from), Track::kerb(to));
        // They change sides with the cars going the same way.
        assert!(same.is_some(), "{from} {to}");
    }
}
