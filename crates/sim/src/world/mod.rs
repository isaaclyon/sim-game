//! The world: owns all sim state and advances it one fixed step at a time.

use serde::{Deserialize, Serialize};
mod advice;
mod bays;
mod budget;
mod clearance;
mod closure;
mod command;
mod config;
mod crosswalk;
mod crowds;
mod cycling;
mod demand;
mod demolish;
mod designs;
mod detours;
mod doors;
mod driving;
mod era;
mod fire;
mod grid;
mod happiness;
mod history;
mod inspect;
mod modes;
mod money;
mod name;
mod one_way;
mod outings;
mod overlays;
pub(crate) mod parking;
mod parks;
mod persist;
mod pollution;
mod pose;
mod power;
mod refits;
mod residents;
mod river;
mod roads;
mod rows;
mod rush;
mod school;
mod short_blocks;
mod sites;
mod snapshot;
mod stats;
mod strolls;
mod taxes;
mod tick;
mod transit;
mod trips;
mod walking;
mod water;
mod zoning;

use std::cmp::Reverse;
use std::collections::{BTreeSet, BinaryHeap, VecDeque};

use crate::agents::{AgentId, Agents};
use crate::block::Blocks;
use crate::building::Buildings;
use crate::era::Era;
use crate::geometry::Shape;
use crate::junction::Junctions;
use crate::land::Land;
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
pub use budget::{Budget, MAX_UNITS, MIN_UNITS, StationInfo};
pub use command::Command;
pub use config::Config;
pub use crowds::CROWD_STRIDE;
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
pub use modes::Way;
pub use money::{GRANT, LINE_RATES, Money, START_FUNDS, plant_price, price_list, water_price};
pub use name::{NAME_MAX, suggested_name};
pub use overlays::{GAP_FIRE, GAP_POWER, GAP_WATER, TRAFFIC_STRIDE};
pub use parking::{
    CURB_CAR_STRIDE, CURB_STRIDE, GARAGE_STRIDE, GarageKind, Parking, ParkingPolicy, ParkingSpot,
    ParkingStats,
};
pub use parks::{ParkKind, Parks};
pub use persist::{SAVE_VERSION, SaveError};
pub use power::{PLANT_STRIDE, PlantFacts, PlantInfo, PowerStats, plant_facts};
pub use refits::Refit;
pub use river::BRIDGE_STRIDE;
pub use school::{
    AREA_HIGH, AREA_PRIMARY, EducationStats, SCHOOL_ROAD_STRIDE, SCHOOL_STRIDE, SCHOOL_VIEW_STRIDE,
    SchoolInfo, SchoolKind, SchoolStats, Schools,
};
pub use snapshot::{SIGNAL_STRIDE, SNAPSHOT_STRIDE};
pub use taxes::{
    SITE_AIR, SITE_FIRE, SITE_GROUND, SITE_HIGH, SITE_NOISE, SITE_ON_FOOT, SITE_PARK, SITE_PRIMARY,
    SITE_RIVER, SITE_SHOPS, SITE_TREES,
};
pub use transit::{BUS_STOP_STRIDE, BusLeg, LineInfo, Transit};
pub use water::{WATER_PIECE_STRIDE, WaterStats};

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
    /// Adults by schooling, children without a seat (ADR 0055).
    pub education: EducationStats,
    /// Synthetic vehicles waiting between random trips; dormant citizen slots are excluded.
    pub parked: u32,
    pub awaiting_path: u32,
    pub entering: u32,
    pub driving: u32,
    /// Citizens on foot now (ADR 0026).
    pub walking: u32,
    /// People riding a bike now (ADR 0070). Skipped, like any field added here: every save
    /// holds these totals, so another saved one would shift the bytes of older cities.
    #[serde(skip)]
    pub cycling: u32,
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
    #[serde(skip)]
    strolls: strolls::Strolls,
    #[serde(skip)]
    crowds: crowds::Crowds,
    traffic: Traffic,
    pub junctions: Junctions,
    #[serde(skip)]
    pathfinder: Pathfinder,
    path_queue: VecDeque<AgentId>,
    #[serde(skip)]
    lane_delay: Vec<f32>,
    #[serde(skip)]
    detour: Vec<LaneId>,
    #[serde(skip)]
    held: Vec<(AgentId, LaneId, bool)>,
    entering: Vec<AgentId>,
    walking: Vec<AgentId>,
    wake: BinaryHeap<Reverse<(u64, AgentId)>>,
    rng: Rng,
    totals: Stats,
    pub pollution: Pollution,
    fire: fire::Fire,
    history: History,
    era: Era,
    pub happiness: Happiness,
    pub schools: Schools,
    #[serde(skip)]
    pub parks: Parks,
    #[serde(skip)]
    pub parking: Parking,
    /// The town's name, empty until someone names it (ADR 0061). Saved after the rest.
    #[serde(skip)]
    name: String,
    /// Bus lines, buses and riders (ADR 0069). Saved after the rest.
    #[serde(skip)]
    pub transit: Transit,
    /// Per citizen: which way they reckon to be quicker than on this trip, for their card only.
    #[serde(skip)]
    quicker: Vec<Option<Way>>,
    /// What the drive to work is like at this hour, worked out when someone asks.
    #[serde(skip)]
    rush: rush::Rush,
    /// The river and the ground beside it (ADR 0074). Saved after the rest.
    #[serde(skip)]
    pub land: Land,
    /// What the river adds to each pollution cell's land value; derived, empty on a flat map.
    #[serde(skip)]
    shore: Vec<f32>,
    /// The player's own road designs (ADR 0084). Saved after the rest.
    #[serde(skip)]
    designs: designs::Designs,
    #[serde(skip)]
    crosswalks: crosswalk::Crosswalks,
    /// Cars on the lane their door is on (ADR 0093). Derived.
    #[serde(skip)]
    dropping: BTreeSet<AgentId>,
    /// Loaded from before dividers were obeyed (ADR 0092), and it has roads with some.
    #[serde(skip)]
    dividers_new: bool,
    /// Nobody rides a bike, for tests of walking and driving.
    #[cfg(test)]
    #[serde(skip)]
    bikeless: bool,
    /// Drivers reckon with the rush of the moment only, to see what `WORKDAY_S` is good for.
    #[cfg(test)]
    #[serde(skip)]
    unwary: bool,
}

