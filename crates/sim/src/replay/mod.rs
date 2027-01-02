//! Command logs (ADR 0034): a fresh world's seed and grid, then every player command with the
//! tick it was applied at. Replaying a log on the same build and target rebuilds the same city,
//! which is what the replay regression tests in `tests/replay` check.
//!
//! The text format, one item per line; `#` starts a comment line, blank lines are ignored:
//!
//! ```text
//! sim-game command log 1
//! seed 1
//! map 12 12
//! 0 spawn 100
//! 120 road 10.5 20 300 20 street
//! 130 curve 0 0 50 50 100 0 main
//! 132 curve 100 0 150 -50 200 0 main chain
//! 133 undo
//! 134 redo
//! 135 class 60 20 main
//! 136 design street <car30 trees14 car30> bike14>
//! 137 class 60 20 design0
//! 138 roadgrid 0 0 1 0 80 3 -2 street
//! 140 delete 60 20
//! 150 paint 0 0 100 100 residential-low
//! 160 fill 50 50 industrial-high
//! 165 zone side commercial-low 50 10 90 10
//! 170 plant 400 40 coal
//! 180 line 400 40 600 40
//! 190 water 300 40 pump
//! 190 station 300 50
//! 195 school 320 60 primary
//! 200 fires off
//! 210 unlock
//! end 3000
//! expect hash 0123456789abcdef population 12 buildings 30 trips 40
//! ```
//!
//! The third line is how the world starts: `map cols rows` for an empty flat map the size of a
//! `cols` × `rows` street grid; `river`, `wide-river`, `delta`, `confluence`, `river-bend`, `hills`,
//! `coast`, `bay`, `hilly-coast` or `peninsula` for one with the water the seed makes (ADR 0080, 0101); or `grid` for the generated street grid.
//! A map may end in `outside` for a highway and a railway (ADR 0104, 0118), then `highway` or `railway` for only that
//! one (ADR 0123), then `farms` and a share of farmland (ADR 0114).
//! Command lines start with their tick, which never decreases and never passes `end`.
//! Coordinates are `f32` written in their shortest exact form, so they read back bit for bit.
//! `roadgrid` is origin, unit axis, cell size, signed block counts and class (ADR 0049), then `bend` if
//! its streets bend to old lanes (ADR 0113).
//! `chain` marks a continuous curve's later pieces; `undo` and `redo` step through the edit
//! history (ADR 0051).
//! `unlock` starts a playtest city with everything unlocked and paid for.
//! `expect` is optional: what the replay must reach at `end`.

mod design;
mod parse;
mod text;

use std::fmt;

use crate::land::{MapKind, MapSettings};
use crate::power::PlantKind;
use crate::quarter::QuarterKind;
use crate::road::RoadClass;
use crate::water::WaterKind;
use crate::world::{Answer, Connections, DistrictPolicy, GarageKind, ParkKind, Policy, SchoolKind};
use crate::{Command, Config, Pick, World, Zone};

/// Bump when a log of the previous version would read differently. Adding a command word
/// (`class`, ADR 0050; `roadgrid`, ADR 0049; `undo`, `redo` and a trailing `chain`, ADR 0051)
/// does not: older logs read the same.
pub const LOG_VERSION: u32 = 1;
const TITLE: &str = "sim-game command log";
const CLASSES: [(RoadClass, &str); 8] = [
    (RoadClass::Street, "street"),
    (RoadClass::Main, "main"),
    (RoadClass::Alley, "alley"),
    (RoadClass::TreeLined, "treelined"),
    (RoadClass::OneWay, "oneway"),
    (RoadClass::Pedestrian, "pedestrian"),
    (RoadClass::BikeLanes, "bikelanes"),
    (RoadClass::BusLanes, "buslanes"),
];
/// After `outside`, for a map with only one way in (ADR 0123).
const ONLY: [(Connections, &str); 2] = [
    (Connections::Highway, "highway"),
    (Connections::Railway, "railway"),
];
const PLANTS: [(PlantKind, &str); 7] = [
    (PlantKind::Coal, "coal"),
    (PlantKind::Solar, "solar"),
    (PlantKind::Wind, "wind"),
    (PlantKind::Gas, "gas"),
    (PlantKind::Geothermal, "geothermal"),
    (PlantKind::Nuclear, "nuclear"),
    (PlantKind::Battery, "battery"),
];
const PARKS: [(ParkKind, &str); 5] = [
    (ParkKind::Pocket, "pocket"),
    (ParkKind::Park, "park"),
    (ParkKind::Plaza, "plaza"),
    (ParkKind::Playground, "playground"),
    (ParkKind::Beach, "beach"),
];
const POLICIES: [(Policy, &str); 6] = [
    (Policy::BusFares, "fares"),
    (Policy::ParkingFees, "parking-fees"),
    (Policy::RequiredParking, "required-parking"),
    (Policy::HomeTaxes, "home-taxes"),
    (Policy::TradeTaxes, "trade-taxes"),
    (Policy::IndustryTaxes, "industry-taxes"),
];
const DISTRICT_POLICIES: [(DistrictPolicy, &str); 1] =
    [(DistrictPolicy::CalmStreets, "calm-streets")];
