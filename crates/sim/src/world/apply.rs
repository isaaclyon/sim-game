//! Every way a player changes the world, and what has to follow it.

use super::{Command, World};
use crate::geometry::Shape;

impl World {
    /// Carries out a command; false if it was refused or changed nothing.
    pub fn apply(&mut self, cmd: Command) -> bool {
        let cmd = self.with_known_class(cmd);
        if !self.allows(&cmd) {
            return false;
        }
        let versions = self.site_versions();
        let roads = self.roads.version;
        // Developers of a steady area build through here too, but that is no step of the player's.
        let players = !self.growth.autopilot.building;
        let captured = if players {
            self.before_command(&cmd)
        } else {
            None
        };
        let takes = matches!(cmd, Command::DeleteRoad { .. } | Command::Undo);
        let stood = if takes {
            self.streets_in_steady_areas()
        } else {
            Vec::new()
        };
        self.note_outsiders();
        let chain = matches!(cmd, Command::BuildCurve { chain: true, .. });
        let changed = match cmd {
            Command::Farm { action, path } => self.farm(action, &path),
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
            Command::LayOut {
                kind,
                ref outline,
                seed,
            } => self.lay_out(kind, outline, seed),
            Command::GrowArea {
                kind,
                ref outline,
                seed,
            } => self.grow_area(kind, outline, seed),
            Command::AnswerArea {
                area,
                phase,
                answer,
            } => self.answer_area(area, phase, answer),
            Command::BuildGrid { .. } => self.build_grid(&cmd),
            Command::DefineRoad { layout } => self.define_road(layout),
            Command::RefitRoads { from, to } => self.refit_roads(from, to),
            Command::SetRoadClass { x, y, class } => self.set_road_class(x, y, class),
            Command::PlaceRailStation { x, y } => self.place_rail_station(x, y),
            Command::PlaceCrosswalk { x, y } => self.place_crosswalk((x, y)),
            Command::DeleteRoad { x, y } => {
                self.bulldoze_stop(x, y)
                    || self.bulldoze_crosswalk(x, y)
                    || self.bulldoze_station(x, y)
                    || self.bulldoze_school(x, y)
                    || self.bulldoze_park(x, y)
                    || self.bulldoze_garage(x, y)
                    || self.bulldoze_rail_station(x, y)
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
            Command::LetGrow { area, steady } => self.let_grow(area, steady),
            Command::KeepReserve { dollars } => self.keep_reserve(dollars),
            Command::NotNow { request } => self.not_now(request),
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
            Command::Enact { policy, level } => self.enact(policy, level),
            Command::EnactIn {
                district,
                policy,
                level,
            } => self.enact_in(district, policy, level),
            Command::DrawDistrict { erase, path } => self.draw_district(&path, erase),
            Command::Undo => self.undo(),
            Command::Redo => self.redo(),
        };
        if roads != self.roads.version {
            self.refit_crosswalks();
        }
        if changed && (roads != self.roads.version || versions != self.site_versions()) {
            self.check_fields();
        }
        let now = self.site_versions();
        self.ensure_parks();
        if versions != now {
            self.reconcile_buildings();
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
        self.sync_roadside();
        self.sync_rail();
        self.put_back_outsiders();
        if roads != self.roads.version && self.has_outside_road() {
            // Whether homes can be reached is shown at once.
            self.refresh_resident_connectivity();
        }
        if changed && players {
            self.after_command(chain, captured);
        }
        if changed {
            self.ask_where_streets_went(&stood);
            self.replan_areas();
        }
        self.count_crowds();
        changed
    }
}
