//! What driving a route costs: time on each lane, the junction at its end, the turn there and
//! the cars in the way (ADR 0071). The figures are what trips were measured to lose, seconds.

use std::f32::consts::{FRAC_PI_4, PI, TAU};

use crate::road::{LaneId, RoadClass, RoadNetwork};

/// Slowing down for a turn and speeding up again.
const TURN_S: f32 = 1.5;
/// What a left turn costs on top, waiting for a gap in the traffic it crosses.
const LEFT_S: f32 = 3.0;
/// The same from a main road at lights, where the traffic it crosses is a main road too.
const LEFT_AT_LIGHTS_S: f32 = 5.0;
/// Turning round and going back.
const U_TURN_S: f32 = 30.0;
/// Yielding where equal roads cross.
const CROSS_S: f32 = 1.0;
/// Getting from a side street onto or over a main road.
const SIDE_STREET_S: f32 = 3.0;
/// Lights, coming along the main road. Less than the 3 s they cost, so that small towns still
/// drive on their main roads; trips are as fast (ADR 0071).
const LIGHTS_MAIN_S: f32 = 1.0;
/// Lights, coming from a side street, which gets less of the green.
const LIGHTS_SIDE_S: f32 = 6.0;
/// What each car on a lane costs whoever joins it, standing or moving. A standing one was
/// measured nearer 5 s, but then everyone leaves the same road at once.
const STANDING_S: f32 = 3.0;
const MOVING_S: f32 = 1.0;
/// Slower than this, m/s, a car counts as standing.
const STANDING_SPEED: f32 = 2.0;
/// Today's queue counts for less the later the driver would get there, and for nothing after
/// this long, seconds: it will have changed by then.
const QUEUE_FORGOTTEN_S: f32 = 600.0;
/// How much longer a lane of alleys and tree-lined streets feels, so that drivers who are only
/// passing through keep out unless it saves them real time.
const CALM: f32 = 1.2;

/// Seconds a car driving at `speed` adds to its lane for others.
pub fn queue_delay(speed: f32) -> f32 {
    if speed < STANDING_SPEED {
        STANDING_S
    } else {
        MOVING_S
    }
}

/// How much of a lane's queue still matters to a driver who gets there in `g` seconds.
pub(super) fn still_there(g: f32) -> f32 {
    (1.0 - g / QUEUE_FORGOTTEN_S).max(0.0)
}

/// How much longer than it takes `lane` feels to a driver.
pub(super) fn dislike(net: &RoadNetwork, lane: LaneId) -> f32 {
    match net.lane_class(lane) {
        _ if net.is_calm(lane / 2) => CALM,
        RoadClass::Alley | RoadClass::TreeLined => CALM,
        _ => 1.0,
    }
}

/// What the junction at each lane's end costs. Derived from the roads, and worked out again when
/// they change.
#[derive(Default)]
pub(super) struct Turns {
    version: Option<u32>,
    /// The usual wait, whichever way a car goes on.
    wait: Vec<f32>,
    /// What a left turn costs on top of `TURN_S`.
    left: Vec<f32>,
    /// Headings at the lane's end and start.
    arrive: Vec<f32>,
    depart: Vec<f32>,
}

impl Turns {
    pub fn sync(&mut self, net: &RoadNetwork) {
        if self.version == Some(net.version) {
            return;
        }
        self.version = Some(net.version);
        let lanes = 0..net.lane_count() as LaneId;
        self.arrive = (lanes.clone())
            .map(|l| net.lane_heading(l, net.lane_len[l as usize]))
            .collect();
        self.depart = lanes.clone().map(|l| net.lane_heading(l, 0.0)).collect();
        (self.wait, self.left) = lanes.map(|l| junction(net, l)).unzip();
    }

    /// Seconds lost at the end of `lane` before the turn.
    pub fn wait(&self, lane: LaneId) -> f32 {
        self.wait[lane as usize]
    }

    /// Seconds the turn from `from` onto `to` takes beyond driving straight on.
    pub fn turn(&self, from: LaneId, to: LaneId) -> f32 {
        if from ^ 1 == to {
            return U_TURN_S;
        }
        let mut angle = self.depart[to as usize] - self.arrive[from as usize];
        if angle > PI {
            angle -= TAU;
        } else if angle < -PI {
            angle += TAU;
        }
        if angle.abs() < FRAC_PI_4 {
            0.0
        } else if angle < 0.0 {
            TURN_S
        } else {
            TURN_S + self.left[from as usize]
        }
    }
}

/// The usual wait at the end of `lane`, and what a left turn there costs on top of a right one.
/// Which junctions have lights follows `Junctions::sync`.
fn junction(net: &RoadNetwork, lane: LaneId) -> (f32, f32) {
    let out = net.out_lanes(net.lane_to[lane as usize]);
    let is_main = |l: LaneId| net.lane_class(l).is_main();
    let meets_main = out.iter().any(|&l| is_main(l));
    match (out.len(), meets_main, is_main(lane)) {
        (0..=2, ..) => (0.0, 0.0),
        (_, false, _) => (CROSS_S, LEFT_S),
        (3, _, true) => (0.0, LEFT_S),
        (3, _, false) => (SIDE_STREET_S, LEFT_S),
        (_, _, true) => (LIGHTS_MAIN_S, LEFT_AT_LIGHTS_S),
        (_, _, false) => (LIGHTS_SIDE_S, LEFT_S),
    }
}

/// How much `driver` minds turning, against what turns really take: 0 to 3, 1 on average, so
/// many zigzag freely and a few go straight as far as they can. Fixed for life (ADR 0024, 0071).
pub(super) fn turn_taste(driver: u64) -> f32 {
    // Top 24 bits as a uniform [0, 1), as `Rng::unit` does. No lane has this number.
    let unit = (crate::rng::mix(driver, u64::MAX) >> 40) as f32 / (1 << 24) as f32;
    3.0 * unit * unit
}