const DRAWINGS: [(bool, &str); 2] = [(false, "add"), (true, "erase")];
const SCHOOLS: [(SchoolKind, &str); 2] =
    [(SchoolKind::Primary, "primary"), (SchoolKind::High, "high")];
const WATER: [(WaterKind, &str); 2] = [(WaterKind::Pump, "pump"), (WaterKind::Tower, "tower")];
const ZONES: [(Zone, &str); 15] = [
    (Zone::None, "none"),
    (Zone::ResidentialLow, "residential-low"),
    (Zone::ResidentialHigh, "residential-high"),
    (Zone::Townhouse, "townhouses"),
    (Zone::Homes, "homes"),
    (Zone::CommercialLow, "commercial-low"),
    (Zone::CommercialHigh, "commercial-high"),
    (Zone::Mixed, "mixed"),
    (Zone::Office, "offices"),
    (Zone::IndustrialLow, "industrial-low"),
    (Zone::IndustrialHigh, "industrial-high"),
    (Zone::Shops, "shops"),
    (Zone::HomesMixed, "homes-mixed"),
    (Zone::ShopsMixed, "shops-mixed"),
    (Zone::Industry, "industry"),
];

const GARAGES: [(GarageKind, &str); 2] = [
    (GarageKind::SurfaceLot, "lot"),
    (GarageKind::Garage, "deck"),
];

const ANSWERS: [(Answer, &str); 3] = [
    (Answer::Yes, "yes"),
    (Answer::Later, "later"),
    (Answer::Drop, "drop"),
];
const MODES: [(bool, &str); 2] = [(true, "steady"), (false, "ask")];
const QUARTERS: [(QuarterKind, &str); 15] = [
    (QuarterKind::OldTown, "old-town"),
    (QuarterKind::Neighborhood, "neighborhood"),
    (QuarterKind::IndustrialPark, "industrial-park"),
    (QuarterKind::CottageLanes, "cottage-lanes"),
    (QuarterKind::WindingSuburb, "winding-suburb"),
    (QuarterKind::TownhouseRows, "townhouse-rows"),
    (QuarterKind::ApartmentQuarter, "apartment-quarter"),
    (QuarterKind::ShoppingCenter, "shopping-center"),
    (QuarterKind::StripMall, "strip-mall"),
    (QuarterKind::OfficePark, "office-park"),
    (QuarterKind::MainStreet, "main-street"),
    (QuarterKind::Downtown, "downtown"),
    (QuarterKind::Waterfront, "waterfront"),
    (QuarterKind::TransitVillage, "transit-village"),
    (QuarterKind::Workshop, "workshop-quarter"),
];
const PICKS: [(Pick, &str); 4] = [
    (Pick::Block, "block"),
    (Pick::Side, "side"),
    (Pick::Lot, "lot"),
    (Pick::Area, "area"),
];

/// How a log's fresh world starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Start {
    /// `World::generate`: a jittered street grid. Tests and benchmarks.
    Grid,
    /// `World::on_map`: no roads, and the rivers the seed makes on this kind of map (ADR 0074,
    /// 0080). The game.
    Map(MapKind),
    /// `World::on_custom`: dynamic map from sliders (ADR 0102).
    Custom(MapSettings),
}

/// The word that starts a log on each kind of map.
const MAPS: [(MapKind, &str); 11] = [
    (MapKind::Flat, "map"),
    (MapKind::River, "river"),
    (MapKind::WideRiver, "wide-river"),
    (MapKind::Delta, "delta"),
    (MapKind::Confluence, "confluence"),
    (MapKind::RiverBend, "river-bend"),
    (MapKind::Hills, "hills"),
    (MapKind::Coast, "coast"),
    (MapKind::Bay, "bay"),
    (MapKind::HillyCoast, "hilly-coast"),
    (MapKind::Peninsula, "peninsula"),
];

