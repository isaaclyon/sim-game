//! Player actions: the only way the outside changes the world.

use crate::power::PlantKind;
use crate::road::{Layout, RoadClass};
use crate::water::WaterKind;
use crate::world::{GarageKind, ParkingPolicy, SchoolKind};
use crate::zone::{Pick, Zone};

/// Player actions. Everything that changes the world from outside goes through `World::apply`,
/// so the seed plus a command log is enough to replay a session (`crate::replay`, ADR 0034).
/// Main roads and dense zones are refused until the town era unlocks them (ADR 0059).
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    Farm {
        action: u8,
        path: Vec<(f32, f32)>,
    },
    PlacePark {
        kind: super::ParkKind,
        x: f32,
        y: f32,
    },
    /// Places a public surface parking lot or multi-storey garage beside a road (ADR 0097).
    PlaceGarage {
        kind: GarageKind,
        x: f32,
        y: f32,
    },
    /// Sets city-wide parking requirements (stalls per 10 homes/jobs) and curb/garage fees (ADR 0097).
    SetParkingPolicy(ParkingPolicy),
    SpawnAgents {
        count: u32,
    },
    /// Builds a road of `class`. Roads it follows take that class (ADR 0048).
    BuildRoad {
        ax: f32,
        ay: f32,
        bx: f32,
        by: f32,
        class: RoadClass,
    },
    /// Builds a curve of `class`. `chain` marks a continuous curve's later pieces, which join
    /// the previous piece's undo step while that chain is open (ADR 0046, 0051).
    BuildCurve {
        ax: f32,
        ay: f32,
        cx: f32,
        cy: f32,
        bx: f32,
        by: f32,
        class: RoadClass,
        chain: bool,
    },
    /// Lays a lattice of `cols` × `rows` blocks of `cell` metres from the origin along the unit
    /// axis `(ux, uy)`; negative counts go the other way, and rows run to the axis's left
    /// (counter-clockwise). Each edge is planned like a hand-drawn road, edges an existing
    /// road runs alongside are left out, and existing roads keep their class. All or nothing
    /// on money; `Alley`, more than `MAX_BLOCKS` either way and cells outside `MIN_CELL` to
    /// `MAX_CELL` are refused (ADR 0049).
    BuildGrid {
        ox: f32,
        oy: f32,
        ux: f32,
        uy: f32,
        cell: f32,
        cols: i32,
        rows: i32,
        class: RoadClass,
        /// Streets bend to run along old lanes and field edges close by (ADR 0113).
        bend: bool,
    },
    /// Gives the road nearest the point, in bulldoze reach, `class` in place, as drawing over
    /// the whole road would (ADR 0048, 0050). Refused for a road already of `class`.
    SetRoadClass {
        x: f32,
        y: f32,
        class: RoadClass,
    },
    /// Gives every road of class `from` that can take it `to` instead (ADR 0096), as one step.
    /// Refused when none can, or when the city cannot pay for all of them.
    RefitRoads {
        from: RoadClass,
        to: RoadClass,
    },
    /// Keeps a road design (ADR 0084) under the next free number, for roads to be built to.
    /// Refused for a layout that is no road, one the city has already, and before the town era.
    DefineRoad {
        layout: Layout,
    },
    /// Removes the bus stop, fire station, school, public space or plant under the point, else the nearest line in reach,
    /// else the pump or tower under the point, else the building under the point (ADR 0045),
    /// else ruins (ADR 0053), else the nearest road.
    DeleteRoad {
        x: f32,
        y: f32,
    },
    /// Places a power plant at the point; coal snaps beside a road and faces it (ADR 0042).
    /// Refused over roads and other plants, for coal away from roads, and when the city
    /// cannot pay (ADR 0052).
    PlacePlant {
        kind: PlantKind,
        x: f32,
        y: f32,
    },
    /// Places a pump or water tower beside the nearest road, facing it (ADR 0052). Refused
    /// away from roads, over roads, plants, pumps and towers, and when the city cannot pay.
    PlaceWater {
        kind: WaterKind,
        x: f32,
        y: f32,
    },
    /// Draws a transmission line; each end snaps to a line end, plant or road in reach.
    BuildLine {
        ax: f32,
        ay: f32,
        bx: f32,
        by: f32,
    },
    /// Places a fire station beside the nearest road, facing it (ADR 0053). Refused away from
    /// roads, over roads, plants, pumps, towers and stations, and when the city cannot pay.
    PlaceStation {
        x: f32,
        y: f32,
    },
    /// Places a primary or high school beside the nearest road, facing it (ADR 0055). Refused
    /// away from roads, over roads, plants, pumps, towers, stations and schools, and when the
    /// city cannot pay.
    PlaceSchool {
        kind: SchoolKind,
        x: f32,
        y: f32,
    },
    /// Adds a pass-through point to a bus line (ADR 0078).
    PlaceVia {
        line: u32,
        x: f32,
        y: f32,
    },
    /// Start a one-direction loop with its first stop (ADR 0078).
    StartLoop {
        line: u32,
        x: f32,
        y: f32,
    },
    /// Sets a bus stop beside the nearest road and adds it to the end of `line`, which may be the
    /// next unused number (ADR 0069). Refused away from roads cars use, too close to another
    /// stop, before the town era, and when the city cannot pay.
    PlaceStop {
        line: u32,
        x: f32,
        y: f32,
    },
    /// Gives the fire station or school at the point, or the line of the bus stop there, this
    /// many trucks, classes or buses (ADR 0056),
    /// `MIN_UNITS` to `MAX_UNITS`.
    SetUnits {
        x: f32,
        y: f32,
        units: u32,
    },
    /// Makes a village a town at once and gives it `TEST_FUNDS`, so everything can be built.
    /// For playtesting (`?test`); nothing in play sends it.
    UnlockAll,
    /// Turns this city's fires on or off (ADR 0053).
    SetFires {
        on: bool,
    },
    /// The council decides that a policy is at a level from now on (ADR 0098).
    Enact {
        policy: super::Policy,
        level: u8,
    },
    /// The same for one district (ADR 0099).
    EnactIn {
        district: u8,
        policy: super::DistrictPolicy,
        level: u8,
    },
    /// Adds the blocks a drag passes over to the district it starts in, or to a new one if it starts
    /// in none; with `erase` takes them out of theirs (ADR 0099).
    DrawDistrict {
        erase: bool,
        path: Vec<(f32, f32)>,
    },
    /// Sets every zone cell whose centre is inside the rectangle with these corners. `Zone::None`
    /// unzones. See ADR 0014.
    PaintZone {
        ax: f32,
        ay: f32,
        bx: f32,
        by: f32,
        zone: Zone,
    },
    /// Takes back the newest placeable edit still in the history, refunding what it cost
    /// (ADR 0051). Refused when there is none or it no longer fits the map.
    Undo,
    /// Makes the newest undone edit again, charging what it cost (ADR 0051). Refused when
    /// there is none, it no longer fits the map, or the city cannot pay.
    Redo,
    /// Sets every cell of the block containing `(x, y)`; outside every block it changes nothing.
    /// See ADR 0016.
    FillBlock {
        x: f32,
        y: f32,
        zone: Zone,
    },
    /// Zones every block, street side or lot a drag along `path` passes over, or the area
    /// between its ends, in one step; a path of one point is a click (ADR 0083). `Zone::None` unzones.
    ZoneSweep {
        pick: Pick,
        path: Vec<(f32, f32)>,
        zone: Zone,
    },
    /// Lays out a quarter of one kind inside the outline: its streets and its zoning in one step
    /// (ADR 0108). Another seed gives another plan. Nothing that stands is changed or removed. All
    /// or nothing on money.
    LayOut {
        kind: crate::quarter::QuarterKind,
        outline: Vec<(f32, f32)>,
        seed: u32,
    },
    /// Marks land as a growth area (ADR 0119): developers ask to build the quarter `LayOut` would, a
    /// block at a time. Costs nothing.
    GrowArea {
        kind: crate::quarter::QuarterKind,
        outline: Vec<(f32, f32)>,
        seed: u32,
    },
    /// Answers what the developers of an area ask, or gives the area up. Refused once they ask for
    /// something else than `phase`.
    AnswerArea {
        area: u32,
        phase: u32,
        answer: super::growth::Answer,
    },
    /// Lets an area go on by itself while the town can serve and pay for it, or has it ask again (ADR 0121).
    LetGrow {
        area: u32,
        steady: bool,
    },
    /// What areas that go on by themselves must leave the town.
    KeepReserve {
        dollars: i64,
    },
    /// Turns down what residents ask for, for now (ADR 0116).
    NotNow {
        request: u32,
    },
    /// Adds a station to the railway across the map (ADR 0120). Town era.
    PlaceRailStation {
        x: f32,
        y: f32,
    },
    PlaceCrosswalk {
        x: f32,
        y: f32,
    },
}

impl super::World {
    /// What stands on the ground, to tell whether a command changed it.
    pub(super) fn site_versions(&self) -> [u32; 7] {
        [
            self.lots.version,
            self.zones.version,
            self.power.version,
            self.water.version,
            self.buildings.version,
            self.fire.version,
            self.schools.version,
        ]
    }
}
