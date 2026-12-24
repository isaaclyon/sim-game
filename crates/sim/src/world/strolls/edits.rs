//! What an edit or a load leaves of people's walks (ADR 0094).

use super::plan::{End, Place};
use super::{Spot, Stroll};
use crate::agents::{AgentId, AgentState};
use crate::road::LaneId;
use crate::world::World;

/// Longer than any way over a junction, metres.
const LONGEST: f32 = 1_000.0;

impl World {
    /// After an edit: those whose way changed look for another from where they are.
    pub(in crate::world) fn prune_strolls(&mut self) {
        let mut strolls = std::mem::take(&mut self.strolls);
        let mut lost = Vec::new();
        strolls.retain(|&agent, s| {
            let kept = self.still_goes(agent, s);
            if !kept && s.over < 0.0 && self.agents.state[agent as usize] == AgentState::Walking {
                lost.push((agent, s.clone()));
            }
            kept
        });
        self.strolls = strolls;
        for (agent, stroll) in lost {
            self.stroll_again(agent, &stroll);
        }
    }

    /// Whether the way of `agent` still stands after an edit, with its crosswalks where they are now.
    fn still_goes(&self, agent: AgentId, s: &mut Stroll) -> bool {
        let a = agent as usize;
        let path = &self.agents.path[a];
        let (index, over) = (self.agents.path_idx[a], s.over);
        for site in &mut s.sites {
            let Some(at) = self.crosswalks.place(site.on) else {
                // Someone out on it gets to the other side.
                if over > 0.0 && site.index == index {
                    continue;
                }
                return false;
            };
            let on_path = path.get(site.index as usize);
            let Some(&lane) = on_path.filter(|&&l| l / 2 == at.0) else {
                return false;
            };
            site.at = self.along(lane, at.1);
        }
        let stands = |(i, s): (usize, &[Spot; 2])| s.iter().all(|&s| self.stands_on(path[i], s));
        self.agents.state[a] == AgentState::Walking
            && (s.spots.is_empty() || s.spots.len() == path.len())
            && s.spots.iter().enumerate().all(stands)
    }

    /// Whether there is a sidewalk or a platform at `spot` along `lane`.
    fn stands_on(&self, lane: LaneId, spot: Spot) -> bool {
        let Spot::Island(m) = spot else {
            return true;
        };
        [(lane, m), (lane ^ 1, -m)].into_iter().any(|(l, m)| {
            let platform = self.roads.side(l).platform();
            platform.is_some_and(|[inner, outer]| (inner..=outer).contains(&m))
        })
    }

    /// Plans the rest of a walk again, from the place along the road that `agent` is at.
    fn stroll_again(&mut self, agent: AgentId, old: &Stroll) {
        let a = agent as usize;
        let index = self.agents.path_idx[a] as usize;
        let path = &self.agents.path[a];
        let (Some(&lane), Some(&last)) = (path.get(index), path.last()) else {
            return;
        };
        let known = old.spots.len() == path.len();
        let goal = old.spots.last().filter(|_| known).map(|s| s[1]);
        if !self.needs_sides([lane, last]) {
            return;
        }
        let end = |lane: LaneId, at: f32, spot: Spot| End {
            at: self.along(lane, at),
            place: match spot {
                Spot::Island(m) if self.stands_on(lane, spot) => Place::Platform(lane, m),
                Spot::Left => Place::Side(!lane.is_multiple_of(2)),
                _ => Place::Side(lane.is_multiple_of(2)),
            },
        };
        let from = end(lane, self.agents.pos[a], old.spot(index));
        let to = end(last, self.agents.walk_end[a], goal.unwrap_or(Spot::Right));
        self.agents.path[a].drain(..index);
        self.agents.path_idx[a] = 0;
        self.plan_stroll(agent, from, to);
        self.settle_turn(agent);
    }

    pub(in crate::world) fn valid_strolls(&self) -> bool {
        self.strolls.iter().all(|(&agent, s)| {
            let a = agent as usize;
            if self.agents.state.get(a) != Some(&AgentState::Walking) {
                return false;
            }
            let path = &self.agents.path[a];
            let index = self.agents.path_idx[a];
            let half = |i: usize| self.roads.lane_class(path[i]).half_m();
            let islands = (s.spots.iter().enumerate()).flat_map(|(i, s)| s.map(|s| (i, s)));
            (-1.0..=LONGEST).contains(&s.over)
                && (s.spots.is_empty() || s.spots.len() == self.agents.path[a].len())
                && islands.into_iter().all(|(i, s)| match s {
                    Spot::Island(m) => m.is_finite() && m.abs() <= half(i),
                    _ => true,
                })
                && s.sites.iter().all(|site| {
                    let Some(&lane) = path.get(site.index as usize) else {
                        return false;
                    };
                    let place = self.crosswalks.place(site.on);
                    (0.0..=self.roads.lane_len[lane as usize]).contains(&site.at)
                        && (site.index as usize) < s.spots.len()
                        && place.map_or(s.over > 0.0 && site.index == index, |(road, _)| {
                            road == lane / 2
                        })
                })
        })
    }

    /// Those walking along a road, neither at a junction nor over a crosswalk.
    #[cfg(test)]
    pub(in crate::world) fn strolling_along(&self) -> Vec<AgentId> {
        let along = self.strolls.iter().filter(|(_, s)| s.over < 0.0);
        along.map(|(&agent, _)| agent).collect()
    }
}
