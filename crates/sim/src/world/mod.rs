//! The world: owns all sim state and advances it one fixed step at a time.

use serde::{Deserialize, Serialize};
mod advice;
mod closure;
mod command;
mod config;
mod demand;
mod demolish;
mod driving;
mod era;
mod fire;
mod grid;
mod happiness;
mod history;
mod inspect;
mod money;
mod name;
mod overlays;
mod persist;
mod pollution;
mod power;
mod residents;
mod roads;
mod school;
mod snapshot;
mod taxes;
mod trips;
mod walking;
mod water;
mod zoning;

use std::cmp::Reverse;
use std::collections::{BinaryHeap, VecDeque};

use crate::agents::{AgentId, AgentState, Agents};
use crate::block::Blocks;
use crate::building::Buildings;
use crate::era::Era;
use crate::geometry::Shape;
use crate::junction::Junctions;
use crate::lot::Lots;
use crate::path::Pathfinder;
use crate::pollution::Pollution;
use crate::power::Power;
use crate::rng::Rng;
use crate::road::{LaneId, RoadNetwork};
use crate::traffic::Traffic;
use crate::water::Water;
use crate::zone::ZoneGrid;

pub use advice::{ADVICE_STRIDE, Advice, Need};
pub use command::Command;
pub use config::Config;
pub use demand::Demand;
pub use fire::{FIRE_STRIDE, FireStats, STATION_STRIDE};
pub use grid::{GridPreview, MAX_BLOCKS, MAX_CELL, MIN_CELL};
pub use happiness::{
    BASE_MOOD, COMPLAINTS, Complaint, Complaints, Happiness, HappinessStats, NEUTRAL_MOOD,
};
pub use history::{
    History, HistoryView, MAX_RECORDS, MAX_STEPS, Record, RoadRecord, Step, StepKind,
};
pub use inspect::{BuildingInfo, CitizenInfo, Place, TripProgress};
pub use money::{GRANT, Money, START_FUNDS, plant_price, price_list, water_price};
pub use name::{NAME_MAX, suggested_name};
pub use overlays::{GAP_FIRE, GAP_POWER, GAP_WATER, TRAFFIC_STRIDE};
pub use persist::{SAVE_VERSION, SaveError};
pub use power::{PLANT_STRIDE, PowerStats};
pub use school::{
    AREA_HIGH, AREA_PRIMARY, EducationStats, SCHOOL_ROAD_STRIDE, SCHOOL_STRIDE, SCHOOL_VIEW_STRIDE,
    SchoolInfo, SchoolKind, SchoolStats, Schools,
};
pub use taxes::{
    SITE_AIR, SITE_FIRE, SITE_GROUND, SITE_HIGH, SITE_NOISE, SITE_PRIMARY, SITE_SHOPS, SITE_TREES,
};
pub use water::{WATER_PIECE_STRIDE, WaterStats};

/// Floats per agent in `write_agent_snapshot`.
pub const SNAPSHOT_STRIDE: usize = 5;
/// Floats per signalised approach in `write_signal_snapshot`.
pub const SIGNAL_STRIDE: usize = 4;
/// Expected delay each queued car adds to a lane, seconds. Feeds route choice so traffic
/// spreads off backed-up avenues.
const QUEUE_DELAY_S: f32 = 1.0;