impl World {
    pub fn new(cfg: Config, roads: RoadNetwork, rng: Rng) -> Self {
        let mut world = Self {
            residents: residents::Residents::new(cfg.seed),
            fire: fire::Fire::new(cfg.seed),
            happiness: Happiness::new(cfg.seed),
            schools: Schools::default(),
            parks: Parks::default(),
            parking: Parking::default(),
            name: String::new(),
            transit: Transit::default(),
            quicker: Vec::new(),
            rush: rush::Rush::default(),
            land: Land::default(),
            shore: Vec::new(),
            crosswalks: Default::default(),
            dropping: BTreeSet::new(),
            dividers_new: false,
            designs: Default::default(),
            #[cfg(test)]
            bikeless: false,
            #[cfg(test)]
            unwary: false,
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
            strolls: Default::default(),
            crowds: Default::default(),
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
        world.ensure_transit();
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
        let cmd = self.with_known_class(cmd);
        let kerbs = parking::moves_kerbs(&cmd);
        if !self.allows(&cmd) {
            return false;
        }
        let versions = self.site_versions();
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
            Command::DefineRoad { layout } => self.define_road(layout),
            Command::RefitRoads { from, to } => self.refit_roads(from, to),
            Command::SetRoadClass { x, y, class } => self.set_road_class(x, y, class),
            Command::PlaceCrosswalk { x, y } => self.place_crosswalk((x, y)),
            Command::DeleteRoad { x, y } => {
                self.bulldoze_stop(x, y)
                    || self.bulldoze_crosswalk(x, y)
                    || self.bulldoze_station(x, y)
                    || self.bulldoze_school(x, y)
                    || self.bulldoze_park(x, y)
                    || self.bulldoze_garage(x, y)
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
            } => self.paint_zone(ax, ay, bx, by, zone),
            Command::FillBlock { x, y, zone } => self.fill_block(x, y, zone),
            Command::ZoneSweep { pick, path, zone } => self.zone_sweep(pick, &path, zone),
            Command::PlacePark { kind, x, y } => self.place_park(kind, x, y),
            Command::PlaceGarage { kind, x, y } => self.place_garage(kind, x, y).is_some(),
            Command::SetParkingPolicy(policy) => self.set_parking_policy(policy),
            Command::PlaceStation { x, y } => self.place_station(x, y),
            Command::PlaceVia { line, x, y } => self.place_via(line, x, y),
            Command::StartLoop { line, x, y } => self.place_stop(line, x, y, true),
            Command::PlaceStop { line, x, y } => self.place_stop(line, x, y, false),
            Command::PlaceSchool { kind, x, y } => self.place_school(kind, x, y),
            Command::SetUnits { x, y, units } => self.set_units(x, y, units),
            Command::UnlockAll => self.unlock_all(),
            Command::SetFires { on } => self.set_fires(on),
            Command::Undo => self.undo(),
            Command::Redo => self.redo(),
        };
        if roads != self.roads.version {
            self.refit_crosswalks();
        }
        let now = self.site_versions();
        self.ensure_parks();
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
        if roads != self.roads.version && self.zones.any_zoned() {
            // A different road surface may hide or reveal painted cells (ADR 0079).
            self.zones.version = self.zones.version.wrapping_add(1);
        }
        if roads != self.roads.version || versions[2..4] != now[2..4] {
            self.refresh_upkeep();
        }
        self.ensure_fire();
        self.ensure_schools();
        self.ensure_transit();
        // Crosswalks and stops keep the kerb clear, and an edit may have moved them.
        if changed && (kerbs || roads != self.roads.version) {
            self.sync_parking_curbs();
        }
        if changed {
            self.after_command(chain, captured);
        }
        self.count_crowds();
        changed
    }
}

#[cfg(test)]
pub(in crate::world) mod tests;