/// A session from a fresh world, as replayable commands.
#[derive(Clone, Debug, PartialEq)]
pub struct CommandLog {
    pub seed: u64,
    pub start: Start,
    pub cols: u32,
    pub rows: u32,
    /// Whether it has the road from outside, as every town in the game does (ADR 0104). Without
    /// one people appear in their homes.
    pub outside: bool,
    pub agriculture: Option<u8>,
    /// Which ways in it has, if `outside` (ADR 0123).
    pub connections: Connections,
    /// Every command in the order it was applied, with the tick count at that moment.
    /// Refused commands are kept: replaying them must refuse them again.
    pub commands: Vec<(u64, Command)>,
    /// The tick a replay runs to.
    pub end: u64,
    pub expect: Option<Outcome>,
}

/// What a replay reached, compared against a log's `expect` line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Outcome {
    pub hash: u64,
    pub population: u32,
    pub buildings: u32,
    pub trips: u64,
}

impl Outcome {
    pub fn of(world: &World) -> Self {
        let stats = world.stats();
        Self {
            hash: world.state_hash(),
            population: stats.population,
            buildings: world.buildings.active_buildings().count() as u32,
            trips: stats.trips_completed,
        }
    }
}

/// Why a log could not be read, with its 1-based line number.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogError {
    pub line: usize,
    pub message: String,
}

impl fmt::Display for LogError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for LogError {}

impl CommandLog {
    /// A log starting from the generated street grid.
    pub fn new(seed: u64, cols: u32, rows: u32) -> Self {
        Self {
            seed,
            start: Start::Grid,
            cols,
            rows,
            outside: false,
            agriculture: None,
            connections: Connections::Both,
            commands: Vec::new(),
            end: 0,
            expect: None,
        }
    }

    /// A log starting from an empty flat map.
    pub fn empty(seed: u64, cols: u32, rows: u32) -> Self {
        Self::on_map(MapKind::Flat, seed, cols, rows)
    }

    /// A log starting from an empty map of a kind, as the game does.
    pub fn on_map(kind: MapKind, seed: u64, cols: u32, rows: u32) -> Self {
        Self {
            start: Start::Map(kind),
            ..Self::new(seed, cols, rows)
        }
    }

    /// A log starting from a dynamic custom map (ADR 0102).
    pub fn on_custom(settings: MapSettings, seed: u64, cols: u32, rows: u32) -> Self {
        Self {
            start: Start::Custom(settings.clamped()),
            ..Self::new(seed, cols, rows)
        }
    }

    /// The same with the road from outside on its map, and buildings that take time to build.
    pub fn with_outside_road(self) -> Self {
        Self {
            outside: true,
            ..self
        }
    }

    /// The fresh world this log starts from: the game's default configuration and this seed.
    pub fn world(&self) -> World {
        let cfg = Config {
            seed: self.seed,
            ..Config::default()
        };
        let world = match self.start {
            Start::Grid => World::generate(cfg, self.cols, self.rows),
            Start::Map(kind) => World::on_map(kind, cfg, self.cols, self.rows),
            Start::Custom(s) => World::on_custom(s, cfg, self.cols, self.rows),
        };
        match self.outside {
            true => world
                .with_connections(self.agriculture, self.connections)
                .with_construction(),
            false => world,
        }
    }

    /// Applies `cmd` to `world` and records it at the world's current tick.
    pub fn apply(&mut self, world: &mut World, cmd: Command) -> bool {
        let tick = world.tick_count();
        self.commands.push((tick, cmd.clone()));
        self.end = tick;
        world.apply(cmd)
    }

    /// Runs `world` up to tick `until`, applying logged commands from index `next` as their
    /// ticks come up, including those at `until`. Returns the index of the next command.
    pub fn advance(&self, world: &mut World, mut next: usize, until: u64) -> usize {
        loop {
            while let Some((tick, cmd)) = self.commands.get(next) {
                if *tick != world.tick_count() {
                    break;
                }
                world.apply(cmd.clone());
                next += 1;
            }
            if world.tick_count() >= until {
                return next;
            }
            world.tick();
        }
    }

    /// The world this log ends in.
    pub fn replay(&self) -> World {
        let mut world = self.world();
        self.advance(&mut world, 0, self.end);
        world
    }

    pub fn parse(text: &str) -> Result<Self, LogError> {
        parse::parse(text)
    }
}

#[cfg(test)]
mod tests;
