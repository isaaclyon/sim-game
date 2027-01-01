//! Matching recorded plants, lines, pumps, towers, stations and schools, and putting them back
//! (ADR 0051, amended).

use super::Record;
use crate::geometry::{Point, dist};
use crate::power::{Footprint, segment_hits_ring};
use crate::road::RoadNetwork;
use crate::snap::EXACT_EPS;
use crate::world::World;
use crate::world::fire::STATION_HALF;
use crate::world::transit::Berth;

/// A standing piece, by ID.
#[derive(Clone, Copy)]
pub(super) enum Piece {
    Plant(u32),
    Line(u32),
    Water(u32),
    Station(u32),
    Park(usize),
    Garage(usize),
    School(u32),
    Stop(u32),
    Crosswalk(Point),
    RailStation(usize),
}

pub(super) fn footprint(record: Record) -> Option<Footprint> {
    let (centre, front, half) = match record {
        Record::Plant {
            kind,
            centre,
            front,
        } => (centre, front, kind.half_size()),
        Record::Water {
            kind,
            centre,
            front,
        } => (centre, front, kind.half_size()),
        Record::Park {
            kind,
            centre,
            front,
        } => (centre, front, kind.half()),
        Record::Garage {
            kind,
            centre,
            front,
        } => (centre, front, kind.half()),
        Record::Station { centre, front } => (centre, front, STATION_HALF),
        Record::RailStation { centre, front } => (centre, front, crate::rail::BUILDING),
        Record::School {
            kind,
            centre,
            front,
        } => (centre, front, kind.half_size()),
        Record::Road(_)
        | Record::Zone { .. }
        | Record::Line { .. }
        | Record::Crosswalk(_)
        | Record::Via { .. }
        | Record::LoopStop { .. }
        | Record::Platform { .. }
        | Record::Stop { .. } => {
            return None;
        }
    };
    Some(Footprint {
        centre,
        front,
        half,
    })
}

impl World {
    /// The standing pieces the records in `remove` name, or None if one is gone.
    pub(super) fn find_pieces(&self, remove: &[Record]) -> Option<Vec<Piece>> {
        let same = |p: Point, q: Point| dist(p, q) < EXACT_EPS;
        let mut found = Vec::new();
        for &record in remove {
            let piece = match record {
                Record::Road(_) | Record::Zone { .. } => continue,
                Record::Plant { kind, centre, .. } => {
                    let p = &self.power;
                    p.active_plants()
                        .find(|&i| {
                            p.plant_kind[i as usize] == kind && same(p.footprint(i).centre, centre)
                        })
                        .map(Piece::Plant)
                }
                Record::Line { a, b } => self
                    .power
                    .active_lines()
                    .find(|&l| {
                        let (p, q) = self.power.line(l);
                        (same(p, a) && same(q, b)) || (same(p, b) && same(q, a))
                    })
                    .map(Piece::Line),
                Record::Water { kind, centre, .. } => {
                    let w = &self.water;
                    w.active_pieces()
                        .find(|&i| {
                            w.kind[i as usize] == kind && same(w.footprint(i).centre, centre)
                        })
                        .map(Piece::Water)
                }
                Record::Park { kind, centre, .. } => self
                    .parks
                    .ids()
                    .find(|&i| {
                        self.parks.kind[i] == kind && same(self.parks.footprint(i).centre, centre)
                    })
                    .map(Piece::Park),
                Record::Garage { kind, centre, .. } => self
                    .parking
                    .active_garages()
                    .find(|&i| {
                        self.parking.garage_kind[i] == kind
                            && same(self.parking.garage_footprint(i).centre, centre)
                    })
                    .map(Piece::Garage),
                Record::Station { centre, .. } => self
                    .fire
                    .active_stations()
                    .find(|&s| same(self.fire.footprint(s).centre, centre))
                    .map(Piece::Station),
                Record::RailStation { centre, .. } => {
                    self.rail_station_like(centre).map(Piece::RailStation)
                }
                Record::School { kind, centre, .. } => {
                    let s = &self.schools;
                    s.active_schools()
                        .find(|&i| {
                            s.kind[i as usize] == kind && same(s.footprint(i).centre, centre)
                        })
                        .map(Piece::School)
                }
                Record::Crosswalk(p) => self.crosswalks.index(p).map(|_| Piece::Crosswalk(p)),
                Record::Via { line, index, on } => self.via_like(line, index, on).map(Piece::Stop),
                Record::LoopStop { line, on, .. }
                | Record::Platform { line, on, .. }
                | Record::Stop { line, on, .. } => self.stop_like(line, on).map(Piece::Stop),
            };
            found.push(piece?);
        }
        Some(found)
    }