#[derive(Clone, Copy, Default, Debug, Serialize, Deserialize)]
pub struct Stats {
    pub tick: u64,
    /// Allocated travel slots, including dormant citizen reservations and departed tombstones.
    pub agents: u32,
    /// Resident individuals, children included, including those not travelling.
    pub population: u32,
    /// Residents who are children (ADR 0054); the rest are adults.
    pub children: u32,
    /// Adult residents without an assigned job. Disconnected jobs still count as jobs.
    pub unemployed: u32,
    /// `unemployed` as a percentage of adults; 0 when no adult lives in town.
    pub unemployment_percent: f32,
    /// What the town wants built next (ADR 0025).
    pub demand: Demand,
    /// Supply and use of power (ADR 0041).
    pub power: PowerStats,
    /// Supply, use and storage of water (ADR 0052).
    pub water: WaterStats,
    /// Balance, taxes, grant and upkeep (ADR 0036).
    pub money: Money,
    /// The city's era (ADR 0059).
    pub era: Era,
    /// Stations, trucks and fires (ADR 0053).
    pub fire: FireStats,
    /// Average mood and complaints (ADR 0058).
    pub happiness: HappinessStats,
    /// Adults by schooling and children without a seat (ADR 0055).
    pub education: EducationStats,
    /// Synthetic vehicles waiting between random trips; dormant citizen slots are excluded.
    pub parked: u32,
    pub awaiting_path: u32,
    pub entering: u32,
    pub driving: u32,
    /// Citizens on foot now (ADR 0026).
    pub walking: u32,
    /// Includes walks.
    pub trips_completed: u64,
    /// Trips finished on foot.
    pub walks_completed: u64,
    pub paths_found: u64,
    pub paths_failed: u64,
    /// Nodes expanded by trip route searches (not detours), a measure of routing cost.
    pub path_nodes_expanded: u64,
    pub despawned_stuck: u64,
    /// Cars removed because a road on their remaining route was split or deleted.
    pub despawned_by_edit: u64,
    /// Cars that turned off a route blocked by a full lane.
    pub detours: u64,
}

#[derive(Serialize, Deserialize)]
pub struct World {
    pub cfg: Config,
    pub roads: RoadNetwork,
    pub zones: ZoneGrid,
    pub lots: Lots,
    pub buildings: Buildings,
    pub citizens: crate::citizen::Citizens,
    pub households: crate::citizen::Households,
    pub homes: crate::citizen::Homes,
    /// Plants and transmission lines (ADR 0041).
    pub power: Power,
    /// Grids and who is powered, derived from the rest.
    #[serde(skip)]
    power_cache: power::PowerCache,
    /// Pumps, towers, tower levels and dry buildings (ADR 0052).
    pub water: Water,
    /// Networks and who has water, derived from the rest.
    #[serde(skip)]
    water_cache: water::WaterCache,
    residents: residents::Residents,
    closures: closure::Closures,
    supply: demand::Supply,
    treasury: money::Treasury,
    /// Faces of the road network, traced again when `blocks_version` falls behind the roads.
    #[serde(skip)]
    blocks: Blocks,
    #[serde(skip)]
    blocks_version: Option<u32>,
    pub agents: Agents,
    traffic: Traffic,
    pub junctions: Junctions,
    #[serde(skip)]
    pathfinder: Pathfinder,
    path_queue: VecDeque<AgentId>,
    #[serde(skip)]
    lane_delay: Vec<f32>,
    #[serde(skip)]
    detour: Vec<LaneId>,
    /// Scratch for `resolve_exits`: front cars that stay put this tick.
    #[serde(skip)]
    held: Vec<(AgentId, LaneId, bool)>,
    entering: Vec<AgentId>,
    /// Citizens on foot, in the order their walks started.
    walking: Vec<AgentId>,
    /// Parked agents keyed by wake-up tick. Ties pop in agent-id order, so it stays deterministic.
    wake: BinaryHeap<Reverse<(u64, AgentId)>>,
    rng: Rng,
    totals: Stats,
    /// Air, ground, noise, traffic flow and land value (ADR 0037).
    pub pollution: Pollution,
    /// Fire stations, trucks, fires and ruins (ADR 0053).
    fire: fire::Fire,
    /// Undo and redo for placeables (ADR 0051).
    history: History,
    /// Village or town; decides what may be built (ADR 0059).
    era: Era,
    /// Average mood, complaints and move-outs (ADR 0058).
    pub happiness: Happiness,
    /// Schools, seats and enrolment (ADR 0055).
    pub schools: Schools,
    /// The town's name, empty until someone names it (ADR 0061). Saved after the rest.
    #[serde(skip)]
    name: String,
}

