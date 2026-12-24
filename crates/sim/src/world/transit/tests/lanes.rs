//! Roads with bus lanes (ADR 0077).
use super::rush::{commuters, until};
use super::*;
use crate::clock::clock_at;
use crate::road::Layout;
use crate::traffic::Track;
use crate::world::modes::crawl;

/// `commuters` with the street their buses take made into `class`.
fn along(class: RoadClass) -> World {
    let mut w = commuters();
    for x in (60..960).step_by(120) {
        let (x, y) = (x as f32, 120.0);
        assert!(w.apply(Command::SetRoadClass { x, y, class }));
    }
    w
}

/// Buses and cars on roads with bus lanes, and how many of them are in the other's lane.
fn on_bus_lanes(w: &World) -> ([usize; 2], usize) {
    let (mut found, mut wrong) = ([0; 2], 0);
    for a in 0..w.agents.len() {
        let lane = w.agents.lane[a];
        if w.agents.state[a] == AgentState::Driving
            && w.roads.keeps_kerb(lane)
        {
            found[usize::from(w.agents.kerb[a])] += 1;
            wrong += usize::from(w.agents.kerb[a] != (w.agents.on_track[a] == 0));
        }
    }
    (found, wrong)
}

#[test]
fn buses_have_the_kerb_lane_to_themselves() {
    to_themselves(along(RoadClass::BusLanes));
}

/// The same line down an avenue with two more lanes each way for cars (ADR 0091).
#[test]
fn buses_have_the_kerb_lane_of_an_avenue_to_themselves() {
    let mut w = commuters();
    w.apply(Command::UnlockAll);
    let layout = Layout::ready()[1].1.clone();
    w.apply(Command::DefineRoad {
        layout: layout.clone(),
    });
    let at = u32::from(w.design_number(&layout).unwrap());
    let class = w.class_of(crate::road::CUSTOM_CODE + 2 * at).unwrap();
    for x in (60..960).step_by(120) {
        let (x, y) = (x as f32, 120.0);
        assert!(w.apply(Command::SetRoadClass { x, y, class }));
    }
    to_themselves(w);
}

fn to_themselves(mut w: World) {
    until(&mut w, 1, 7);
    let mut seen = [0; 2];
    while w.totals.tick < 60_000 && clock_at(w.totals.tick, w.cfg.dt).second_of_day < 9 * 3600 {
        w.tick();
        let (found, wrong) = on_bus_lanes(&w);
        assert_eq!(wrong, 0, "tick {}", w.totals.tick);
        seen = [seen[0] + found[0], seen[1] + found[1]];
    }
    assert!(seen[0] > 1_000 && seen[1] > 1_000, "{seen:?}");
    let loaded = assert_saves(&w);
    assert_eq!(loaded.agents.kerb, w.agents.kerb);
}

#[test]
fn a_main_road_can_get_bus_lanes_in_the_middle_of_the_rush() {
    let mut w = along(RoadClass::Main);
    until(&mut w, 1, 8);
    for x in (60..960).step_by(120) {
        let (x, y, class) = (x as f32, 120.0, RoadClass::BusLanes);
        assert!(w.apply(Command::SetRoadClass { x, y, class }));
    }
    assert!(on_bus_lanes(&w).1 > 0, "cars were in both lanes");
    assert_saves(&w);
    let since = w.totals.tick;
    while on_bus_lanes(&w).1 > 0 {
        w.tick();
        assert!(
            w.totals.tick < since + 3_000,
            "they drive on at the next junction"
        );
    }
    run(&mut w, 1_000);
    assert_eq!(on_bus_lanes(&w).1, 0, "and none come back");
}

#[test]
fn a_ride_is_reckoned_past_the_queue_only_where_buses_have_a_lane() {
    let reckoned = |class| {
        let mut w = along(class);
        w.time_line(0, true);
        let clear = w.transit.live[0].round;
        for lane in 0..w.roads.lane_count() as u32 {
            if w.roads.lane_class(lane) != class {
                continue; // Buses turn round over the streets beside.
            }
            let len = w.roads.lane_len[lane as usize];
            for track in Track::open_to(&w.roads, lane, false) {
                for k in 0..8 {
                    let car = w.agents.push(0);
                    let at = len - 20.0 - 10.0 * k as f32;
                    w.traffic.enter(track, at, car, &mut w.agents);
                }
            }
        }
        w.transit.live.clear();
        w.time_line(0, true);
        let lane = (0..w.roads.lane_count() as u32).find(|&l| w.roads.lane_class(l) == class);
        let slower = |kerb| crawl(&w.roads, &w.traffic, &w.agents, lane.unwrap(), kerb);
        assert!(slower(false) > 5.0);
        (w.transit.live[0].round / clear, slower(true))
    };
    let (main, stands) = reckoned(RoadClass::Main);
    let (own, runs) = reckoned(RoadClass::BusLanes);
    assert!(main > 3.0 && stands > 5.0, "{main} {stands}");
    assert!(own < 1.05 && runs == 1.0, "{own} {runs}");
}
