//! What dark buildings and waiting lots lack: a plant, a battery, or only time for the
//! batteries to charge (ADR 0073). The sign, the board and the power panel all follow this.

use super::super::World;
use super::alloc::PowerStats;
use crate::building::Wait;

/// Room a small building needs: less than this left to charge for lets nothing more be built.
const SMALL_BUILDING: u32 = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Lack {
    Plants,
    Batteries,
    /// Nothing to build: the batteries only have to charge.
    Time,
}

impl World {
    /// Says in `s` what most dark buildings lack or, with none dark, most waiting lots.
    pub(super) fn say_lack(&self, s: &mut PowerStats) {
        let c = &self.power_cache;
        let grids = c.pool.len();
        // Per grid: what its buildings would draw, all lit, without what starter power gives.
        let mut drawn: Vec<u32> = (0..grids).map(|g| self.grid_use(g)).collect();
        let mut dark = vec![0; grids];
        for b in self.buildings.active_buildings() {
            let i = b as usize;
            let g = c.grid.get(i).map_or(usize::MAX, |&g| g as usize);
            if g < grids && c.powered.get(i) == Some(&false) {
                drawn[g] += c.demand[i];
                dark[g] += 1;
            }
        }
        let lack = |g: usize, room: u32| {
            let Some(steady) = c.steady.get(g) else {
                return Lack::Plants;
            };
            if c.now[g] < steady.most && drawn[g] + room <= steady.most {
                Lack::Time
            } else if steady.batteries_short(drawn[g]) {
                Lack::Batteries
            } else {
                Lack::Plants
            }
        };
        let (mut time, mut batteries) = (0, 0);
        let mut count = |lack, n| match lack {
            Lack::Time => time += n,
            Lack::Batteries => batteries += n,
            Lack::Plants => {}
        };
        let total = if s.unpowered > 0 {
            for (g, &n) in dark.iter().enumerate() {
                count(lack(g, 0), n);
            }
            s.unpowered
        } else {
            for lot in self.buildings.lots_waiting(Wait::Power) {
                count(lack(self.lot_grid(lot) as usize, SMALL_BUILDING), 1);
            }
            s.waiting
        };
        s.batteries_charging = 2 * time > total;
        s.batteries_short = !s.batteries_charging && 2 * batteries > total - time;
    }
}
