//! The city's numbers for the frame, counted from its state.

use super::{Stats, World};
use crate::agents::AgentState;

impl World {
    pub fn stats(&self) -> Stats {
        let mut s = self.totals;
        s.agents = self.agents.len() as u32;
        s.population = self.residents.population;
        s.children = self.residents.children;
        s.commuters = self.commuters();
        let adults = s.population - s.children;
        s.unemployed = adults - self.residents.employed;
        s.demand = self.demand();
        s.power = self.power_stats();
        s.water = self.water_stats();
        s.money = self.money();
        s.fire = self.fire_stats();
        s.era = self.era;
        s.happiness = self.happiness_stats();
        s.education = self.education_stats();
        if adults > 0 {
            s.unemployment_percent = s.unemployed as f32 * 100.0 / adults as f32;
        }
        for (state, citizen) in self.agents.state.iter().zip(&self.agents.citizen) {
            match state {
                AgentState::Dormant | AgentState::AtStop | AgentState::Riding => {}
                AgentState::Parked => s.parked += 1,
                AgentState::AwaitingPath => s.awaiting_path += 1,
                AgentState::Entering => s.entering += 1,
                AgentState::Driving => s.driving += 1,
                AgentState::Walking
                    if citizen.is_some_and(|c| self.citizens.bike_out[c as usize]) =>
                {
                    s.cycling += 1;
                }
                AgentState::Walking => s.walking += 1,
            }
        }
        s
    }
}