impl World {
    pub fn new(cfg: Config, roads: RoadNetwork, rng: Rng) -> Self {
        let mut world = Self {
            residents: residents::Residents::new(cfg.seed),
            fire: fire::Fire::new(cfg.seed),
            happiness: Happiness::new(cfg.seed),
            schools: Schools::default(),
            name: String::new(),
            closures: Default::default(),
            supply: Default::default(),
            treasury: Default::default(),
            citizens: Default::default(),
            households: Default::default(),
            homes: Default::default(),
            power: Power::default(),
            power_cache: Default::default(),
            water: Water::default(),
            water_cache: Default::default(),
            cfg,
            zones: ZoneGrid::covering(roads.bounds()),
            pollution: Pollution::default(),
            roads,
            lots: Lots::default(),
            buildings: Buildings::default(),
            blocks: Blocks::default(),
            blocks_version: None,
            agents: Agents::default(),
            traffic: Traffic::default(),
            junctions: Junctions::default(),
            pathfinder: Pathfinder::default(),
            path_queue: VecDeque::new(),
            lane_delay: Vec::new(),
            detour: Vec::new(),
            held: Vec::new(),
            entering: Vec::new(),
            walking: Vec::new(),
            wake: BinaryHeap::new(),
            rng,
            totals: Stats::default(),
            history: History::default(),
            // Worlds on an existing road network (tests, benchmarks) start with everything
            // unlocked; the game's empty map starts as a village (ADR 0059).
            era: Era::Town,
        };
        world.pollution = Pollution::covering(&world.zones);
        world.water.step = world.water_step();
        world.sync_roads();
        world.ensure_power();
        world.ensure_water();
        world.refresh_upkeep();
        world
    }

    /// A fresh city: no roads, on a map the size of a `cols` × `rows` street grid.
    pub fn empty(cfg: Config, cols: u32, rows: u32) -> Self {
        let size = |n: u32| n.saturating_sub(1) as f32 * cfg.grid_spacing;
        let zones = ZoneGrid::covering([0.0, 0.0, size(cols), size(rows)]);
        let rng = Rng::new(cfg.seed);
        let mut world = Self::new(cfg, RoadNetwork::default(), rng);
        world.pollution = Pollution::covering(&zones);
        world.zones = zones;
        world.era = Era::Village;
        world
    }

    /// `[min_x, min_y, max_x, max_y]` of the map: the land the zone grid covers.
    pub fn bounds(&self) -> [f32; 4] {
        let [x0, y0, cell, cols, rows] = self.zones.layout();
        [x0, y0, x0 + cell * cols, y0 + cell * rows]
    }

    /// A world on a generated `cols` × `rows` street grid.
    pub fn generate(cfg: Config, cols: u32, rows: u32) -> Self {
        let mut rng = Rng::new(cfg.seed);
        let roads = RoadNetwork::generate_grid(cols, rows, cfg.grid_spacing, &mut rng);
        Self::new(cfg, roads, rng)
    }

    pub fn tick_count(&self) -> u64 {
        self.totals.tick
    }

