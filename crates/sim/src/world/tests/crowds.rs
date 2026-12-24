//! Busy sidewalks (ADR 0096).
use super::avenues::*;
use super::*;
use crate::agents::AgentState;

const CAR: u8 = 0;
const WALK: u8 = 6;
const LEN: f32 = 300.0;

/// A straight road with `n` people spread over the first 100 m of the sidewalk along lane 0, on
/// their way to its far end.
fn walk(strips: Option<&[[u8; 3]]>, n: u32) -> World {
    let mut net = RoadNetwork::default();
    let (a, b) = (net.add_node(0.0, 0.0), net.add_node(LEN, 0.0));
    assert!(net.add_road(a, b, RoadClass::Street));
    let mut w = World::new(Config::default(), net, Rng::new(1));
    if let Some(strips) = strips {
        let class = define(&mut w, strips);
        assert!(w.apply(Command::SetRoadClass {
            x: 100.0,
            y: 0.0,
            class
        }));
    }
    for k in 0..n {
        let c = (w.citizens).push(0, 0, 0, false, &mut Rng::new(u64::from(k)));
        w.citizens.active[c as usize] = false;
        w.citizens.walk_speed[c as usize] = 1.4;
        let agent = w.agents.push(0);
        let a = agent as usize;
        w.agents.citizen[a] = Some(c);
        w.citizens.agent[c as usize] = Some(agent);
        w.agents.path[a] = vec![0];
        w.agents.walk_end[a] = f32::INFINITY;
        w.agents.pos[a] = 10.0 + 100.0 * k as f32 / n as f32;
        w.agents.state[a] = AgentState::Walking;
        w.walking.push(agent);
    }
    w.count_crowds();
    w
}

/// Seconds until the last of them is there.
fn takes(mut w: World) -> f32 {
    let mut ticks = 0;
    while w.agents.pos.iter().any(|&pos| pos < LEN - 20.0) {
        w.tick();
        ticks += 1;
        assert!(ticks < 20_000);
    }
    ticks as f32 * w.cfg.dt
}

fn street(walk: u8) -> [[u8; 3]; 4] {
    [[WALK, 0, walk], [CAR, 1, 30], [CAR, 0, 30], [WALK, 0, walk]]
}

#[test]
fn a_crowd_walks_slower_and_faster_again_on_a_wider_sidewalk() {
    let alone = takes(walk(None, 1));
    assert_eq!(takes(walk(None, 50)), alone, "room for everyone");
    let crowd = takes(walk(None, 500));
    assert!(crowd > 1.5 * alone, "{crowd} against {alone}");
    let (narrow, wide) = (
        takes(walk(Some(&street(20)), 500)),
        takes(walk(Some(&street(50)), 500)),
    );
    assert!((narrow - crowd).abs() < 0.1 * crowd, "{narrow} {crowd}");
    assert!(wide < 0.75 * narrow, "{wide} against {narrow}");
}

#[test]
fn nobody_is_ever_stopped_by_a_crowd() {
    let mut w = walk(None, 20_000);
    let before = w.agents.pos.clone();
    w.tick();
    for (a, was) in before.iter().enumerate() {
        assert!(w.agents.pos[a] - was > 0.3 * 1.4 * w.cfg.dt);
    }
}

#[test]
fn only_the_side_they_walk_on_is_crowded() {
    let w = walk(None, 500);
    let mut out = Vec::new();
    w.write_crowds(&mut out);
    let (left, right) = (out[6], out[7]);
    assert_eq!(left, -1.0);
    assert!(right > 0.3 && right <= 1.0, "{right}");
    assert!(w.crowd_delay(0) > 1.3);
}

#[test]
fn a_saved_crowd_goes_on_the_same() {
    let cfg = Config {
        ignore_demand: true,
        ..Config::default()
    };
    let mut w = World::new(cfg, RoadNetwork::generate_lattice(3, 3, 120.0), Rng::new(5));
    w.treasury.balance = 10_000_000;
    for (x, y, zone) in [
        (60.0, 60.0, Zone::ResidentialLow),
        (180.0, 60.0, Zone::CommercialLow),
        (60.0, 180.0, Zone::ResidentialLow),
        (180.0, 180.0, Zone::IndustrialLow),
    ] {
        assert!(w.apply(Command::FillBlock { x, y, zone }));
    }
    let mut seen = 0;
    for _ in 0..40 {
        for _ in 0..1_000 {
            w.tick();
        }
        let loaded = World::load(&w.save().unwrap()).unwrap();
        assert_eq!(w.crowds.people, loaded.crowds.people);
        assert_eq!(w.crowds.pace, loaded.crowds.pace);
        seen += w.crowds.people.iter().sum::<u32>();
    }
    assert!(seen > 0);
}

#[test]
fn a_street_that_costs_a_town_hours_gets_a_sign() {
    use crate::world::advice::Need;
    let mut w = walk(None, 1000);
    let sign = |w: &World| w.advice().into_iter().find(|a| a.need == Need::Sidewalk);
    assert_eq!(sign(&w), None);
    for _ in 0..6_000 {
        w.tick();
    }
    let sign = sign(&w).unwrap();
    assert_eq!(sign.at, Some((LEN / 2.0, 0.0)));
    assert!(sign.count >= 3_000, "{}", sign.count);
}
