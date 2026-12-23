//! What a trip by bus takes as things stand (ADR 0072): the ride at the speed of the traffic, and
//! the wait by the gaps between the line's buses and the room left on them. Worked out from
//! where cars, buses and people are now, so nothing is saved.

use super::route::Loop;
use super::{BUS_SEATS, LineId, Ride, StopId, Task};
use crate::road::{LaneId, RoadNetwork};
use crate::world::World;
use crate::world::modes::crawl;

/// What a call at a stop takes: slowing down, the doors, a few people and pulling out, seconds.
const CALL_S: f32 = 9.0;

/// One line's round as it is driven now.
#[derive(Clone, Debug, Default)]
pub(super) struct Live {
    /// The tick it was worked out in, and whether for people on their way to work.
    tick: Option<(u64, bool)>,
    /// Per call of its `Loop`: seconds after leaving the first stop.
    at: Vec<f32>,
    pub(super) round: f32,
    /// How long someone who turns up at any moment waits for the next bus, on average.
    wait: f32,
}

#[cfg(test)]
impl Live {
    pub(super) fn forget_tick(&mut self) {
        self.tick = None;
    }
}

/// How much of the way along `leg` buses share their lane with cars.
fn shared(net: &RoadNetwork, leg: &[LaneId]) -> f32 {
    let (mut all, mut with_cars) = (0.0, 0.0);
    for &l in leg {
        let len = net.lane_len[l as usize];
        all += len;
        if !net.keeps_kerb(l) {
            with_cars += len;
        }
    }
    with_cars / f32::max(all, 1.0)
}

impl World {
    /// Brings what is known about `line`'s round up to this tick, for people going `to_work` or
    /// for all others.
    pub(super) fn time_line(&mut self, line: LineId, to_work: bool) {
        let l = line as usize;
        let now = Some((self.totals.tick, to_work));
        if self.transit.live.len() <= l {
            self.transit.live.resize_with(l + 1, Live::default);
        }
        if self.transit.live[l].tick == now {
            return;
        }
        // They have yet to walk to the stop, wait and ride, while the jam grows around them. Only
        // from what is so now: the last round worked out is forgotten on a load.
        // That is the rush to work. The few who leave for it in the evening say nothing about the
        // way home, so everyone else goes by the traffic there is (ADR 0081).
        let rush = if to_work {
            let clear = self.transit.loops[l].as_ref().map_or(0.0, |t| t.seconds);
            let ahead = clear * self.rush() / 2.0;
            self.rush_within(ahead)
        } else {
            1.0
        };
        let trip = self.transit.loops[l].as_ref().expect("the line runs");
        let mut live = Live {
            tick: now,
            ..std::mem::take(&mut self.transit.live[l])
        };
        live.at.clear();
        live.round = 0.0;
        for (k, leg) in trip.legs.iter().enumerate() {
            live.at.push(live.round);
            let (from, to) = (trip.visits[k], trip.visits[(k + 1) % trip.visits.len()]);
            let ways = &mut self.pathfinder;
            let mut drive = |crawl: &dyn Fn(LaneId) -> f32| {
                ways.drive_s(&self.roads, crawl, leg, from.halt, to.halt)
            };
            let now = drive(&|l| crawl(&self.roads, &self.traffic, &self.agents, l, true));
            // The rush passes buses by where they have lanes of their own (ADR 0077).
            let rush = 1.0 + (rush - 1.0) * shared(&self.roads, leg);
            live.round += CALL_S + now.max(drive(&|_| 1.0) * rush);
        }
        // A gap twice as wide catches twice as many people, who wait twice as long.
        let (mut squares, mut gaps) = (0.0, 0.0);
        for b in self.transit.buses_of(line) {
            let gap = self
                .bus_gaps(b)
                .map_or(1.0, |(ahead, _)| ahead / trip.seconds);
            squares += gap * gap;
            gaps += gap;
        }
        live.wait = live.round
            * if gaps > 0.0 {
                squares / gaps / 2.0
            } else {
                0.5
            };
        self.transit.live[l] = live;
    }

    /// Seconds waiting at stop `from` of `line` for a bus with room, and then riding to `to`, or
    /// `None` if none goes there. After `time_line`.
    pub(super) fn wait_and_ride_s(
        &self,
        line: LineId,
        from: StopId,
        to: StopId,
    ) -> Option<(f32, f32)> {
        let l = line as usize;
        let trip = self.transit.loops[l].as_ref()?;
        let live = &self.transit.live[l];
        let (v, w) = trip.between(from, to)?;
        let buses = self.transit.buses_of(line).count().max(1) as f32;
        let wait = live.wait + self.full_buses(trip, line, v) * live.round / buses;
        Some((wait, (live.at[w] - live.at[v]).rem_euclid(live.round)))
    }

    /// How many buses of `line` leave visit `v` full before one has room for whoever joins the
    /// queue there now. Goes back along the round from `v`, so the nearest bus comes first and
    /// has picked up those waiting between it and `v`.
    fn full_buses(&self, trip: &Loop, line: LineId, v: usize) -> f32 {
        let t = &self.transit;
        let here = trip.visits[v].stop as usize;
        let ride = |c: u32| -> Option<Ride> { t.ride(c) };
        let everyone = (t.lines[line as usize]
            .iter()
            .map(|&s| t.headed[s as usize] as usize))
        .sum::<usize>()
            + t.buses_of(line)
                .map(|b| t.buses[b].aboard.len())
                .sum::<usize>();
        if everyone < BUS_SEATS {
            return 0.0;
        }
        let n = trip.visits.len();
        // Those on their way to the stop may be going the other way, but nobody knows.
        let away = (t.waiting[here].iter())
            .filter(|&&c| ride(c).is_some_and(|r| !trip.heads_for(v, r.to)));
        let mut queue = (t.headed[here] as usize).saturating_sub(away.count());
        let (mut on, mut full) = (0, 0.0);
        for back in 0..n {
            let at = (v + n - back) % n;
            let visit = trip.visits[at];
            // Whether someone who gets on, or stays on, at `at` is still aboard after `v`.
            let past =
                |c: u32| ride(c).is_some_and(|r| trip.ahead(at, r.to).is_some_and(|k| k > back));
            if back > 0 {
                on += (t.waiting[visit.stop as usize].iter())
                    .filter(|&&c| past(c))
                    .count();
            }
            for b in t.buses_of(line) {
                let bus = &t.buses[b];
                if trip.find(bus.stop, bus.back) != Some(at)
                    || back == 0 && bus.task == Task::Stopped
                {
                    continue;
                }
                let load =
                    std::mem::take(&mut on) + bus.aboard.iter().filter(|&&c| past(c)).count();
                let room = BUS_SEATS.saturating_sub(load);
                if queue < room {
                    return full;
                }
                queue -= room;
                full += 1.0;
            }
        }
        full + (queue / BUS_SEATS) as f32
    }
}