    pub fn apply(&mut self, cmd: Command) -> bool {
        if !self.allows(&cmd) {
            return false;
        }
        let versions = (
            self.lots.version,
            self.zones.version,
            self.power.version,
            self.water.version,
            self.buildings.version,
            self.fire.version,
            self.schools.version,
        );
        let roads = self.roads.version;
        let captured = self.before_command(&cmd);
        let chain = matches!(cmd, Command::BuildCurve { chain: true, .. });
        let changed = match cmd {
            Command::SpawnAgents { count } => self.spawn_agents(count),
            Command::BuildRoad {
                ax,
                ay,
                bx,
                by,
                class,
            } => self.build_road(
                Shape {
                    a: (ax, ay),
                    b: (bx, by),
                    control: None,
                },
                class,
            ),
            Command::BuildCurve {
                ax,
                ay,
                cx,
                cy,
                bx,
                by,
                class,
                ..
            } => self.build_road(
                Shape {
                    a: (ax, ay),
                    b: (bx, by),
                    control: Some((cx, cy)),
                },
                class,
            ),
            Command::BuildGrid { .. } => self.build_grid(&cmd),
            Command::SetRoadClass { x, y, class } => self.set_road_class(x, y, class),
            Command::DeleteRoad { x, y } => {
                self.bulldoze_station(x, y)
                    || self.bulldoze_school(x, y)
                    || self.bulldoze_power(x, y)
                    || self.bulldoze_water(x, y)
                    || self.demolish(x, y)
                    || self.clear_ruin(x, y)
                    || self.delete_road(x, y)
            }
            Command::PlacePlant { kind, x, y } => self.place_plant(kind, x, y),
            Command::PlaceWater { kind, x, y } => self.place_water(kind, x, y),
            Command::BuildLine { ax, ay, bx, by } => self.build_line(ax, ay, bx, by),
            Command::PaintZone {
                ax,
                ay,
                bx,
                by,
                zone,
            } => {
                let changed = self.zones.paint(ax, ay, bx, by, zone);
                if !changed.is_empty() {
                    let rect = [ax.min(bx), ay.min(by), ax.max(bx), ay.max(by)];
                    self.after_zoning(rect, &changed);
                }
                !changed.is_empty()
            }
            Command::FillBlock { x, y, zone } => self.fill_block(x, y, zone),
            Command::PlaceStation { x, y } => self.place_station(x, y),
            Command::PlaceSchool { kind, x, y } => self.place_school(kind, x, y),
            Command::UnlockAll => self.unlock_all(),
            Command::SetFires { on } => self.set_fires(on),
            Command::Undo => self.undo(),
            Command::Redo => self.redo(),
        };
        let now = (
            self.lots.version,
            self.zones.version,
            self.power.version,
            self.water.version,
            self.buildings.version,
            self.fire.version,
            self.schools.version,
        );
        if versions != now {
            self.buildings.reconcile(
                &self.lots,
                &self.zones,
                self.totals.tick,
                self.cfg.dt,
                self.cfg.seed,
            );
            self.reconcile_closures();
            self.reconcile_residents();
        }
        self.ensure_power();
        self.ensure_water();
        if roads != self.roads.version || versions.2 != now.2 || versions.3 != now.3 {
            self.refresh_upkeep();
        }
        self.ensure_fire();
        self.ensure_schools();
        if changed {
            self.after_command(chain, captured);
        }
        changed
    }

    pub fn tick(&mut self) {
        self.sync_roads();
        self.ensure_fire();
        self.ensure_schools();
        self.tick_closures();
        self.ensure_power();
        self.ensure_water();
        self.tick_residents();
        self.wake_parked();
        self.lane_delay.clear();
        self.lane_delay.extend(
            (self
                .traffic
                .queues
                .iter()
                .zip(&self.traffic.inner)
                .enumerate())
            .map(|(l, (o, i))| {
                let tracks = if self.roads.has_inner(l as LaneId) {
                    2.0
                } else {
                    1.0
                };
                (o.len() + i.len()) as f32 * QUEUE_DELAY_S / tracks
            }),
        );
        self.plan_paths();
        self.enter_lanes();
        self.junctions
            .update_signals(&self.roads, &self.traffic, &self.agents, self.cfg.dt);
        self.advance_walkers();
        let exits = self.traffic.advance(
            &self.roads,
            &mut self.agents,
            &self.junctions.stop,
            self.cfg.dt,
        );
        self.resolve_exits(&exits);
        self.traffic.recycle_exits(exits);
        self.totals.tick += 1;
        self.tick_pollution();
        self.tick_happiness();
        self.settle_money();
        self.tick_water();
        self.tick_fire();
        self.grow_buildings();
        self.advance_era();
        // Current at every tick boundary, so a loaded world reads the same allocation.
        self.ensure_power();
        self.ensure_water();
    }

    pub fn stats(&self) -> Stats {
        let mut s = self.totals;
        s.agents = self.agents.len() as u32;
        s.population = self.residents.population;
        s.children = self.residents.children;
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
        for state in &self.agents.state {
            match state {
                AgentState::Dormant => {}
                AgentState::Parked => s.parked += 1,
                AgentState::AwaitingPath => s.awaiting_path += 1,
                AgentState::Entering => s.entering += 1,
                AgentState::Driving => s.driving += 1,
                AgentState::Walking => s.walking += 1,
            }
        }
        s
    }

    fn sync_roads(&mut self) {
        self.roads.rebuild_adjacency();
        self.traffic.ensure_lanes(self.roads.lane_count());
        self.traffic
            .merge_lost_tracks(&self.roads, &mut self.agents);
        if self.junctions.sync(&self.roads) {
            self.settle_turns();
            self.traffic.wake_all();
        }
    }
}

#[cfg(test)]
mod tests;
