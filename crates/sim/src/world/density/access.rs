//! How near a place is to work and shops, along the roads (ADR 0109). Distance over the ground would put
//! the far bank of a river next to downtown.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use super::outlook::carried;
use super::{ROUND_S, STEP_S, SURVEYS, World};
use crate::lot::LotId;
use crate::road::NodeId;
use crate::zone::Zone;

/// How far people look, in milliseconds by road.
#[derive(Clone, Copy)]
pub(super) struct Reach {
    /// Something this far away counts half as much as what is next door.
    pub(super) half_ms: f32,
    /// And anything farther than this not at all.
    pub(super) far_ms: u32,
}
/// How far for a job.
const TO_WORK: Reach = Reach {
    half_ms: 50_000.0,
    far_ms: 150_000,
};
/// Milliseconds lost at each junction.
const JUNCTION_MS: u32 = 4_000;
/// A shop's job counts as this many: people go there as customers too.
const SHOP_PULL: f32 = 2.0;
/// Jobs in reach that make a place half as central as one can be: these, and this share of what the
/// town's best connected corner has. So a town keeps an edge as it grows, rather than all of it turning
/// into the middle (ADR 0110).
const HALF_JOBS: f32 = 2_500.0;
const HALF_PEAK: f32 = 0.5;
/// What a score is made of: access to jobs, then land value. They add up to 1.
const ACCESS: f32 = 0.65;
const LAND: f32 = 0.35;
/// Land value, as a share of the most, that adds nothing, and that adds all it can.
const DULL_LAND: f32 = 0.25;
const PRIME_LAND: f32 = 0.85;
/// What a bus stop adds to places this near it, metres.
const STOP: f32 = 0.08;
/// And for a street along an old lane or field edge, where a town comes together first (ADR 0113).
const OLD_WAY: f32 = 0.05;
const STOP_REACH: f32 = 250.0;

impl World {
    /// Works out the jobs in reach of the next few junctions, all of them once a round.
    pub(super) fn survey_access(&mut self) {
        let nodes = self.roads.node_count();
        self.density.access.resize(nodes, 0.0);
        if nodes == 0 {
            return;
        }
        let pull = self.pulls();
        let mut times = vec![u32::MAX; nodes];
        let steps = ROUND_S as usize / STEP_S as usize;
        for _ in 0..(nodes / steps + 1).min(SURVEYS) {
            let n = self.density.next_node as usize % nodes;
            self.density.next_node = ((n + 1) % nodes) as u32;
            self.density.access[n] = self.within(n as NodeId, &pull, TO_WORK, &mut times);
        }
        self.density.find_peak();
    }

    /// Jobs of open buildings per junction, shops' counting for more.
    fn pulls(&self) -> Vec<f32> {
        let mut pull = vec![0.0; self.roads.node_count()];
        for b in self.buildings.active_buildings() {
            let jobs = self.residents.jobs.get(b as usize).copied().unwrap_or(0);
            if jobs == 0 || self.building_closing(b) {
                continue;
            }
            let worth = if self.buildings.zone[b as usize].is_shop() {
                SHOP_PULL
            } else {
                1.0
            };
            if let Some(n) = self.building_node(b) {
                pull[n as usize] += jobs as f32 * worth;
            }
        }
        pull
    }

    /// What there is of `pull`, given per junction, in `reach` of `from`. `times` is all `u32::MAX` before and after.
    pub(super) fn within(
        &self,
        from: NodeId,
        pull: &[f32],
        reach: Reach,
        times: &mut [u32],
    ) -> f32 {
        let mut heap = BinaryHeap::from([Reverse((0u32, from))]);
        let mut seen = vec![from];
        times[from as usize] = 0;
        let mut sum = 0.0;
        while let Some(Reverse((at, n))) = heap.pop() {
            if at > times[n as usize] {
                continue;
            }
            let far = at as f32 / reach.half_ms;
            sum += pull[n as usize] / (1.0 + far * far);
            for &lane in self.roads.out_lanes(n) {
                let l = lane as usize;
                let ms = self.roads.lane_len[l] / self.roads.lane_speed[l] * 1000.0;
                let (to, then) = (self.roads.lane_to[l], at + ms as u32 + JUNCTION_MS);
                if then < reach.far_ms && then < times[to as usize] {
                    if times[to as usize] == u32::MAX {
                        seen.push(to);
                    }
                    times[to as usize] = then;
                    heap.push(Reverse((then, to)));
                }
            }
        }
        for n in seen {
            times[n as usize] = u32::MAX;
        }
        sum
    }

    /// What `per_node` comes to at `lot`, between the two ends of its road, so a long street does not change
    /// all at once half way along.
    pub(super) fn between_ends(&self, lot: LotId, per_node: &[f32]) -> f32 {
        let lane = self.lots.road[lot as usize] as usize * 2;
        let front = self.lots.front(lot);
        let far = |n: NodeId| {
            (self.roads.node_x[n as usize] - front.0).hypot(self.roads.node_y[n as usize] - front.1)
        };
        let (a, b) = (self.roads.lane_from[lane], self.roads.lane_to[lane]);
        let at = |n: NodeId| per_node.get(n as usize).copied().unwrap_or(0.0);
        let share = far(a) / (far(a) + far(b)).max(1.0);
        at(a) * (1.0 - share) + at(b) * share
    }

    /// How much `lot`'s place asks for dense homes, 0 to about 1.
    pub(super) fn lot_pressure(&self, lot: LotId) -> f32 {
        let front = self.lots.front(lot);
        let jobs = self.between_ends(lot, &self.density.access);
        let land = f32::from(self.lot_land(lot)) / 255.0;
        let land = ((land - DULL_LAND) / (PRIME_LAND - DULL_LAND)).clamp(0.0, 1.0);
        let stop = if self.transit.has_stop_near(front, STOP_REACH) {
            STOP
        } else {
            0.0
        };
        let old = if self.on_old_way(lot) { OLD_WAY } else { 0.0 };
        ACCESS * jobs / (jobs + HALF_JOBS + self.density.peak * HALF_PEAK)
            + LAND * land
            + stop
            + old
    }

    /// `[level, n, x0, y0, …]` per lot zoned for homes that may grow denser: 0 = its place carries
    /// houses, 1 = two to four homes in one, 2 = rows and walk-ups, 3 = apartments; then its outline.
    pub fn write_density_map(&self, out: &mut Vec<f32>) {
        out.clear();
        for lot in self.lots.active_lots() {
            if self.lots.zone(lot, &self.zones).base() != Zone::Homes {
                continue;
            }
            let ring = self.lots.outline(lot);
            out.extend([carried(self.lot_pressure(lot)) as f32, ring.len() as f32]);
            out.extend(ring.iter().flat_map(|p| [p.0, p.1]));
        }
    }
}