    /// Whether each piece in `restore` fits where it stood once the roads are `net`, with the pieces `going` removed. Money is the caller's.
    pub(super) fn pieces_fit(
        &self,
        net: &RoadNetwork,
        going: &[Piece],
        restore: &[Record],
    ) -> bool {
        let stop = |p: &Piece| match *p {
            Piece::Stop(s) => Some(s),
            _ => None,
        };
        let stops: Vec<u32> = going.iter().filter_map(stop).collect();
        let with_roads = restore.iter().any(|r| matches!(r, Record::Road(_)));
        restore.iter().all(|&record| match record {
            Record::Crosswalk(_) | Record::Road(_) | Record::Zone { .. } => true,
            Record::Line { a, b } => self.power.line_fits(a, b),
            // Roads come back without a stop that no longer stands, not the other way round.
            Record::Via { line, on, .. } => {
                (line as usize) < self.transit.lines.len()
                    && (with_roads || crate::world::transit::via_at(net, on).is_some())
            }
            Record::LoopStop { line, on, .. }
            | Record::Platform { line, on, .. }
            | Record::Stop { line, on, .. } => {
                with_roads || self.stop_stands(net, line, on, &stops)
            }
            Record::RailStation { .. } => {
                let at = footprint(record).expect("a piece has a footprint");
                self.rail_station_again(at).is_some()
            }
            Record::Plant { .. }
            | Record::Water { .. }
            | Record::Park { .. }
            | Record::Garage { .. }
            | Record::Station { .. }
            | Record::School { .. } => {
                self.spot_refits(net, footprint(record).expect("a piece has a footprint"))
            }
        })
    }

    pub(super) fn remove_piece(&mut self, piece: Piece) {
        match piece {
            Piece::Plant(p) => self.power.remove_plant(p),
            Piece::Line(l) => self.power.remove_line(l),
            Piece::Water(p) => self.water.remove(p),
            Piece::Park(i) => self.remove_park(i),
            Piece::Garage(i) => {
                self.remove_garage(i);
            }
            Piece::Station(s) => self.remove_station(s),
            Piece::School(s) => self.remove_school(s),
            Piece::RailStation(s) => self.remove_rail_station(s),
            Piece::Crosswalk(p) => {
                if let Some(i) = self.crosswalks.index(p) {
                    self.remove_crosswalk(i)
                }
            }
            Piece::Stop(s) => self.remove_stop(s),
        }
    }

    /// Puts a piece back as placing it does: clearing the land under it, free of charge.
    pub(super) fn restore_piece(&mut self, record: Record) {
        let at = footprint(record);
        match record {
            Record::Crosswalk(p) => self.restore_crosswalk(p),
            Record::Road(_) | Record::Zone { .. } => {}
            Record::Via { line, index, on } => {
                if crate::world::transit::via_at(&self.roads, on).is_some() {
                    self.add_stop(line, index as usize, on, (0., 0.), Berth::Via);
                }
            }
            Record::LoopStop {
                line,
                index,
                on,
                front,
            }
            | Record::Stop {
                line,
                index,
                on,
                front,
            } => {
                if self.stop_stands(&self.roads, line, on, &[]) {
                    self.add_stop(line, index as usize, on, front, Berth::Kerb);
                    self.transit.looping[line as usize] = matches!(record, Record::LoopStop { .. });
                }
            }
            Record::Platform {
                line,
                index,
                on,
                front,
                looping,
            } => {
                if self.stop_stands(&self.roads, line, on, &[]) {
                    self.add_stop(line, index as usize, on, front, Berth::Platform);
                    self.transit.looping[line as usize] = looping;
                }
            }
            Record::Line { a, b } => {
                if self.power.add_line(a, b) {
                    self.clear_buildings(|ring| segment_hits_ring(a, b, ring));
                }
            }
            Record::Plant { kind, .. } => {
                let at = at.expect("a plant has a footprint");
                self.power.add_plant(kind, at);
                self.claim_land(at);
            }
            Record::Water { kind, .. } => {
                let at = at.expect("a pump or tower has a footprint");
                self.water.add(kind, at);
                self.claim_land(at);
            }
            Record::Station { .. } => {
                let at = at.expect("a station has a footprint");
                let f = &self.fire;
                let was = (0..f.station_active.len())
                    .rfind(|&s| f.footprint(s as u32).centre == at.centre)
                    .map(|s| f.station_trucks[s]);
                self.add_station(at);
                // It keeps the budget it had.
                if let Some(units) = was {
                    let s = self.fire.station_active.len() as u32 - 1;
                    self.set_trucks(s, units);
                    self.refresh_upkeep();
                }
            }
            Record::RailStation { .. } => {
                let at = at.expect("a station has a footprint");
                if let Some(s) = self.rail_station_again(at) {
                    self.add_rail_station(s);
                }
            }
            Record::Park { kind, .. } => self.add_park(kind, at.expect("park footprint")),
            Record::Garage { kind, .. } => {
                self.add_garage(kind, at.expect("garage footprint"));
            }
            Record::School { kind, .. } => {
                let at = at.expect("a school has a footprint");
                let old = &self.schools;
                let was = (0..old.kind.len())
                    .rfind(|&s| old.kind[s] == kind && old.footprint(s as u32).centre == at.centre)
                    .map(|s| old.blocks[s]);
                self.add_school(kind, at);
                if let Some(units) = was {
                    let s = self.schools.kind.len() as u32 - 1;
                    self.set_classes(s, units);
                    self.refresh_upkeep();
                }
            }
        }
    }
}
