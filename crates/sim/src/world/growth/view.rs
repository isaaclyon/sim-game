//! What the page is told of growth areas. Read-only.

use super::phase::{Proposal, Reason};
use super::{Area, Wait, World};
use crate::geometry::{Point, dist};
use crate::world::SchoolKind;
use crate::zone::{ZONE_CELL, Zone};

/// Ground a house takes and what a denser home, a job in a shop and one in industry do, square
/// metres, about: lots are only cut once the land is zoned.
const M2_PER_HOUSE: f32 = 800.0;
/// People in a home, and how many of ten are children, about.
const PER_HOME: u32 = 3;
const CHILDREN_IN_TEN: u32 = 2;
/// Fewer children than this without a seat are not worth a word.
const MIN_CHILDREN: u32 = 10;

/// What a phase would be short of, as bits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Strain {
    Power = 1,
    Water = 2,
    /// Seats in primary schools.
    Seats = 4,
    /// No fire station reaches it.
    Fire = 8,
}

/// An area as the page draws it.
#[derive(Clone, Debug)]
pub struct AreaView {
    pub id: u32,
    pub kind: u8,
    pub phase: u32,
    /// Why there is no proposal (`Wait`).
    pub wait: Wait,
    pub outline: Vec<Point>,
    /// Blocks done, and all of them.
    pub done: u32,
    pub blocks: u32,
    /// `[class, n, x0, y0, …]` per street not built yet, without the proposed ones.
    pub roads: Vec<f32>,
    pub proposal: Option<ProposalView>,
}

#[derive(Clone, Debug)]
pub struct ProposalView {
    pub reason: Reason,
    /// People or jobs the town wants of what would stand there.
    pub wanted: u32,
    /// Lots for houses, about.
    pub lots: u32,
    pub cost: i64,
    pub affordable: bool,
    /// Metres of street.
    pub length: f32,
    /// `Strain` bits.
    pub strain: u8,
    /// Its middle.
    pub at: Point,
    pub roads: Vec<f32>,
    /// `[x0, y0, x1, y1, zone]` per run of cells.
    pub zones: Vec<f32>,
}

impl World {
    pub fn growth_areas(&self) -> Vec<AreaView> {
        self.growth
            .areas
            .iter()
            .map(|a| self.area_view(a))
            .collect()
    }

    fn area_view(&self, area: &Area) -> AreaView {
        let asked = area.proposal.as_ref().map_or(&[][..], |p| &p.streets);
        let left = (0..area.streets.len() as u16)
            .filter(|i| !area.streets[usize::from(*i)].built && !asked.contains(i));
        AreaView {
            id: area.id,
            kind: area.kind,
            phase: area.phase,
            wait: area.wait,
            outline: area.outline.clone(),
            done: area.faces.iter().filter(|f| f.zoned).count() as u32,
            blocks: area.faces.len() as u32,
            roads: lines(area, left),
            proposal: area.proposal.as_ref().map(|p| self.proposal_view(area, p)),
        }
    }

    fn proposal_view(&self, area: &Area, p: &Proposal) -> ProposalView {
        let mut zones = Vec::new();
        let mut cells = Vec::new();
        let mut homes = 0.0;
        for (zone, of) in p
            .faces
            .iter()
            .flat_map(|&f| &area.faces[usize::from(f)].zones)
        {
            let runs = self.zones.runs(of);
            for r in runs.as_chunks::<5>().0 {
                zones.extend([r[0], r[1], r[2], r[3], f32::from(*zone)]);
            }
            cells.extend(of);
            if Zone::from_u8(*zone).is_some_and(Zone::is_home) {
                homes += of.len() as f32 * ZONE_CELL * ZONE_CELL;
            }
        }
        let road = |i: &u16| area.streets[usize::from(*i)].road;
        let rect = if cells.is_empty() {
            (p.streets.iter()).fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |r, i| {
                crate::block::union(r, crate::block::shape_rect(road(i).shape()))
            })
        } else {
            self.cells_rect(&cells)
        };
        let at = ((rect[0] + rect[2]) / 2.0, (rect[1] + rect[3]) / 2.0);
        let lots = (homes / M2_PER_HOUSE).ceil() as u32;
        ProposalView {
            reason: p.reason,
            wanted: self.wanted(p.reason) as u32,
            lots,
            cost: p.cost,
            affordable: self.can_afford(p.cost),
            length: (p.streets.iter())
                .map(|i| road(i).shape().lengths().last().copied().unwrap_or(0.0))
                .sum(),
            strain: self.strain(lots, !cells.is_empty(), at),
            at,
            roads: lines(area, p.streets.iter().copied()),
            zones,
        }
    }

    /// What `lots` more houses at `at` would be short of.
    fn strain(&self, lots: u32, zoned: bool, at: Point) -> u8 {
        if !zoned {
            return 0;
        }
        let mut out = 0;
        let power = self.power_stats();
        let standing = self.buildings.active_buildings().count() as u32;
        let more = (power.demand / standing.max(1)).saturating_mul(lots.max(1));
        if power.waiting > 0 || power.unpowered > 0 || power.supply < power.demand + more {
            out |= Strain::Power as u8;
        }
        let water = self.water_stats();
        if water.waiting > 0 || water.dry > 0 {
            out |= Strain::Water as u8;
        }
        let schools = self.school_stats(SchoolKind::Primary);
        let children = lots * PER_HOME * CHILDREN_IN_TEN / 10;
        let free = schools.seats.saturating_sub(schools.pupils);
        if children > free && children + self.residents.children >= MIN_CHILDREN {
            out |= Strain::Seats as u8;
        }
        let near = (self.roads.active_roads()).min_by(|&a, &b| {
            let far = |r| {
                let s = self.roads.shape(r);
                dist(s.point(s.nearest(at)), at)
            };
            far(a).total_cmp(&far(b))
        });
        if self.fire_gaps_shown() && !near.is_some_and(|r| self.road_covered(r)) {
            out |= Strain::Fire as u8;
        }
        out
    }
}

fn lines(area: &Area, streets: impl Iterator<Item = u16>) -> Vec<f32> {
    let mut out = Vec::new();
    for i in streets {
        let road = area.streets[usize::from(i)].road;
        let line: Vec<Point> = std::iter::once(road.a)
            .chain(road.shape().segments().map(|(_, _, _, q)| q))
            .collect();
        out.extend([f32::from(road.class.code() as u16), line.len() as f32]);
        out.extend(line.iter().flat_map(|&(x, y)| [x, y]));
    }
    out
}
