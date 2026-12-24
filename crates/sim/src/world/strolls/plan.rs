//! Choosing sides (ADR 0094): where a walk changes sidewalks, and how it gets to a platform.

use super::{Site, Spot, Stroll};
use crate::agents::AgentId;
use crate::road::LaneId;
use crate::world::World;

/// What changing sides freely counts for on a road with nothing between its lanes, metres: past
/// that people go by a crosswalk (ADR 0088).
const FREE_M: f32 = 60.0;
/// What a crosswalk counts for besides its length, for the wait.
const PRESS_M: f32 = 8.0;

/// Where a walk begins or ends.
#[derive(Clone, Copy)]
pub(in crate::world) struct End {
    /// Along the road's lane `2k`, metres.
    pub at: f32,
    pub place: Place,
}

#[derive(Clone, Copy, PartialEq)]
pub(in crate::world) enum Place {
    /// On this side of the road, right of the lane `2k` or not.
    Side(bool),
    /// On the platform of this lane, so far right of the road's middle.
    Platform(LaneId, f32),
}

impl Place {
    /// As seen along `lane`.
    fn spot(self, lane: LaneId) -> Spot {
        match self {
            Self::Side(right) if right == lane.is_multiple_of(2) => Spot::Right,
            Self::Side(_) => Spot::Left,
            Self::Platform(of, m) => Spot::Island(if of == lane { m } else { -m }),
        }
    }
}

struct Plan {
    cost: f32,
    path: Vec<LaneId>,
    stroll: Stroll,
}

/// A way to be at each spot at the end of a lane: what it took, and how it got there.
#[derive(Clone)]
struct Way {
    cost: f32,
    now: Spot,
    spots: Vec<[Spot; 2]>,
    sites: Vec<Site>,
}

const SIDES: [Spot; 2] = [Spot::Right, Spot::Left];

impl World {
    /// Whether a walk that starts on one of these roads and ends on the other needs a side.
    pub(in crate::world) fn needs_sides(&self, ends: [LaneId; 2]) -> bool {
        self.any_walled() && ends.iter().any(|&l| self.is_walled(l))
    }

    /// Settles where `agent`, about to walk from `from` to `to`, changes sides; it may take
    /// another way round for that. False if a platform cannot be reached.
    pub(in crate::world) fn plan_stroll(&mut self, agent: AgentId, from: End, to: End) -> bool {
        let a = agent as usize;
        let base = std::mem::take(&mut self.agents.path[a]);
        let (first, last) = (base[0], base[base.len() - 1]);
        let mut best: Option<Plan> = None;
        // Also by the other end of the first road, and past the door to the far end of the last.
        for (back, past) in [(false, false), (true, false), (false, true), (true, true)] {
            let mut path = Vec::with_capacity(base.len() + 2);
            path.extend(back.then_some(first ^ 1));
            path.extend(&base);
            path.extend(past.then_some(last ^ 1));
            let plan = self.plan_sides_of(agent, path, from, to);
            if let Some(plan) = plan
                && best.as_ref().is_none_or(|b| plan.cost < b.cost)
            {
                best = Some(plan);
            }
        }
        let Some(plan) = best else {
            // Walled in without a crossing: over the road all the same, but not to a platform.
            self.agents.path[a] = base;
            return !matches!(to.place, Place::Platform(..));
        };
        let (start, end) = (plan.path[0], plan.path[plan.path.len() - 1]);
        self.agents.lane[a] = start;
        self.agents.pos[a] = self.along(start, from.at);
        self.agents.walk_end[a] = self.along(end, to.at);
        self.agents.path[a] = plan.path;
        self.strolls.insert(agent, plan.stroll);
        true
    }

    fn plan_sides_of(&self, agent: AgentId, path: Vec<LaneId>, from: End, to: End) -> Option<Plan> {
        let last = path.len() - 1;
        let mut ways = vec![Way {
            cost: 0.0,
            now: from.place.spot(path[0]),
            spots: Vec::new(),
            sites: Vec::new(),
        }];
        for (i, &lane) in path.iter().enumerate() {
            let len = self.roads.lane_len[lane as usize];
            let start = if i == 0 {
                self.along(lane, from.at)
            } else {
                0.0
            };
            let end = if i == last {
                self.along(lane, to.at)
            } else {
                len
            };
            let goal = to.place.spot(lane);
            let mut onward: Vec<Way> = Vec::new();
            // Along the lane, to every spot it can be left at.
            let mut out: Vec<Spot> = if i == last {
                vec![goal]
            } else {
                SIDES.to_vec()
            };
            if i == 0 && i < last && matches!(ways[0].now, Spot::Island(_)) {
                out.push(ways[0].now);
            }
            for &spot in &out {
                let ends = i == 0 || i == last;
                let ways = ways
                    .iter()
                    .filter_map(|w| self.along_lane(w, i as u32, lane, [start, end], spot, ends));
                onward.extend(ways.min_by(|a, b| a.cost.total_cmp(&b.cost)));
            }
            if i == last {
                let best = onward.pop()?;
                return Some(Plan {
                    cost: best.cost,
                    path,
                    stroll: Stroll {
                        spots: best.spots,
                        sites: best.sites,
                        over: -1.0,
                    },
                });
            }
            // Over the junction, to every spot the next lane can be walked from.
            let next = path[i + 1];
            let round = self.round(self.roads.lane_to[lane as usize], agent);
            let mut into = SIDES.to_vec();
            if i + 1 == last && matches!(to.place, Place::Platform(..)) {
                into.push(to.place.spot(next));
            }
            ways = (into.into_iter())
                .filter_map(|spot| {
                    let over = |w: &Way| w.cost + round.cost(self, (lane, w.now), (next, spot));
                    let (cost, from) =
                        (onward.iter().map(|w| (over(w), w))).min_by(|a, b| a.0.total_cmp(&b.0))?;
                    cost.is_finite().then(|| Way {
                        cost,
                        now: spot,
                        ..from.clone()
                    })
                })
                .collect();
            if ways.is_empty() {
                return None;
            }
        }
        None
    }

    /// `way` carried on along `lane`, number `index` of the path, to be at `spot` when leaving it.
    fn along_lane(
        &self,
        way: &Way,
        index: u32,
        lane: LaneId,
        [start, end]: [f32; 2],
        spot: Spot,
        may_change: bool,
    ) -> Option<Way> {
        let mut to = way.clone();
        to.now = spot;
        if way.now == spot {
            to.cost += (end - start).abs();
            to.spots.push([spot; 2]);
            return Some(to);
        }
        if !may_change {
            return None;
        }
        let m = |s: Spot| s.right_of(&self.roads, lane, 0);
        let width = (m(way.now) - m(spot)).abs();
        let sites = self.crosswalks.marks(lane / 2).map(|(on, at)| {
            let at = self.along(lane, at);
            let far = (at - start).abs() + (end - at).abs() + width + PRESS_M;
            (far, Some(Site { index, at, on }))
        });
        let islands = [way.now, spot].iter().any(|s| matches!(s, Spot::Island(_)));
        let free = (!self.is_walled(lane) && !islands)
            .then(|| ((end - start).abs() + width + FREE_M, None));
        let (cost, site) = sites.chain(free).min_by(|a, b| a.0.total_cmp(&b.0))?;
        to.cost += cost;
        // Without a crosswalk they are over the road as they come out of the door, or in at it.
        to.spots.push(match (&site, index) {
            (Some(_), _) => [way.now, spot],
            (None, 0) => [spot; 2],
            (None, _) => [way.now; 2],
        });
        to.sites.extend(site);
        Some(to)
    }
}
